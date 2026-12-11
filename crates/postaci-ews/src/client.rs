//! The EWS client: the SOAP envelope, time limits, retries and the password lock — the Windows version's
//! `EwsClient` "SOAP plumbing" region. The operations live in `ops/*`.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::Duration;

use chrono::{DateTime, Local};
use tokio::sync::watch;
use url::Url;

use crate::error::{EwsError, Unreachable};
use crate::model::{Importance, ItemId, MailboxAddress, Time};
use crate::transport::{HttpRequest, Transport, TransportError};
use crate::xml::{self, El, ns, t};

const MAX_BUSY_RETRIES: usize = 2;
pub(crate) const WELL_KNOWN_IDS: [&str; 7] = ["msgfolderroot", "inbox", "drafts", "sentitems", "deleteditems", "junkemail", "outbox"];

#[derive(Debug, Clone)]
pub struct ClientOptions {
    /// How long a request that only reads (a list, a message) waits for the server.
    pub read_timeout: Duration,
    /// How long the other requests wait: sending, changes, searches, and attachments, which can be large.
    pub long_timeout: Duration,
    /// The waits before a request that only reads is sent again after a lost connection, a time-out or a gateway
    /// error; requests that change something are never sent twice.
    pub connection_retry_delays: Vec<Duration>,
}

impl Default for ClientOptions {
    fn default() -> Self {
        ClientOptions {
            read_timeout: Duration::from_secs(30),
            long_timeout: Duration::from_secs(100),
            connection_retry_delays: vec![Duration::from_millis(500), Duration::from_secs(2)],
        }
    }
}

/// An EWS client for one mailbox. Cheap to clone; clones share the connection state and the password lock.
#[derive(Clone)]
pub struct EwsClient {
    inner: Arc<Inner>,
}

struct Inner {
    url: Url,
    transport: Arc<dyn Transport>,
    options: ClientOptions,
    anchor_mailbox: RwLock<Option<String>>,
    time_zone_id: RwLock<Option<String>>,
    password_refused: AtomicBool,
    reachable: watch::Sender<bool>,
    last_contact: Mutex<Option<DateTime<Local>>>,
    /// Exchange-internal address (lowercase) → SMTP address, or None when the directory no longer knows it; for the
    /// session.
    legacy_addresses: Mutex<HashMap<String, Option<String>>>,
}

enum SendError {
    Busy { message: String, back_off: Duration },
    Ews(EwsError),
}

impl From<EwsError> for SendError {
    fn from(e: EwsError) -> Self {
        SendError::Ews(e)
    }
}

impl EwsClient {
    pub fn new(url: Url, transport: Arc<dyn Transport>, options: ClientOptions) -> EwsClient {
        EwsClient {
            inner: Arc::new(Inner {
                url,
                transport,
                options,
                anchor_mailbox: RwLock::new(None),
                time_zone_id: RwLock::new(crate::tz::local_windows_zone()),
                password_refused: AtomicBool::new(false),
                reachable: watch::Sender::new(true),
                last_contact: Mutex::new(None),
                legacy_addresses: Mutex::new(HashMap::new()),
            }),
        }
    }

    pub(crate) fn legacy_addresses(&self) -> &Mutex<HashMap<String, Option<String>>> {
        &self.inner.legacy_addresses
    }

    pub fn ews_url(&self) -> &Url {
        &self.inner.url
    }

    pub(crate) fn transport(&self) -> &Arc<dyn Transport> {
        &self.inner.transport
    }

    /// Mailbox sent as `X-AnchorMailbox`, so a multi-server Exchange routes every request (and the streaming
    /// subscription in particular) to the server that holds the mailbox.
    pub fn set_anchor_mailbox(&self, mailbox: Option<String>) {
        *self.inner.anchor_mailbox.write().unwrap() = mailbox;
    }

    /// Windows time zone id sent with calendar requests so all-day events and views use local time.
    pub fn set_time_zone_id(&self, id: Option<String>) {
        *self.inner.time_zone_id.write().unwrap() = id;
    }

    pub fn time_zone_id(&self) -> Option<String> {
        self.inner.time_zone_id.read().unwrap().clone()
    }

