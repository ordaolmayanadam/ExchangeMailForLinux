//! One TLS connection to the server, carrying HTTP/1.1 requests one after another. NTLM authenticates the
//! connection, so a handshake stays on the connection it started on.

use std::sync::Arc;
use std::time::{Duration, Instant};

use bytes::Bytes;
use http_body_util::Full;
use hyper::body::Incoming;
use hyper::client::conn::http1::{self, SendRequest};
use hyper_util::rt::TokioIo;
use rustls::pki_types::ServerName;
use tokio::net::TcpStream;
use tokio_rustls::TlsConnector;
use url::Url;

use crate::transport::TransportError;

/// A connection idle for longer is not used again: servers drop idle connections, and finding out while
/// writing a request would lose it.
pub(crate) const IDLE_LIMIT: Duration = Duration::from_secs(60);

/// What every request on an authenticated connection carries.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum ConnAuth {
    /// The server did not ask for credentials.
    Anonymous,
    /// The `Authorization: Basic …` value, sent with every request.
    Basic(String),
    /// NTLM authenticated the connection itself; requests carry nothing.
    Ntlm,
}

#[derive(Debug)]
pub(crate) enum SendFailure {
    /// The connection was closed before any of the request was written: it may go on another connection.
    NotSent,
    /// The request may have reached the server. It is never sent again.
    Lost(String),
}

impl From<SendFailure> for TransportError {
    fn from(f: SendFailure) -> Self {
        match f {
            SendFailure::NotSent => TransportError::Lost("the connection closed".into()),
            SendFailure::Lost(m) => TransportError::Lost(m),
        }
    }
}

pub(crate) struct Conn {
    sender: SendRequest<Full<Bytes>>,
    peer_cert: Vec<u8>,
    authority: String,
    pub(crate) auth: ConnAuth,
    pub(crate) last_used: Instant,
}

/// A rustls failure is TLS (untrusted certificate, protocol); anything else during the handshake is a lost
/// connection.
fn tls_error(e: std::io::Error) -> TransportError {
    match e.get_ref().and_then(|i| i.downcast_ref::<rustls::Error>()) {
        Some(inner) => TransportError::Tls(inner.to_string()),
        None => TransportError::Lost(e.to_string()),
    }
}

impl Conn {
    /// TCP, then TLS checked against the transport's root certificates, then HTTP/1.1.
    pub(crate) async fn open(url: &Url, tls: Arc<rustls::ClientConfig>) -> Result<Conn, TransportError> {
        let host = url.host_str().ok_or_else(|| TransportError::Lost("the address has no host".into()))?;
        let port = url.port_or_known_default().unwrap_or(443);
        let bare = host.trim_start_matches('[').trim_end_matches(']').to_owned();
        let name = ServerName::try_from(bare.clone()).map_err(|e| TransportError::Tls(e.to_string()))?;
        let tcp = TcpStream::connect((bare.as_str(), port)).await.map_err(|e| TransportError::Lost(e.to_string()))?;
        let tls = TlsConnector::from(tls).connect(name, tcp).await.map_err(tls_error)?;
        let peer_cert =
            tls.get_ref().1.peer_certificates().and_then(|c| c.first()).map(|c| c.to_vec()).unwrap_or_default();
        let (sender, connection) =
            http1::handshake(TokioIo::new(tls)).await.map_err(|e| TransportError::Lost(e.to_string()))?;
        tokio::spawn(async move {
            let _ = connection.await;
        });
        let authority = if url.port().is_some() { format!("{host}:{port}") } else { host.to_owned() };
        Ok(Conn { sender, peer_cert, authority, auth: ConnAuth::Anonymous, last_used: Instant::now() })
    }

    /// The server's leaf certificate (DER), for the channel binding.
    pub(crate) fn peer_cert(&self) -> &[u8] {
        &self.peer_cert
    }

    /// Open, and not idle for too long.
    pub(crate) fn is_usable(&self) -> bool {
        !self.sender.is_closed() && self.last_used.elapsed() < IDLE_LIMIT
    }

    /// A POST on this connection.
    pub(crate) async fn send(
        &mut self,
        url: &Url,
        headers: &[(String, String)],
        authorization: Option<&str>,
        body: Bytes,
    ) -> Result<hyper::Response<Incoming>, SendFailure> {
        if self.sender.ready().await.is_err() {
            return Err(SendFailure::NotSent);
        }
        // hyper leaves the length out of an empty POST; IIS answers that with 411 and closes the connection,
        // so the empty handshake steps would never get the NTLM challenge.
        let mut builder = hyper::Request::post(&url[url::Position::BeforePath..])
            .header(hyper::header::HOST, self.authority.as_str())
            .header(hyper::header::CONTENT_LENGTH, body.len());
        for (name, value) in headers {
            builder = builder.header(name.as_str(), value.as_str());
        }
        if let Some(value) = authorization {
            builder = builder.header(hyper::header::AUTHORIZATION, value);
        }
        let request = builder.body(Full::new(body)).map_err(|e| SendFailure::Lost(e.to_string()))?;
        match self.sender.try_send_request(request).await {
            Ok(response) => Ok(response),
            Err(mut e) => match e.take_message() {
                Some(_) => Err(SendFailure::NotSent),
                None => Err(SendFailure::Lost(e.into_error().to_string())),
            },
        }
    }
}
