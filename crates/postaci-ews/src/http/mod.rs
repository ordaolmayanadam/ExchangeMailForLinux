//! The real transport: HTTPS with rustls, NTLM (with channel binding) or Basic, pooled connections.
//!
//! Rules: a request is never sent twice once any of it may have been written (retrying is `EwsClient`'s call);
//! the password is tried once per handshake, handshakes to a host go one at a time until one has worked, and once
//! a Type 3 or Basic answer is 401 nothing more is sent (every later request gets 401 at once);
//! TLS is always verified.

pub mod auth;
pub mod cbt;
mod conn;
pub mod ntlm;
mod pool;
pub mod user;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use async_trait::async_trait;
use base64::Engine;
use bytes::Bytes;
use http_body_util::BodyExt;
use hyper::body::Incoming;
use rustls::pki_types::CertificateDer;
use secrecy::{ExposeSecret, SecretString};
use url::Url;

use crate::transport::{HttpRequest, HttpResponse, StreamingResponse, Transport, TransportError};
use auth::{Next, Phase, Scheme};
use conn::{Conn, ConnAuth, SendFailure};
use ntlm::NtlmClient;
use pool::Pool;

/// The account the transport signs in with. `user` is any form `user::parse_username` reads.
#[derive(Debug, Clone)]
pub struct Credentials {
    pub user: String,
    pub password: SecretString,
}

/// Which certificates make a server trusted.
pub enum Roots {
    /// The system's (on Linux, /etc/ssl/certs and what update-ca-certificates installs).
    Native,
    /// Only these (tests, or a company root the user picked).
    Custom(Vec<CertificateDer<'static>>),
}

pub struct HttpTransport {
    creds: Credentials,
    tls: Arc<rustls::ClientConfig>,
    pool: Pool,
    refused: AtomicBool,
}

fn b64(bytes: &[u8]) -> String {
    base64::engine::general_purpose::STANDARD.encode(bytes)
}

/// "https://host:port", the pool's key. Only https: TLS is never turned off.
fn origin(url: &Url) -> Result<String, TransportError> {
    if url.scheme() != "https" {
        return Err(TransportError::Tls(format!("{}: only https addresses are used", url.scheme())));
    }
    let host = url.host_str().ok_or_else(|| TransportError::Lost("the address has no host".into()))?;
    Ok(format!("https://{host}:{}", url.port_or_known_default().unwrap_or(443)))
}

fn www_authenticate(response: &hyper::Response<Incoming>) -> Vec<String> {
    response
        .headers()
        .get_all(hyper::header::WWW_AUTHENTICATE)
        .iter()
        .filter_map(|v| v.to_str().ok().map(str::to_owned))
        .collect()
}

/// Reads a handshake answer's body to its end, so the connection can carry the next request.
async fn drain(response: hyper::Response<Incoming>) -> Result<(), TransportError> {
    response.into_body().collect().await.map(|_| ()).map_err(|e| TransportError::Lost(e.to_string()))
}

impl HttpTransport {
    pub fn new(creds: Credentials, roots: Roots) -> Result<Self, TransportError> {
        let mut store = rustls::RootCertStore::empty();
        let certs = match roots {
            Roots::Native => rustls_native_certs::load_native_certs().certs,
            Roots::Custom(certs) => certs,
        };
        for cert in certs {
            // A system store may hold certificates rustls cannot read; they are skipped, not fatal.
            let _ = store.add(cert);
        }
        if store.is_empty() {
            return Err(TransportError::Tls("no trusted root certificates".into()));
        }
        // ring: no C toolchain beyond the system's compiler (aws-lc-rs needs cmake and nasm).
        #[allow(deprecated)]
        let provider = Arc::new(rustls::crypto::ring::default_provider());
        let mut config = rustls::ClientConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .map_err(|e| TransportError::Tls(e.to_string()))?
            .with_root_certificates(store)
            .with_no_client_auth();
        config.alpn_protocols = vec![b"http/1.1".to_vec()];
        Ok(HttpTransport { creds, tls: Arc::new(config), pool: Pool::default(), refused: AtomicBool::new(false) })
    }

