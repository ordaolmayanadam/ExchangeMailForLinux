//! One TLS connection to the EWS server, carrying HTTP/1.1 requests one after another.
//! NTLM authenticates the connection, so the whole handshake must stay on it.

use std::sync::Arc;

use bytes::Bytes;
use http_body_util::{BodyExt, Full};
use hyper::client::conn::http1::{self, SendRequest};
use hyper_util::rt::TokioIo;
use rustls::pki_types::ServerName;
use tokio::net::TcpStream;
use tokio_rustls::TlsConnector;
use url::Url;

#[derive(Debug)]
pub enum ConnError {
    UnknownIssuer,
    Tls(String),
    Io(String),
    Closed,
}

/// What went wrong, in Turkish, with what to do about it where there is something to do.
pub fn describe(e: &ConnError) -> String {
    match e {
        ConnError::UnknownIssuer => "Sunucunun sertifikası bu bilgisayarda güvenilir değil (sertifika yetkilisi tanınmıyor). \
             Kurum içi bir sertifika yetkilisiyse kök sertifikayı (PEM, .crt) /usr/local/share/ca-certificates/ \
             içine kopyalayıp `sudo update-ca-certificates` çalıştırın, sonra yeniden deneyin."
            .to_string(),
        ConnError::Tls(m) => format!("TLS bağlantısı kurulamadı: {m}"),
        ConnError::Io(m) => format!("Sunucuya ulaşılamadı: {m}"),
        ConnError::Closed => "Sunucu bağlantıyı kapattı.".to_string(),
    }
}

pub struct Response {
    pub status: u16,
    pub www_authenticate: Vec<String>,
    pub body: String,
}

pub struct Conn {
    sender: SendRequest<Full<Bytes>>,
    peer_cert: Vec<u8>,
    host: String,
}

fn tls_error(e: std::io::Error) -> ConnError {
    let inner = e.get_ref().and_then(|i| i.downcast_ref::<rustls::Error>());
    match inner {
        Some(rustls::Error::InvalidCertificate(rustls::CertificateError::UnknownIssuer)) => ConnError::UnknownIssuer,
        Some(other) => ConnError::Tls(other.to_string()),
        None => ConnError::Tls(e.to_string()),
    }
}

impl Conn {
    /// TCP, then TLS checked against the system's root certificates, then HTTP/1.1.
    pub async fn open(url: &Url) -> Result<Conn, ConnError> {
        if url.scheme() != "https" {
            return Err(ConnError::Tls("adres https:// ile başlamalı".into()));
        }
        let host = url.host_str().ok_or_else(|| ConnError::Io("adreste sunucu adı yok".into()))?.to_string();
        let port = url.port_or_known_default().unwrap_or(443);

        let mut roots = rustls::RootCertStore::empty();
        for cert in rustls_native_certs::load_native_certs().certs {
            let _ = roots.add(cert);
        }
        // ring, not aws-lc-rs: no C toolchain beyond the system's for the spike. Post-quantum key exchange
        // is what ring lacks; the production client decides its provider (see the stage 0 report).
        #[allow(deprecated)]
        let provider = Arc::new(rustls::crypto::ring::default_provider());
        let mut config = rustls::ClientConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .map_err(|e| ConnError::Tls(e.to_string()))?
            .with_root_certificates(roots)
            .with_no_client_auth();
        config.alpn_protocols = vec![b"http/1.1".to_vec()];

        let tcp = TcpStream::connect((host.as_str(), port)).await.map_err(|e| ConnError::Io(e.to_string()))?;
        let name = ServerName::try_from(host.clone()).map_err(|e| ConnError::Tls(e.to_string()))?;
        let tls = TlsConnector::from(Arc::new(config)).connect(name, tcp).await.map_err(tls_error)?;
        let peer_cert = tls
            .get_ref()
            .1
            .peer_certificates()
            .and_then(|c| c.first())
            .map(|c| c.to_vec())
            .unwrap_or_default();

        let (sender, connection) =
            http1::handshake(TokioIo::new(tls)).await.map_err(|e| ConnError::Io(e.to_string()))?;
        tokio::spawn(async move {
            let _ = connection.await;
        });
        let host = if url.port().is_some() { format!("{host}:{port}") } else { host };
        Ok(Conn { sender, peer_cert, host })
    }

    /// The server's leaf certificate (DER), for the channel binding.
    pub fn peer_cert(&self) -> &[u8] {
        &self.peer_cert
    }

    /// A POST on this connection; waits for the previous one to finish.
    pub async fn post(&mut self, path: &str, headers: &[(&str, String)], body: &str) -> Result<Response, ConnError> {
        self.sender.ready().await.map_err(|_| ConnError::Closed)?;
        let mut request = hyper::Request::post(path)
            .header("Host", &self.host)
            .header("Content-Type", "text/xml; charset=utf-8");
        for (name, value) in headers {
            request = request.header(*name, value);
        }
        let request = request
            .body(Full::new(Bytes::from(body.to_string())))
            .map_err(|e| ConnError::Io(e.to_string()))?;
        let response = self.sender.send_request(request).await.map_err(|e| {
            if e.is_closed() || e.is_incomplete_message() || e.is_canceled() {
                ConnError::Closed
            } else {
                ConnError::Io(e.to_string())
            }
        })?;
        let status = response.status().as_u16();
        let www_authenticate = response
            .headers()
            .get_all("www-authenticate")
            .iter()
            .filter_map(|v| v.to_str().ok().map(str::to_string))
            .collect();
        let bytes = response.into_body().collect().await.map_err(|_| ConnError::Closed)?.to_bytes();
        Ok(Response { status, www_authenticate, body: String::from_utf8_lossy(&bytes).into_owned() })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_issuer_message_explains_ca_install() {
        let m = describe(&ConnError::UnknownIssuer);
        assert!(m.contains("/usr/local/share/ca-certificates/"));
        assert!(m.contains("update-ca-certificates"));
    }
}
