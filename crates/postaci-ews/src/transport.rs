//! How requests reach the server. The client sees only this trait: tests use `FakeEwsServer`, the app the
//! NTLM/Basic HTTP transport.

use async_trait::async_trait;

pub struct HttpRequest {
    pub url: url::Url,
    pub headers: Vec<(String, String)>,
    pub body: String,
}

#[derive(Debug)]
pub struct HttpResponse {
    pub status: u16,
    /// The response headers (Autodiscover reads `Location` of a redirect; the transport never follows one).
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

/// A response whose body arrives over time (EWS streaming notifications).
pub struct StreamingResponse {
    pub status: u16,
    pub chunks: tokio::sync::mpsc::Receiver<Result<bytes::Bytes, TransportError>>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum TransportError {
    /// The connection could not be made or broke (reset, closed, refused, cut off during the TLS handshake).
    Lost(String),
    /// The certificate is not trusted, or TLS failed for a protocol reason.
    Tls(String),
}

#[async_trait]
pub trait Transport: Send + Sync {
    /// Sends one request and reads the whole answer. Never sends the request twice: retrying is the client's call.
    async fn post(&self, req: HttpRequest) -> Result<HttpResponse, TransportError>;
    /// Sends one request and hands over the body as it arrives, on a connection of its own.
    async fn post_streaming(&self, req: HttpRequest) -> Result<StreamingResponse, TransportError>;
}