    /// Authenticates a new connection and sends the request on it: the request's body goes only with the
    /// handshake's last step (Type 3, Basic, or the plain request when the server asks for nothing). Returns that
    /// step's answer; a 401 there means the password was refused.
    async fn handshake(
        &self,
        conn: &mut Conn,
        origin: &str,
        req: &HttpRequest,
        body: Bytes,
    ) -> Result<hyper::Response<Incoming>, TransportError> {
        let scheme = match self.pool.scheme(origin) {
            Some(scheme) => scheme,
            None => {
                let probe = conn.send(&req.url, &req.headers, None, Bytes::new()).await?;
                if probe.status() != 401 {
                    drain(probe).await?;
                    conn.auth = ConnAuth::Anonymous;
                    return Ok(conn.send(&req.url, &req.headers, None, body).await?);
                }
                let www = www_authenticate(&probe);
                let Some(scheme) = auth::pick_scheme(&www.iter().map(String::as_str).collect::<Vec<_>>()) else {
                    return Ok(probe); // nothing we can answer: the caller gets the 401
                };
                drain(probe).await?;
                self.pool.set_scheme(origin, scheme);
                scheme
            }
        };
        match scheme {
            Scheme::Basic => {
                let secret = format!("{}:{}", self.creds.user, self.creds.password.expose_secret());
                let value = format!("Basic {}", b64(secret.as_bytes()));
                let response = conn.send(&req.url, &req.headers, Some(&value), body).await?;
                conn.auth = ConnAuth::Basic(value);
                Ok(response)
            }
            Scheme::Ntlm | Scheme::Negotiate => {
                let name = if scheme == Scheme::Ntlm { "NTLM" } else { "Negotiate" };
                let ntlm_error = |e: ntlm::NtlmError| TransportError::Lost(format!("NTLM: {}", e.0));
                let account = user::parse_username(&self.creds.user);
                let mut client = NtlmClient::new(&account, self.creds.password.expose_secret()).map_err(ntlm_error)?;
                let type1 = format!("{name} {}", b64(&client.type1().map_err(ntlm_error)?));
                let answer = conn.send(&req.url, &req.headers, Some(&type1), Bytes::new()).await?;
                let status = answer.status().as_u16();
                let www = www_authenticate(&answer);
                drain(answer).await?;
                let www: Vec<&str> = www.iter().map(String::as_str).collect();
                let Next::SendType3 { challenge } = auth::next(Phase::SentType1, Some(status), &www) else {
                    return Err(TransportError::Lost(format!("HTTP {status}: the server sent no NTLM challenge")));
                };
                let binding = cbt::tls_server_end_point(conn.peer_cert());
                let type3 = client.type3(&challenge, Some(&binding)).map_err(ntlm_error)?;
                let response = conn.send(&req.url, &req.headers, Some(&format!("{name} {}", b64(&type3))), body).await?;
                conn.auth = ConnAuth::Ntlm;
                Ok(response)
            }
        }
    }

    /// A new connection, authenticated by sending the request.
    async fn fresh(
        &self,
        origin: &str,
        req: &HttpRequest,
        body: Bytes,
    ) -> Result<Option<(Conn, hyper::Response<Incoming>)>, TransportError> {
        // Until a handshake to this host has worked, one at a time (see `Pool::auth_gate`).
        let gate = self.pool.auth_gate(origin);
        let mut turn = match gate {
            Some(gate) => Some(gate.acquire_owned().await.expect("the semaphore is never closed")),
            None => None,
        };
        if self.pool.is_authenticated(origin) {
            turn = None; // the one before worked: no need to wait for the others
        }
        if self.is_refused() {
            return Ok(None);
        }
        let mut conn = Conn::open(&req.url, self.tls.clone()).await?;
        let response = self.handshake(&mut conn, origin, req, body).await?;
        if response.status() == 401 {
            if conn.auth != ConnAuth::Anonymous {
                self.refused.store(true, Ordering::SeqCst);
            }
        } else {
            self.pool.set_authenticated(origin);
        }
        drop(turn);
        Ok(Some((conn, response)))
    }

