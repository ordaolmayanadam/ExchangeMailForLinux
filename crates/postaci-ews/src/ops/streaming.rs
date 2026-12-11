//! Streaming notifications: the Windows version's `EwsClient.Streaming.cs`.

use crate::client::{body_of, check_fault_ews, ok, response_messages, single, EwsClient};
use crate::error::{EwsError, Unreachable};
use crate::model::{MailboxEvent, MailboxEventKind};
use crate::transport::TransportError;
use crate::xml::{self, m, ns, t, El};

const STREAMING_EVENT_TYPES: [&str; 6] = ["NewMailEvent", "CreatedEvent", "DeletedEvent", "ModifiedEvent", "MovedEvent", "CopiedEvent"];

fn transport_error(e: TransportError) -> EwsError {
    match e {
        TransportError::Lost(m) => EwsError::Unreachable(Unreachable::Lost(m)),
        TransportError::Tls(m) => EwsError::Tls(m),
    }
}

/// Where the first `</Envelope>` (with any prefix, spaces allowed before `>`) ends in `buf`.
fn envelope_end(buf: &[u8]) -> Option<usize> {
    let mut from = 0;
    while let Some(pos) = buf[from..].windows(2).position(|w| w == b"</") {
        let start = from + pos + 2;
        let mut i = start;
        while i < buf.len() && (buf[i].is_ascii_alphanumeric() || buf[i] == b'_') {
            i += 1;
        }
        // A prefix is a name followed by a colon; without the colon the name itself must be "Envelope".
        let name_start = if i < buf.len() && buf[i] == b':' && i > start { i + 1 } else { start };
        if buf[name_start..].starts_with(b"Envelope") {
            let mut j = name_start + b"Envelope".len();
            while j < buf.len() && buf[j].is_ascii_whitespace() {
                j += 1;
            }
            if j < buf.len() && buf[j] == b'>' {
                return Some(j + 1);
            }
        }
        from = start;
    }
    None
}

/// Removes and returns the first complete envelope in `buf`, or None if none is complete yet. Works on bytes, so a
/// character cut between two reads is whole again by the time its envelope is read.
pub(crate) fn take_envelope(buf: &mut Vec<u8>) -> Option<Vec<u8>> {
    let end = envelope_end(buf)?;
    Some(buf.drain(..end).collect())
}

fn parse_mailbox_event(e: &El) -> MailboxEvent {
    let id = |name: &str| e.get(ns::T, name).and_then(|f| f.attr_value("Id")).map(str::to_owned);
    MailboxEvent {
        kind: match e.local() {
            "NewMailEvent" => MailboxEventKind::NewMail,
            "CreatedEvent" => MailboxEventKind::Created,
            "DeletedEvent" => MailboxEventKind::Deleted,
            "ModifiedEvent" => MailboxEventKind::Modified,
            "MovedEvent" => MailboxEventKind::Moved,
            "CopiedEvent" => MailboxEventKind::Copied,
            _ => MailboxEventKind::Other,
        },
        folder_id: id("FolderId"),
        parent_folder_id: id("ParentFolderId"),
        old_parent_folder_id: id("OldParentFolderId"),
    }
}

/// Handles one streamed envelope; true when the server closed the connection.
fn handle_envelope(bytes: &[u8], on_events: &mut impl FnMut(Vec<MailboxEvent>)) -> Result<bool, EwsError> {
    let doc = xml::parse(bytes.trim_ascii_start()).map_err(|_| EwsError::Malformed("the notification stream could not be read".into()))?;
    check_fault_ews(&doc)?;
    let body = body_of(doc)?;
    let mut closed = false;
    for msg in response_messages(&body) {
        // ErrorSubscriptionNotFound and the like: the caller subscribes again.
        ok(msg)?;
        let events: Vec<MailboxEvent> = msg
            .get(ns::M, "Notifications")
            .map(|n| {
                n.elements()
                    .flat_map(|notification| notification.elements().filter(|e| e.local().ends_with("Event")))
                    .map(parse_mailbox_event)
                    .collect()
            })
            .unwrap_or_default();
        if !events.is_empty() {
            on_events(events);
        }
        closed |= msg.child_value(ns::M, "ConnectionStatus").as_deref() == Some("Closed");
    }
    Ok(closed)
}

