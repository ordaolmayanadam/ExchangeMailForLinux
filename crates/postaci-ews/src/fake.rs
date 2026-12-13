//! An in-memory EWS endpoint: answers each SOAP operation with a canned body and records the requests. The Windows
//! version's `FakeEwsServer`. Public behind the `fake` feature so later crates' tests can use it.

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use bytes::Bytes;

use crate::client::{ClientOptions, EwsClient};
use crate::transport::{HttpRequest, HttpResponse, StreamingResponse, Transport, TransportError};
use crate::xml::{self, El, ns};

pub const EWS_URL: &str = "https://mail.test.local/EWS/Exchange.asmx";

/// What the fake answers with.
#[derive(Debug)]
pub enum FakeReply {
    /// An HTTP status and the raw body.
    Status(u16, String),
    /// A redirect (301, 302...) to this address.
    Redirect(u16, String),
    /// The transport fails.
    Error(TransportError),
    /// No answer, ever (to hold a request in flight).
    Never,
    /// The reply, after a wait.
    After(Duration, Box<FakeReply>),
}

enum Entry {
    Reply(FakeReply),
    /// The answer depends on the request (requests that run at once arrive in any order).
    Answer(Box<dyn FnOnce(&El) -> String + Send>),
    Stream { status: u16, chunks: Vec<Vec<u8>> },
}

#[derive(Default)]
struct State {
    ops: HashMap<String, VecDeque<Entry>>,
    urls: HashMap<String, VecDeque<FakeReply>>,
    requests: Vec<El>,
    headers: Vec<Option<El>>,
    http_headers: Vec<Vec<(String, String)>>,
    anchors: Vec<Option<String>>,
    urls_seen: Vec<String>,
    url_bodies: Vec<String>,
}

#[derive(Clone, Default)]
pub struct FakeEwsServer {
    state: Arc<Mutex<State>>,
}

/// Wraps the inner XML of `soap:Body` (with `m:`/`t:` prefixes) in an envelope, as Exchange sends it.
pub fn envelope(body: &str) -> String {
    format!(
        r#"<s:Envelope xmlns:s="{soap}"><s:Header><h:ServerVersionInfo xmlns:h="{t}" MajorVersion="15" MinorVersion="2" /></s:Header><s:Body xmlns:m="{m}" xmlns:t="{t}">{body}</s:Body></s:Envelope>"#,
        soap = ns::SOAP,
        t = ns::T,
        m = ns::M
    )
}

/// A successful response with one message: the Windows tests' `Ok` helper.
pub fn ok_body(op: &str, inner: &str) -> String {
    format!(
        r#"<m:{op}Response><m:ResponseMessages><m:{op}ResponseMessage ResponseClass="Success"><m:ResponseCode>NoError</m:ResponseCode>{inner}</m:{op}ResponseMessage></m:ResponseMessages></m:{op}Response>"#
    )
}

impl FakeEwsServer {
    pub fn new() -> FakeEwsServer {
        FakeEwsServer::default()
    }

    /// Queues a successful SOAP body (the inner XML of `soap:Body`, using `m:`/`t:` prefixes).
    pub fn on(&self, op: &str, body_xml: &str) -> &Self {
        self.on_reply(op, FakeReply::Status(200, envelope(body_xml)))
    }

    pub fn on_reply(&self, op: &str, reply: FakeReply) -> &Self {
        self.state.lock().unwrap().ops.entry(op.to_owned()).or_default().push_back(Entry::Reply(reply));
        self
    }

    /// Queues an answer made from the request: the closure gets the operation element and returns the inner XML
    /// of `soap:Body`.
    pub fn on_fn(&self, op: &str, answer: impl FnOnce(&El) -> String + Send + 'static) -> &Self {
        self.state.lock().unwrap().ops.entry(op.to_owned()).or_default().push_back(Entry::Answer(Box::new(answer)));
        self
    }

    /// Queues a streaming answer: the status, then each chunk as it is read, then the end of the body.
    pub fn on_stream(&self, op: &str, status: u16, chunks: Vec<Vec<u8>>) -> &Self {
        self.state.lock().unwrap().ops.entry(op.to_owned()).or_default().push_back(Entry::Stream { status, chunks });
        self
    }

    /// Queues an answer for a request to this address that is not a SOAP request (Autodiscover).
    pub fn on_url(&self, url: &str, reply: FakeReply) -> &Self {
        self.state.lock().unwrap().urls.entry(url.to_owned()).or_default().push_back(reply);
        self
    }

    pub fn client(&self) -> EwsClient {
        self.client_with(ClientOptions::default())
    }

    pub fn client_with(&self, options: ClientOptions) -> EwsClient {
        EwsClient::new(EWS_URL.parse().unwrap(), Arc::new(self.clone()), options)
    }