    /// The server refused the password once: nothing is sent any more, so the account is not locked.
    fn is_refused(&self) -> bool {
        self.refused.load(Ordering::SeqCst)
    }
}

#[async_trait]
impl Transport for HttpTransport {
    async fn post(&self, req: HttpRequest) -> Result<HttpResponse, TransportError> {
        let origin = origin(&req.url)?;
        let refused = || HttpResponse { status: 401, headers: Vec::new(), body: Vec::new() };
        if self.is_refused() {
            return Ok(refused());
        }
        // Held until the connection is back in the pool. A dropped future (timeout, cancel) drops the permit and
        // the connection with it, so a connection with an unread answer never goes back.
        let _permit = self.pool.permits(&origin).acquire_owned().await.expect("the semaphore is never closed");
        let body = Bytes::from(req.body.clone());
        let (mut conn, response) = match self.pool.take_idle(&origin) {
            None => match self.fresh(&origin, &req, body).await? {
                Some(answer) => answer,
                None => return Ok(refused()),
            },
            Some(mut conn) => {
                let auth = match &conn.auth {
                    ConnAuth::Basic(value) => Some(value.clone()),
                    _ => None,
                };
                match conn.send(&req.url, &req.headers, auth.as_deref(), body.clone()).await {
                    // The server forgot the NTLM session: once more on a new connection, with a new handshake.
                    Ok(r) if r.status() == 401 && conn.auth == ConnAuth::Ntlm => {
                        drop(conn);
                        match self.fresh(&origin, &req, body).await? {
                            Some(answer) => answer,
                            None => return Ok(refused()),
                        }
                    }
                    Ok(r) if r.status() == 401 => {
                        // Basic on an authenticated connection: the password was refused.
                        self.refused.store(true, Ordering::SeqCst);
                        (conn, r)
                    }
                    Ok(r) => (conn, r),
                    // Closed before the request went out: nothing reached the server.
                    Err(SendFailure::NotSent) => match self.fresh(&origin, &req, body).await? {
                        Some(answer) => answer,
                        None => return Ok(refused()),
                    },
                    Err(lost) => return Err(lost.into()),
                }
            }
        };
        let status = response.status().as_u16();
        let headers = response
            .headers()
            .iter()
            .filter_map(|(k, v)| v.to_str().ok().map(|v| (k.as_str().to_owned(), v.to_owned())))
            .collect();
        let body = response.into_body().collect().await.map_err(|e| TransportError::Lost(e.to_string()))?.to_bytes();
        if status != 401 {
            conn.last_used = Instant::now();
            self.pool.put_idle(&origin, conn);
        }
        Ok(HttpResponse { status, headers, body: body.to_vec() })
    }

    async fn post_streaming(&self, req: HttpRequest) -> Result<StreamingResponse, TransportError> {
        let origin = origin(&req.url)?;
        if self.is_refused() {
            let (_, rx) = tokio::sync::mpsc::channel(1);
            return Ok(StreamingResponse { status: 401, chunks: rx });
        }
        let body = Bytes::from(req.body.clone());
        let Some((conn, response)) = self.fresh(&origin, &req, body).await? else {
            let (_, rx) = tokio::sync::mpsc::channel(1);
            return Ok(StreamingResponse { status: 401, chunks: rx });
        };
        let status = response.status().as_u16();
        let (tx, rx) = tokio::sync::mpsc::channel(16);
        tokio::spawn(async move {
            let _conn = conn; // the connection lives as long as the stream
            let mut body = response.into_body();
            loop {
                let frame = tokio::select! {
                    frame = body.frame() => frame,
                    _ = tx.closed() => return,
                };
                match frame {
                    None => return,
                    Some(Ok(frame)) => {
                        if let Ok(data) = frame.into_data()
                            && tx.send(Ok(data)).await.is_err()
                        {
                            return;
                        }
                    }
                    Some(Err(e)) => {
                        let _ = tx.send(Err(TransportError::Lost(e.to_string()))).await;
                        return;
                    }
                }
            }
        });
        Ok(StreamingResponse { status, chunks: rx })
    }
}