    /// False from a request that could not reach the server (after its retries) until one that does.
    pub fn is_reachable(&self) -> bool {
        *self.inner.reachable.borrow()
    }

    /// Changes of [`is_reachable`](Self::is_reachable); a value is written only when it changes.
    pub fn reachability(&self) -> watch::Receiver<bool> {
        self.inner.reachable.subscribe()
    }

    /// The server refused the credentials. From then on nothing is sent: every request would be another wrong
    /// password for the domain controller to count, and enough of them lock the account.
    pub fn password_refused(&self) -> bool {
        self.inner.password_refused.load(Ordering::SeqCst)
    }

    /// When the server last answered; `None` before the first answer.
    pub fn last_contact(&self) -> Option<DateTime<Local>> {
        *self.inner.last_contact.lock().unwrap()
    }

    pub(crate) fn set_reachable(&self, reachable: bool) {
        if reachable {
            *self.inner.last_contact.lock().unwrap() = Some(Local::now());
        }
        self.inner.reachable.send_if_modified(|v| {
            if *v == reachable {
                false
            } else {
                *v = reachable;
                true
            }
        });
    }

    pub(crate) fn check_password(&self) -> Result<(), EwsError> {
        if self.password_refused() { Err(EwsError::PasswordRefused) } else { Ok(()) }
    }

    pub(crate) fn refuse_password(&self) -> EwsError {
        self.inner.password_refused.store(true, Ordering::SeqCst);
        EwsError::PasswordRefused
    }

    /// The POST of `op` in a SOAP envelope, with the routing header.
    pub(crate) fn build_request(&self, op: El, with_tz: bool) -> HttpRequest {
        let mut header = Vec::new();
        if with_tz && let Some(tz) = self.time_zone_id() {
            header.push(t("TimeZoneContext").child(t("TimeZoneDefinition").attr("Id", tz)));
        }
        let mut headers = vec![
            ("Content-Type".to_owned(), "text/xml; charset=utf-8".to_owned()),
            ("User-Agent".to_owned(), "Postaci/1.0".to_owned()),
        ];
        if let Some(anchor) = self.inner.anchor_mailbox.read().unwrap().clone().filter(|a| !a.is_empty()) {
            headers.push(("X-AnchorMailbox".to_owned(), anchor));
        }
        HttpRequest { url: self.inner.url.clone(), headers, body: xml::envelope(op, header) }
    }

    /// Sends `op` and returns the first element of the SOAP body, applying the time limits and retries.
    pub(crate) async fn execute(&self, op: El, with_tz: bool) -> Result<El, EwsError> {
        let name = op.name.clone();
        let reads = only_reads(&name);
        // Attachments can be large, and a search in a big mailbox can take the server a while.
        let slow = name == "GetAttachment" || op.get(ns::M, "QueryString").is_some();
        let timeout = if reads && !slow { self.inner.options.read_timeout } else { self.inner.options.long_timeout };
        let (mut busy, mut lost) = (0usize, 0usize);
        loop {
            let req = self.build_request(op.clone(), with_tz);
            match self.send_soap(&name, req, timeout).await {
                Ok(el) => return Ok(el),
                Err(SendError::Busy { message, back_off }) => {
                    if busy >= MAX_BUSY_RETRIES {
                        return Err(EwsError::Server { code: Some("ErrorServerBusy".into()), message });
                    }
                    busy += 1;
                    tokio::time::sleep(back_off).await;
                }
                Err(SendError::Ews(e @ EwsError::Unreachable(_))) => {
                    let delays = &self.inner.options.connection_retry_delays;
                    if reads && lost < delays.len() {
                        tokio::time::sleep(delays[lost]).await;
                        lost += 1;
                    } else {
                        self.set_reachable(false);
                        return Err(e);
                    }
                }
                Err(SendError::Ews(e)) => return Err(e),
            }
        }
    }