impl EwsClient {
    /// Creates a streaming subscription to item and folder changes in every folder of the mailbox.
    pub async fn subscribe_to_streaming(&self) -> Result<String, EwsError> {
        // SubscribeToAllFolders takes no FolderIds; the subscription expires 30 minutes after its last connection.
        let request = m("Subscribe").child(
            m("StreamingSubscriptionRequest")
                .attr("SubscribeToAllFolders", "true")
                .child(t("EventTypes").children(STREAMING_EVENT_TYPES.into_iter().map(|e| t("EventType").text(e)))),
        );
        let response = self.execute(request, false).await?;
        single(&response)?.child_value(ns::M, "SubscriptionId").ok_or_else(|| EwsError::Malformed("SubscriptionId missing".into()))
    }

    /// Opens a streaming connection and reports each batch of events as it arrives. Returns when the server closes
    /// the connection after `connection_timeout_minutes` (1 to 30; the caller reconnects with the same subscription);
    /// fails when the subscription is gone or the server fails.
    pub async fn receive_streaming_events(
        &self,
        subscription_id: &str,
        connection_timeout_minutes: i32,
        mut on_events: impl FnMut(Vec<MailboxEvent>) + Send,
    ) -> Result<(), EwsError> {
        let operation = m("GetStreamingEvents")
            .child(m("SubscriptionIds").child(t("SubscriptionId").text(subscription_id)))
            .child(m("ConnectionTimeout").text(connection_timeout_minutes.clamp(1, 30).to_string()));
        self.check_password()?;
        let request = self.build_request(operation, false);
        let mut response = self.transport().post_streaming(request).await.map_err(transport_error)?;
        if response.status == 401 {
            return Err(self.refuse_password());
        }
        // The server keeps the response open and writes one complete SOAP envelope per batch (and per heartbeat).
        let mut buffer = Vec::new();
        while let Some(chunk) = response.chunks.recv().await {
            buffer.extend_from_slice(&chunk.map_err(transport_error)?);
            while let Some(envelope) = take_envelope(&mut buffer) {
                if handle_envelope(&envelope, &mut on_events)? {
                    return Ok(());
                }
            }
        }
        if !(200..300).contains(&response.status) {
            return Err(EwsError::Server { code: None, message: format!("HTTP {}", response.status) });
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::take_envelope;
    use crate::fake::{envelope, ok_body, FakeEwsServer, FakeReply};
    use crate::model::*;
    use crate::transport::TransportError;
    use crate::xml::ns;
    use crate::{EwsError, Unreachable};

    fn batch(notifications: &str, status: &str) -> String {
        ok_body(
            "GetStreamingEvents",
            &format!("<m:Notifications>{notifications}</m:Notifications><m:ConnectionStatus>{status}</m:ConnectionStatus>"),
        )
    }

    /// Each streamed envelope may carry its own XML declaration.
    fn stream(bodies: &[String]) -> Vec<u8> {
        bodies.iter().map(|b| format!("<?xml version=\"1.0\" encoding=\"utf-8\"?>\r\n{}", envelope(b))).collect::<String>().into_bytes()
    }

    #[tokio::test]
    async fn subscribes_to_all_folders() {
        let server = FakeEwsServer::new();
        server.on("Subscribe", &ok_body("Subscribe", "<m:SubscriptionId>SUB1</m:SubscriptionId><m:Watermark>W</m:Watermark>"));
        assert_eq!(server.client().subscribe_to_streaming().await.unwrap(), "SUB1");
        let req = server.request("Subscribe");
        let sub = req.get(ns::M, "StreamingSubscriptionRequest").unwrap();
        assert_eq!(sub.attr_value("SubscribeToAllFolders"), Some("true"));
        assert!(sub.get(ns::T, "FolderIds").is_none());
        let kinds: Vec<_> = sub.descendants().into_iter().filter(|e| e.is(ns::T, "EventType")).map(|e| e.value()).collect();
        assert!(kinds.contains(&"NewMailEvent".to_string()));
    }

    #[tokio::test]
    async fn streamed_envelopes_are_reported_until_the_server_closes() {
        let server = FakeEwsServer::new();
        let body = stream(&[
            batch(
                r#"<m:Notification><t:SubscriptionId>SUB1</t:SubscriptionId>
                  <t:NewMailEvent><t:TimeStamp>2026-10-20T09:00:00Z</t:TimeStamp><t:ItemId Id="N1" /><t:ParentFolderId Id="INBOX" /></t:NewMailEvent>
                </m:Notification>"#,
                "OK",
            ),
            batch("", "OK"), // heartbeat
            batch(
                r#"<m:Notification><t:SubscriptionId>SUB1</t:SubscriptionId>
                  <t:MovedEvent><t:TimeStamp>2026-10-20T09:01:00Z</t:TimeStamp><t:ItemId Id="N2" /><t:ParentFolderId Id="ARCHIVE" /><t:OldItemId Id="N1" /><t:OldParentFolderId Id="INBOX" /></t:MovedEvent>
                </m:Notification>"#,
                "Closed",
            ),
        ]);
        // Cut into pieces that do not follow the envelopes.
        let chunks: Vec<Vec<u8>> = body.chunks(97).map(<[u8]>::to_vec).collect();
        server.on_stream("GetStreamingEvents", 200, chunks);
        let mut batches: Vec<Vec<MailboxEvent>> = Vec::new();
        server.client().receive_streaming_events("SUB1", 10, |events| batches.push(events)).await.unwrap();
        let req = server.request("GetStreamingEvents");
        let ids: Vec<_> = req.descendants().into_iter().filter(|e| e.is(ns::T, "SubscriptionId")).map(|e| e.value()).collect();
        assert_eq!(ids, ["SUB1"]);
        assert_eq!(req.child_value(ns::M, "ConnectionTimeout").as_deref(), Some("10"));
        assert_eq!(batches.len(), 2);
        let event = |kind, parent: &str, old: Option<&str>| MailboxEvent {
            kind,
            folder_id: None,
            parent_folder_id: Some(parent.to_owned()),
            old_parent_folder_id: old.map(str::to_owned),
        };
        assert_eq!(batches[0], [event(MailboxEventKind::NewMail, "INBOX", None)]);
        assert_eq!(batches[1], [event(MailboxEventKind::Moved, "ARCHIVE", Some("INBOX"))]);
    }

    #[tokio::test]
    async fn the_connection_timeout_is_kept_between_1_and_30_minutes() {
        let server = FakeEwsServer::new();
        server.on_stream("GetStreamingEvents", 200, vec![stream(&[batch("", "Closed")])]);
        server.on_stream("GetStreamingEvents", 200, vec![stream(&[batch("", "Closed")])]);
        let client = server.client();
        client.receive_streaming_events("S", 0, |_| {}).await.unwrap();
        client.receive_streaming_events("S", 90, |_| {}).await.unwrap();
        let t: Vec<_> = server.requests().iter().map(|r| r.child_value(ns::M, "ConnectionTimeout").unwrap()).collect();
        assert_eq!(t, ["1", "30"]);
    }

    #[tokio::test]
    async fn a_lost_subscription_is_reported() {
        let server = FakeEwsServer::new();
        server.on_stream(
            "GetStreamingEvents",
            200,
            vec![stream(&[r#"<m:GetStreamingEventsResponse><m:ResponseMessages><m:GetStreamingEventsResponseMessage ResponseClass="Error"><m:MessageText>gone</m:MessageText><m:ResponseCode>ErrorSubscriptionNotFound</m:ResponseCode></m:GetStreamingEventsResponseMessage></m:ResponseMessages></m:GetStreamingEventsResponse>"#.to_owned()])],
        );
        let e = server.client().receive_streaming_events("SUB1", 10, |_| {}).await.unwrap_err();
        assert_eq!(e.response_code(), Some("ErrorSubscriptionNotFound"));
    }

    #[tokio::test]
    async fn a_dropped_connection_is_unreachable() {
        let server = FakeEwsServer::new();
        server.on_reply("GetStreamingEvents", FakeReply::Error(TransportError::Lost("reset".into())));
        let e = server.client().receive_streaming_events("SUB1", 10, |_| {}).await.unwrap_err();
        assert_eq!(e, EwsError::Unreachable(Unreachable::Lost("reset".into())));
    }

    #[tokio::test]
    async fn a_stream_that_ends_with_an_http_error_is_a_server_error() {
        let server = FakeEwsServer::new();
        server.on_stream("GetStreamingEvents", 500, vec![b"oops".to_vec()]);
        let e = server.client().receive_streaming_events("SUB1", 10, |_| {}).await.unwrap_err();
        assert!(matches!(e, EwsError::Server { code: None, ref message } if message.contains("500")), "{e:?}");
    }

    #[test]
    fn envelopes_are_taken_only_when_complete() {
        let mut buffer = b"<s:Envelope><s:Body>".to_vec();
        assert_eq!(take_envelope(&mut buffer), None);
        buffer.extend_from_slice(b"</s:Body></s:Envelope><s:Envelope>");
        assert_eq!(take_envelope(&mut buffer).as_deref(), Some(&b"<s:Envelope><s:Body></s:Body></s:Envelope>"[..]));
        assert_eq!(buffer, b"<s:Envelope>");
    }

    #[test]
    fn the_envelope_end_may_have_any_prefix_or_none_and_spaces() {
        let mut buffer = b"<Envelope></Envelope ><a:Envelope></a:Envelope\r\n>rest".to_vec();
        assert_eq!(take_envelope(&mut buffer).as_deref(), Some(&b"<Envelope></Envelope >"[..]));
        assert_eq!(take_envelope(&mut buffer).as_deref(), Some(&b"<a:Envelope></a:Envelope\r\n>"[..]));
        assert_eq!(buffer, b"rest");
        let mut not_yet = b"<s:Envelope></s:Envelope".to_vec();
        assert_eq!(take_envelope(&mut not_yet), None);
    }

    #[tokio::test]
    async fn envelope_split_inside_utf8_char() {
        let server = FakeEwsServer::new();
        let body = stream(&[batch(
            r#"<m:Notification><t:SubscriptionId>S</t:SubscriptionId><t:NewMailEvent><t:ItemId Id="N1" /><t:ParentFolderId Id="kutu-ş" /></t:NewMailEvent></m:Notification>"#,
            "Closed",
        )]);
        let at = body.windows(2).position(|w| w == "ş".as_bytes()).unwrap() + 1; // between the two bytes of "ş"
        server.on_stream("GetStreamingEvents", 200, vec![body[..at].to_vec(), body[at..].to_vec()]);
        let mut batches: Vec<Vec<MailboxEvent>> = Vec::new();
        server.client().receive_streaming_events("S", 10, |events| batches.push(events)).await.unwrap();
        assert_eq!(batches.len(), 1);
        assert_eq!(batches[0][0].parent_folder_id.as_deref(), Some("kutu-ş"));
    }

    #[tokio::test]
    async fn a_password_refused_on_the_streaming_connection_stops_the_other_requests_too() {
        let server = FakeEwsServer::new();
        server.on_reply("GetStreamingEvents", FakeReply::Status(401, String::new()));
        let client = server.client();
        assert_eq!(client.receive_streaming_events("S1", 1, |_| {}).await, Err(EwsError::PasswordRefused));
        assert_eq!(client.find_items("F1", 0, 50, None).await, Err(EwsError::PasswordRefused));
        assert_eq!(server.operations().len(), 1);
        // And the streaming connection is not opened again either.
        assert_eq!(client.receive_streaming_events("S1", 1, |_| {}).await, Err(EwsError::PasswordRefused));
        assert_eq!(server.operations().len(), 1);
    }
}