    /// The operation element of every SOAP request, in order.
    pub fn requests(&self) -> Vec<El> {
        self.state.lock().unwrap().requests.clone()
    }

    /// The only request for `op`; panics unless there is exactly one.
    pub fn request(&self, op: &str) -> El {
        let all: Vec<El> = self.requests().into_iter().filter(|r| r.name == op).collect();
        assert_eq!(all.len(), 1, "expected one {op} request, got {}", all.len());
        all.into_iter().next().unwrap()
    }

    /// The `soap:Header` of every SOAP request.
    pub fn headers(&self) -> Vec<Option<El>> {
        self.state.lock().unwrap().headers.clone()
    }

    pub fn http_headers(&self) -> Vec<Vec<(String, String)>> {
        self.state.lock().unwrap().http_headers.clone()
    }

    /// The `X-AnchorMailbox` header of each SOAP request.
    pub fn anchor_mailboxes(&self) -> Vec<Option<String>> {
        self.state.lock().unwrap().anchors.clone()
    }

    pub fn operations(&self) -> Vec<String> {
        self.requests().into_iter().map(|r| r.name).collect()
    }

    /// The body of every request answered by an `on_url` reply, in order.
    pub fn url_bodies(&self) -> Vec<String> {
        self.state.lock().unwrap().url_bodies.clone()
    }

    /// The address of every request, SOAP or not.
    pub fn urls(&self) -> Vec<String> {
        self.state.lock().unwrap().urls_seen.clone()
    }

    /// Records the request and takes its answer, as one step.
    fn take(&self, req: &HttpRequest) -> Entry {
        let mut s = self.state.lock().unwrap();
        let url = req.url.to_string();
        s.urls_seen.push(url.clone());
        if let Some(q) = s.urls.get_mut(&url)
            && let Some(r) = q.pop_front()
        {
            s.url_bodies.push(req.body.clone());
            return Entry::Reply(r);
        }
        let doc = xml::parse(req.body.as_bytes()).expect("request is XML");
        let header = doc.get(ns::SOAP, "Header").cloned();
        let op = doc
            .get(ns::SOAP, "Body")
            .and_then(|b| b.elements().next())
            .cloned()
            .unwrap_or_else(|| panic!("no canned response for {url}"));
        let anchor = req.headers.iter().find(|(k, _)| k.eq_ignore_ascii_case("X-AnchorMailbox")).map(|(_, v)| v.clone());
        let name = op.name.clone();
        s.requests.push(op.clone());
        s.headers.push(header);
        s.http_headers.push(req.headers.clone());
        s.anchors.push(anchor);
        match s.ops.get_mut(&name).and_then(VecDeque::pop_front) {
            Some(Entry::Answer(f)) => Entry::Reply(FakeReply::Status(200, envelope(&f(&op)))),
            Some(e) => e,
            // As the Windows fake throws: the caller gets an error (a background read-ahead must not poison the lock).
            None => Entry::Reply(FakeReply::Status(500, format!("no canned response for {name}"))),
        }
    }
}

async fn resolve(reply: FakeReply) -> Result<(u16, Vec<(String, String)>, Vec<u8>), TransportError> {
    let mut reply = reply;
    loop {
        match reply {
            FakeReply::Status(s, body) => return Ok((s, Vec::new(), body.into_bytes())),
            FakeReply::Redirect(s, location) => return Ok((s, vec![("Location".to_owned(), location)], Vec::new())),
            FakeReply::Error(e) => return Err(e),
            FakeReply::Never => std::future::pending::<()>().await,
            FakeReply::After(d, r) => {
                tokio::time::sleep(d).await;
                reply = *r;
            }
        }
    }
}

#[async_trait]
impl Transport for FakeEwsServer {
    async fn post(&self, req: HttpRequest) -> Result<HttpResponse, TransportError> {
        match self.take(&req) {
            Entry::Reply(r) => resolve(r).await.map(|(status, headers, body)| HttpResponse { status, headers, body }),
            Entry::Stream { status, chunks } => Ok(HttpResponse { status, headers: Vec::new(), body: chunks.concat() }),
            Entry::Answer(_) => unreachable!("answers are made in take"),
        }
    }

    async fn post_streaming(&self, req: HttpRequest) -> Result<StreamingResponse, TransportError> {
        let (status, chunks) = match self.take(&req) {
            Entry::Reply(r) => {
                let (s, _, body) = resolve(r).await?;
                (s, vec![body])
            }
            Entry::Stream { status, chunks } => (status, chunks),
            Entry::Answer(_) => unreachable!("answers are made in take"),
        };
        let (tx, rx) = tokio::sync::mpsc::channel(chunks.len().max(1));
        for c in chunks {
            tx.try_send(Ok(Bytes::from(c))).expect("channel sized for every chunk");
        }
        Ok(StreamingResponse { status, chunks: rx })
    }
}