    async fn send_soap(&self, name: &str, req: HttpRequest, timeout: Duration) -> Result<El, SendError> {
        self.check_password()?;
        let started = std::time::Instant::now();
        let resp = match tokio::time::timeout(timeout, self.inner.transport.post(req)).await {
            Err(_) => return Err(EwsError::Unreachable(Unreachable::Timeout).into()),
            Ok(Err(TransportError::Lost(m))) => return Err(EwsError::Unreachable(Unreachable::Lost(m)).into()),
            Ok(Err(TransportError::Tls(m))) => return Err(EwsError::Tls(m).into()),
            Ok(Ok(r)) => r,
        };
        tracing::debug!(op = name, status = resp.status, ms = started.elapsed().as_millis() as u64, "ews");
        // A proxy or load balancer in front of Exchange that could not reach it.
        if matches!(resp.status, 502..=504) {
            return Err(EwsError::Unreachable(Unreachable::Gateway(resp.status)).into());
        }
        self.set_reachable(true);
        if resp.status == 401 {
            return Err(self.refuse_password().into());
        }
        let doc = xml::parse(&resp.body).map_err(|_| EwsError::UnexpectedResponse { status: resp.status })?;
        check_fault(&doc)?;
        if !(200..300).contains(&resp.status) {
            return Err(EwsError::Server { code: None, message: format!("HTTP {}", resp.status) }.into());
        }
        body_of(doc).map_err(SendError::Ews)
    }
}

/// Operations that only read, so sending one again changes nothing.
fn only_reads(op: &str) -> bool {
    op.starts_with("Get") || op.starts_with("Find") || op == "ResolveNames" || op == "ExpandDL"
}

/// A SOAP fault as an error; a busy server is an error too (for answers that are not retried).
pub(crate) fn check_fault_ews(doc: &El) -> Result<(), EwsError> {
    check_fault(doc).map_err(|e| match e {
        SendError::Busy { message, .. } => EwsError::Server { code: Some("ErrorServerBusy".into()), message },
        SendError::Ews(e) => e,
    })
}

fn check_fault(doc: &El) -> Result<(), SendError> {
    let Some(fault) = doc.descendants().into_iter().find(|e| e.is(ns::SOAP, "Fault")) else {
        return Ok(());
    };
    // Fault details use the .../2006/errors namespace, so match on local names.
    let desc = fault.descendants();
    let code = desc.iter().find(|e| e.local() == "ResponseCode").map(|e| e.value());
    let message = desc
        .iter()
        .find(|e| e.local() == "Message")
        .map(|e| e.value())
        .or_else(|| fault.child_value("", "faultstring"))
        .unwrap_or_else(|| "SOAP fault".into());
    if code.as_deref() == Some("ErrorServerBusy") {
        return Err(SendError::Busy { message, back_off: parse_back_off(fault) });
    }
    Err(EwsError::Server { code, message }.into())
}

fn parse_back_off(fault: &El) -> Duration {
    let ms = fault
        .descendants()
        .into_iter()
        .find(|e| e.local() == "Value" && e.attr_value("Name") == Some("BackOffMilliseconds"))
        .and_then(|e| e.value().trim().parse::<u64>().ok())
        .unwrap_or(2000);
    Duration::from_millis(ms.clamp(500, 30_000))
}

pub(crate) fn body_of(doc: El) -> Result<El, EwsError> {
    let body = doc
        .children
        .into_iter()
        .filter_map(|n| match n {
            xml::Node::El(e) if e.is(ns::SOAP, "Body") => Some(e),
            _ => None,
        })
        .next()
        .ok_or(EwsError::EmptyResponse)?;
    body.children
        .into_iter()
        .find_map(|n| match n {
            xml::Node::El(e) => Some(e),
            xml::Node::Text(_) => None,
        })
        .ok_or(EwsError::EmptyResponse)
}

// ---- Shared reading and writing helpers (the Windows version's `Xml.cs` and the end of `EwsClient.cs`) ----

pub(crate) fn response_messages(resp: &El) -> impl Iterator<Item = &El> {
    resp.get(ns::M, "ResponseMessages").into_iter().flat_map(|r| r.elements())
}

/// The message itself, or its error.
pub(crate) fn ok(msg: &El) -> Result<&El, EwsError> {
    if msg.attr_value("ResponseClass") != Some("Error") {
        return Ok(msg);
    }
    let code = msg.child_value(ns::M, "ResponseCode");
    let message = msg.child_value(ns::M, "MessageText").or_else(|| code.clone()).unwrap_or_default();
    Err(EwsError::Server { code, message })
}

/// The first response message, which must not be an error.
pub(crate) fn single(resp: &El) -> Result<&El, EwsError> {
    ok(response_messages(resp).next().ok_or_else(|| EwsError::Malformed("no response message".into()))?)
}

/// The item no longer exists under this id: deleted or moved (which gives it a new id) in another client.
pub(crate) fn is_gone(msg: &El) -> bool {
    msg.child_value(ns::M, "ResponseCode").as_deref() == Some("ErrorItemNotFound")
}

pub(crate) fn ok_unless_gone(msg: &El) -> Result<(), EwsError> {
    if is_gone(msg) { Ok(()) } else { ok(msg).map(|_| ()) }
}

pub(crate) fn field(uri: &str) -> El {
    t("FieldURI").attr("FieldURI", uri)
}

pub(crate) fn distinguished_folder(id: &str) -> El {
    t("DistinguishedFolderId").attr("Id", id)
}

pub(crate) fn folder_id_el(id: &str) -> El {
    t("FolderId").attr("Id", id)
}

/// A folder id, or one of the well-known names as a distinguished id. Real folder ids are long base64 strings.
pub(crate) fn folder_ref(id: &str) -> El {
    if WELL_KNOWN_IDS.contains(&id) { distinguished_folder(id) } else { folder_id_el(id) }
}

pub(crate) fn item_id_el(id: &ItemId, name: &str) -> El {
    t(name).attr("Id", id.id.clone()).opt_attr("ChangeKey", id.change_key.clone())
}

pub(crate) fn mailbox_el(address: &str) -> El {
    t("Mailbox").child(t("EmailAddress").text(address))
}

pub(crate) fn parse_item_id(el: Option<&El>) -> Result<ItemId, EwsError> {
    let el = el.ok_or_else(|| EwsError::Malformed("item id missing".into()))?;
    let id = el.attr_value("Id").ok_or_else(|| EwsError::Malformed("item id missing".into()))?;
    Ok(ItemId::new(id, el.attr_value("ChangeKey").map(str::to_owned)))
}

pub(crate) fn parse_mailbox(mailbox: Option<&El>) -> Option<MailboxAddress> {
    let mailbox = mailbox?;
    let name = mailbox.child_value(ns::T, "Name");
    let address = mailbox.child_value(ns::T, "EmailAddress").unwrap_or_default();
    if name.is_none() && address.is_empty() {
        return None;
    }
    Some(MailboxAddress { name, address })
}

pub(crate) fn parse_mailbox_list(list: Option<&El>) -> Vec<MailboxAddress> {
    list.map(|l| l.all(ns::T, "Mailbox").filter_map(|m| parse_mailbox(Some(m))).collect()).unwrap_or_default()
}

pub(crate) fn parse_importance(el: Option<&El>) -> Importance {
    match el.map(|e| e.value()).as_deref() {
        Some("Low") => Importance::Low,
        Some("High") => Importance::High,
        _ => Importance::Normal,
    }
}

/// `xs:boolean`.
pub(crate) fn parse_bool(s: &str) -> Option<bool> {
    match s.trim() {
        "true" | "1" => Some(true),
        "false" | "0" => Some(false),
        _ => None,
    }
}

/// `xs:dateTime`. A time without an offset is taken as UTC.
pub(crate) fn parse_time(s: &str) -> Option<Time> {
    let s = s.trim();
    DateTime::parse_from_rfc3339(s).ok().or_else(|| {
        chrono::NaiveDateTime::parse_from_str(s, "%Y-%m-%dT%H:%M:%S%.f").ok().map(|n| n.and_utc().fixed_offset())
    })
}

/// Typed reads of a `t:` child, like the Windows version's `(bool?)el.Element(TNs + name)` casts.
pub(crate) trait ChildExt {
    fn t_str(&self, name: &str) -> Option<String>;
    fn t_bool(&self, name: &str) -> Option<bool>;
    fn t_i32(&self, name: &str) -> Option<i32>;
    fn t_i64(&self, name: &str) -> Option<i64>;
    fn t_time(&self, name: &str) -> Option<Time>;
}

impl ChildExt for El {
    fn t_str(&self, name: &str) -> Option<String> {
        self.child_value(ns::T, name)
    }
    fn t_bool(&self, name: &str) -> Option<bool> {
        self.t_str(name).as_deref().and_then(parse_bool)
    }
    fn t_i32(&self, name: &str) -> Option<i32> {
        self.t_str(name).and_then(|s| s.trim().parse().ok())
    }
    fn t_i64(&self, name: &str) -> Option<i64> {
        self.t_str(name).and_then(|s| s.trim().parse().ok())
    }
    fn t_time(&self, name: &str) -> Option<Time> {
        self.t_str(name).as_deref().and_then(parse_time)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fake::{ok_body, FakeEwsServer, FakeReply};
    use crate::xml::{m, ns, t};
    use crate::{EwsError, TransportError, Unreachable};
    use std::time::Duration;

    fn zero_delays() -> ClientOptions {
        ClientOptions { connection_retry_delays: vec![Duration::ZERO, Duration::ZERO], ..ClientOptions::default() }
    }

    const EMPTY_FIND_ITEM: &str = r#"<m:FindItemResponse><m:ResponseMessages><m:FindItemResponseMessage ResponseClass="Success"><m:ResponseCode>NoError</m:ResponseCode><m:RootFolder TotalItemsInView="0" IncludesLastItemInRange="true"><t:Items /></m:RootFolder></m:FindItemResponseMessage></m:ResponseMessages></m:FindItemResponse>"#;

    fn busy_fault(back_off_ms: u64) -> String {
        format!(
            r#"<s:Envelope xmlns:s="http://schemas.xmlsoap.org/soap/envelope/"><s:Body><s:Fault>
              <faultcode xmlns:a="{t}">a:ErrorServerBusy</faultcode><faultstring>The server cannot service this request right now.</faultstring>
              <detail><e:ResponseCode xmlns:e="http://schemas.microsoft.com/exchange/services/2006/errors">ErrorServerBusy</e:ResponseCode>
                <e:Message xmlns:e="http://schemas.microsoft.com/exchange/services/2006/errors">The server cannot service this request right now. Try again later.</e:Message>
                <t:MessageXml xmlns:t="{t}"><t:Value Name="BackOffMilliseconds">{back_off_ms}</t:Value></t:MessageXml></detail>
            </s:Fault></s:Body></s:Envelope>"#,
            t = ns::T
        )
    }

    #[tokio::test]
    async fn error_response_class_becomes_server_error_with_code() {
        let server = FakeEwsServer::new();
        server.on(
            "GetItem",
            r#"<m:GetItemResponse><m:ResponseMessages><m:GetItemResponseMessage ResponseClass="Error">
              <m:MessageText>The specified object was not found in the store.</m:MessageText><m:ResponseCode>ErrorItemNotFound</m:ResponseCode>
            </m:GetItemResponseMessage></m:ResponseMessages></m:GetItemResponse>"#,
        );
        let resp = server.client().execute(m("GetItem"), false).await.unwrap();
        match single(&resp) {
            Err(EwsError::Server { code, message }) => {
                assert_eq!(code.as_deref(), Some("ErrorItemNotFound"));
                assert!(message.contains("not found"));
            }
            other => panic!("{other:?}"),
        }
    }

    #[tokio::test]
    async fn unauthorized_becomes_password_refused() {
        let server = FakeEwsServer::new();
        server.on_reply("GetFolder", FakeReply::Status(401, String::new()));
        let r = server.client().execute(m("GetFolder"), false).await;
        assert!(matches!(r, Err(EwsError::PasswordRefused)));
    }

    #[tokio::test(start_paused = true)]
    async fn server_busy_fault_is_retried() {
        let server = FakeEwsServer::new();
        server.on_reply("GetFolder", FakeReply::Status(500, busy_fault(10)));
        server.on("GetFolder", &ok_body("GetFolder", ""));
        server.client().execute(m("GetFolder"), false).await.unwrap();
        assert_eq!(server.requests().len(), 2);
    }

    #[tokio::test]
    async fn a_read_is_sent_again_after_a_dropped_connection() {
        let server = FakeEwsServer::new();
        server.on_reply("FindItem", FakeReply::Error(TransportError::Lost("Connection reset".into())));
        server.on_reply("FindItem", FakeReply::Status(504, String::new()));
        server.on("FindItem", EMPTY_FIND_ITEM);
        let client = server.client_with(zero_delays());
        let changes = client.reachability();
        client.execute(m("FindItem"), false).await.unwrap();
        assert_eq!(server.operations().len(), 3);
        assert!(client.is_reachable());
        assert!(!changes.has_changed().unwrap());
        assert!(client.last_contact().is_some());
    }

    #[tokio::test]
    async fn a_change_is_never_sent_twice_and_a_lost_connection_is_reported() {
        let server = FakeEwsServer::new();
        server.on_reply("MoveItem", FakeReply::Error(TransportError::Lost("Connection reset".into())));
        let client = server.client_with(zero_delays());
        let mut changes = client.reachability();
        let r = client.execute(m("MoveItem"), false).await;
        assert!(matches!(r, Err(EwsError::Unreachable(Unreachable::Lost(_)))));
        assert_eq!(server.operations().len(), 1);
        assert!(!client.is_reachable());
        assert!(changes.has_changed().unwrap());
        assert!(!*changes.borrow_and_update());
    }

    #[tokio::test]
    async fn a_server_error_is_not_a_lost_connection() {
        let server = FakeEwsServer::new();
        server.on_reply("FindItem", FakeReply::Status(500, "<html>Error</html>".into()));
        let client = server.client_with(zero_delays());
        let r = client.execute(m("FindItem"), false).await;
        assert!(matches!(r, Err(ref e) if !matches!(e, EwsError::Unreachable(_))), "{r:?}");
        assert_eq!(server.operations().len(), 1);
        assert!(client.is_reachable());
    }

    #[tokio::test(start_paused = true)]
    async fn a_read_gives_up_after_its_short_time_limit_but_a_change_waits_longer() {
        let server = FakeEwsServer::new();
        let slow = |op: &str| FakeReply::After(Duration::from_millis(400), Box::new(FakeReply::Status(200, crate::fake::envelope(&ok_body(op, "")))));
        server.on_reply("FindItem", slow("FindItem"));
        server.on_reply("UpdateItem", slow("UpdateItem"));
        server.on_reply("FindItem", slow("FindItem"));
        let client = server.client_with(ClientOptions {
            read_timeout: Duration::from_millis(100),
            long_timeout: Duration::from_secs(10),
            connection_retry_delays: vec![],
        });
        let r = client.execute(m("FindItem"), false).await;
        assert!(matches!(r, Err(EwsError::Unreachable(Unreachable::Timeout))), "{r:?}");
        // A change gets the long limit.
        client.execute(m("UpdateItem"), false).await.unwrap();
        // So does a search, which can take a big mailbox's server a while.
        client.execute(m("FindItem").child(m("QueryString").text("rapor")), false).await.unwrap();
    }

    #[tokio::test]
    async fn cancelling_is_not_a_time_out() {
        let server = FakeEwsServer::new();
        server.on_reply("FindItem", FakeReply::Never);
        let client = server.client();
        let changes = client.reachability();
        let r = tokio::time::timeout(Duration::from_millis(10), client.execute(m("FindItem"), false)).await;
        assert!(r.is_err());
        assert!(client.is_reachable());
        assert!(!changes.has_changed().unwrap());
        assert_eq!(server.operations().len(), 1);
    }

    #[tokio::test]
    async fn a_connection_cut_off_during_the_secure_handshake_is_a_lost_connection_and_tried_again() {
        let server = FakeEwsServer::new();
        server.on_reply("FindItem", FakeReply::Error(TransportError::Lost("TLS handshake: connection reset".into())));
        server.on("FindItem", EMPTY_FIND_ITEM);
        let client = server.client_with(ClientOptions { connection_retry_delays: vec![Duration::ZERO], ..ClientOptions::default() });
        client.execute(m("FindItem"), false).await.unwrap();
        assert_eq!(server.operations().len(), 2);
    }

    #[tokio::test]
    async fn an_untrusted_certificate_is_not_a_lost_connection() {
        let server = FakeEwsServer::new();
        server.on_reply("FindItem", FakeReply::Error(TransportError::Tls("UnknownIssuer".into())));
        let client = server.client_with(ClientOptions { connection_retry_delays: vec![Duration::ZERO], ..ClientOptions::default() });
        let r = client.execute(m("FindItem"), false).await;
        assert!(matches!(r, Err(EwsError::Tls(_))), "{r:?}");
        assert_eq!(server.operations().len(), 1);
        assert!(client.is_reachable());
    }

    #[tokio::test]
    async fn once_the_password_is_refused_nothing_more_is_sent_so_the_account_is_not_locked() {
        let server = FakeEwsServer::new();
        server.on_reply("GetFolder", FakeReply::Status(401, String::new()));
        let client = server.client_with(ClientOptions { connection_retry_delays: vec![Duration::ZERO], ..ClientOptions::default() });
        assert!(matches!(client.execute(m("GetFolder"), false).await, Err(EwsError::PasswordRefused)));
        assert!(matches!(client.execute(m("GetFolder"), false).await, Err(EwsError::PasswordRefused)));
        assert!(matches!(client.execute(m("FindItem"), false).await, Err(EwsError::PasswordRefused)));
        assert_eq!(server.operations().len(), 1);
        assert!(client.password_refused());
    }

    #[tokio::test]
    async fn password_refused_blocks_every_later_request() {
        let server = FakeEwsServer::new();
        server.on_reply("FindItem", FakeReply::Status(401, String::new()));
        let client = server.client();
        let _ = client.execute(m("FindItem"), false).await;
        for op in ["GetItem", "UpdateItem", "CreateItem"] {
            assert!(matches!(client.execute(m(op), false).await, Err(EwsError::PasswordRefused)));
        }
        // (The streaming connection's side is tested with the ported test in ops::streaming.)
        assert_eq!(server.requests().len(), 1);
    }

    #[tokio::test]
    async fn sends_anchor_and_content_type() {
        let server = FakeEwsServer::new();
        server.on("GetFolder", &ok_body("GetFolder", ""));
        let client = server.client();
        client.set_anchor_mailbox(Some("ali@x".into()));
        client.execute(m("GetFolder"), false).await.unwrap();
        assert_eq!(server.anchor_mailboxes(), vec![Some("ali@x".to_string())]);
        let h = &server.http_headers()[0];
        assert!(h.contains(&("Content-Type".into(), "text/xml; charset=utf-8".into())));
        assert!(h.contains(&("User-Agent".into(), "Postaci/1.0".into())));
    }

    #[tokio::test]
    async fn time_zone_header_only_when_asked() {
        let server = FakeEwsServer::new();
        server.on("FindItem", EMPTY_FIND_ITEM);
        server.on("FindItem", EMPTY_FIND_ITEM);
        let client = server.client();
        client.set_time_zone_id(Some("Turkey Standard Time".into()));
        client.execute(m("FindItem"), false).await.unwrap();
        client.execute(m("FindItem"), true).await.unwrap();
        let headers = server.headers();
        assert!(headers[0].as_ref().unwrap().get(ns::T, "TimeZoneContext").is_none());
        let tz = headers[1].as_ref().unwrap().get(ns::T, "TimeZoneContext").unwrap();
        assert_eq!(tz.get(ns::T, "TimeZoneDefinition").unwrap().attr_value("Id"), Some("Turkey Standard Time"));
        assert!(headers[1].as_ref().unwrap().get(ns::T, "RequestServerVersion").is_some());
        let _ = t("x");
    }

    #[tokio::test]
    async fn gateway_error_is_lost_connection_for_reads() {
        let server = FakeEwsServer::new();
        server.on_reply("FindItem", FakeReply::Status(503, String::new()));
        server.on("FindItem", EMPTY_FIND_ITEM);
        server.client_with(zero_delays()).execute(m("FindItem"), false).await.unwrap();
        assert_eq!(server.operations().len(), 2);
    }

    #[tokio::test(start_paused = true)]
    async fn busy_backoff_is_clamped() {
        let server = FakeEwsServer::new();
        server.on_reply("GetFolder", FakeReply::Status(500, busy_fault(999_999)));
        server.on("GetFolder", &ok_body("GetFolder", ""));
        let started = tokio::time::Instant::now();
        server.client().execute(m("GetFolder"), false).await.unwrap();
        let waited = started.elapsed();
        assert!(waited >= Duration::from_secs(30) && waited < Duration::from_secs(31), "{waited:?}");
    }
}
