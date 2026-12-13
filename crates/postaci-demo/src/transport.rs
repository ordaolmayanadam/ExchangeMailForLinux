//! The demo's EWS server, in memory (C# `DemoEwsHandler`, `DemoOutage`): reading, marking read, moving, deleting,
//! marking or emptying a whole folder change the mailbox; the streaming connection reports arriving mail.

use crate::mailbox::{DemoAttachment, DemoMailbox, DemoMessage, DemoPerson};
use postaci_core::message_html::encode;
use crate::photo::photo_for;
use async_trait::async_trait;
use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use bytes::Bytes;
use chrono::{DateTime, Local, TimeZone, Utc};
use postaci_ews::transport::{HttpRequest, HttpResponse, StreamingResponse, Transport, TransportError};
use postaci_ews::xml::{m, ns, parse, t, to_xml, El};
use postaci_ews::{ClientOptions, EwsClient};
use std::collections::VecDeque;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;
use tokio::sync::mpsc;
use tokio::task::JoinHandle;
use tokio::time::Instant;

/// A server address for the client; requests never leave the process.
pub const EWS_URL: &str = "https://mail.demo.example/EWS/Exchange.asmx";

/// How many of the arrived messages stay (`--demo-incoming`), so a run of hours keeps the mailbox the same size.
pub const KEEP_ARRIVALS: usize = 5;

/// `--demo-offline` and `--demo-incoming=seconds`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DemoOptions {
    /// The mailbox stops answering this long after the client was made, to show how a lost connection looks.
    pub offline_after: Option<Duration>,
    /// A new message arrives this often (the oldest of the arrived ones goes).
    pub incoming_every: Option<Duration>,
}

/// The demo mailbox behind EWS. Clones share the mailbox.
#[derive(Clone)]
pub struct DemoTransport {
    inner: Arc<Inner>,
}

struct Inner {
    mailbox: Mutex<DemoMailbox>,
    streams: Mutex<Vec<mpsc::Sender<Result<Bytes, TransportError>>>>,
    arrived: Mutex<(VecDeque<String>, usize)>,
}

impl DemoTransport {
    pub fn new(mailbox: DemoMailbox) -> DemoTransport {
        DemoTransport {
            inner: Arc::new(Inner { mailbox: Mutex::new(mailbox), streams: Mutex::default(), arrived: Mutex::default() }),
        }
    }

    pub fn mailbox(&self) -> MutexGuard<'_, DemoMailbox> {
        self.inner.mailbox.lock().unwrap()
    }

    /// A client of the demo mailbox.
    pub fn client(&self) -> EwsClient {
        self.client_with(&DemoOptions::default())
    }

    /// A client of the demo mailbox, cut off after `offline_after`.
    pub fn client_with(&self, options: &DemoOptions) -> EwsClient {
        EwsClient::new(EWS_URL.parse().unwrap(), self.transport(options), ClientOptions::default())
    }

    /// The transport as the client sees it, with `--demo-offline`'s outage.
    pub fn transport(&self, options: &DemoOptions) -> Arc<dyn Transport> {
        match options.offline_after {
            Some(after) => Arc::new(Outage { inner: self.clone(), down_from: Instant::now() + after }),
            None => Arc::new(self.clone()),
        }
    }

    /// Starts `--demo-incoming`'s arrivals; none without it. Aborting the task stops them.
    pub fn start(&self, options: &DemoOptions) -> Option<JoinHandle<()>> {
        let every = options.incoming_every.filter(|e| !e.is_zero())?;
        let me = self.clone();
        Some(tokio::spawn(async move {
            let mut ticks = tokio::time::interval_at(Instant::now() + every, every);
            loop {
                ticks.tick().await;
                me.arrive(KEEP_ARRIVALS);
            }
        }))
    }

    /// A new unread message reaches the inbox, and the open streaming connections report it as a server does. Only
    /// the last `keep` arrivals stay.
    pub fn arrive(&self, keep: usize) {
        let mut events = Vec::new();
        {
            let mut mailbox = self.mailbox();
            let mut arrived = self.inner.arrived.lock().unwrap();
            arrived.1 += 1;
            let message = mailbox.new_arrival(arrived.1);
            events.push(mail_event("NewMailEvent", &message.id, &message.folder_id));
            arrived.0.push_back(message.id.clone());
            mailbox.messages.push(message);
            while arrived.0.len() > keep {
                let old = arrived.0.pop_front().unwrap();
                // Gone already when the user deleted it for good; elsewhere (moved, deleted) it goes from there.
                if let Some(at) = mailbox.messages.iter().position(|m| m.id == old) {
                    let gone = mailbox.messages.remove(at);
                    events.push(mail_event("DeletedEvent", &gone.id, &gone.folder_id));
                }
            }
        }
        let body = response(
            "GetStreamingEvents",
            vec![success("GetStreamingEvents")
                .child(m("Notifications").child(m("Notification").child(t("SubscriptionId").text("demo-subscription")).children(events)))
                .child(m("ConnectionStatus").text("OK"))],
        );
        let data = Bytes::from(envelope(body));
        self.inner.streams.lock().unwrap().retain(|stream| !matches!(stream.try_send(Ok(data.clone())), Err(mpsc::error::TrySendError::Closed(_))));
    }

    fn answer(&self, request: &HttpRequest) -> Result<El, TransportError> {
        let envelope = parse(request.body.as_bytes()).map_err(|e| TransportError::Lost(e.0))?;
        let op = envelope.get(ns::SOAP, "Body").and_then(|b| b.elements().next()).ok_or_else(|| TransportError::Lost("no operation".into()))?;
        Ok(Server { mailbox: &mut self.mailbox() }.answer(op))
    }
}

fn mail_event(kind: &str, id: &str, folder_id: &str) -> El {
    t(kind).child(t("TimeStamp").text(utc(&Local::now()))).child(item_id(id)).child(t("ParentFolderId").attr("Id", folder_id))
}

#[async_trait]
impl Transport for DemoTransport {
    async fn post(&self, request: HttpRequest) -> Result<HttpResponse, TransportError> {
        let body = self.answer(&request)?;
        Ok(HttpResponse { status: 200, headers: vec![("Content-Type".into(), "text/xml; charset=utf-8".into())], body: envelope(body).into_bytes() })
    }

    async fn post_streaming(&self, request: HttpRequest) -> Result<StreamingResponse, TransportError> {
        let (tx, rx) = mpsc::channel(16);
        if request.body.contains("GetStreamingEvents") && request.body.contains(ns::M) {
            // The connection stays open and reports only mail that arrives (see `arrive`), like a quiet mailbox.
            self.inner.streams.lock().unwrap().push(tx);
        } else {
            let body = self.answer(&request)?;
            tx.try_send(Ok(Bytes::from(envelope(body)))).expect("room for one answer");
        }
        Ok(StreamingResponse { status: 200, chunks: rx })
    }
}

/// `--demo-offline`: the network in front of the mailbox goes down a while after start.
struct Outage {
    inner: DemoTransport,
    down_from: Instant,
}

impl Outage {
    fn check(&self) -> Result<(), TransportError> {
        if Instant::now() >= self.down_from { Err(TransportError::Lost("No such host is known. (mail.demo.example:443)".into())) } else { Ok(()) }
    }
}

#[async_trait]
impl Transport for Outage {
    async fn post(&self, request: HttpRequest) -> Result<HttpResponse, TransportError> {
        self.check()?;
        self.inner.post(request).await
    }

    async fn post_streaming(&self, request: HttpRequest) -> Result<StreamingResponse, TransportError> {
        self.check()?;
        self.inner.post_streaming(request).await
    }
}

/// Answers one operation from the mailbox.
struct Server<'a> {
    mailbox: &'a mut DemoMailbox,
}

impl Server<'_> {
    fn answer(&mut self, op: &El) -> El {
        let name = op.local().to_owned();
        let ids = |list: &str| -> Vec<String> { op.get(ns::M, list).map(|l| l.elements().map(id).collect()).unwrap_or_default() };
        match name.as_str() {
            "GetFolder" => response(&name, ids("FolderIds").iter().map(|f| self.get_folder(f)).collect()),
            "FindFolder" => {
                let folders = self.mailbox.folders.iter().filter(|f| f.parent_id.is_some()).map(|f| self.folder_element(&f.id)).collect::<Vec<_>>();
                response(&name, vec![success(&name).child(m("RootFolder").attr("IncludesLastItemInRange", "true").child(t("Folders").children(folders)))])
            }
            "FindItem" => response(&name, vec![self.find_item(op)]),
            "GetItem" => response(&name, ids("ItemIds").iter().map(|i| self.get_item(i)).collect()),
            "FindConversation" => self.find_conversation(op),
            "GetConversationItems" => {
                let conversations: Vec<String> = op
                    .get(ns::M, "Conversations")
                    .map(|c| c.elements().filter_map(|c| c.get(ns::T, "ConversationId").map(id)).collect())
                    .unwrap_or_default();
                response(&name, conversations.iter().map(|c| self.get_conversation(c)).collect())
            }
            "UpdateItem" => {
                let changes: Vec<El> = op.descendants().into_iter().filter(|e| e.is(ns::T, "ItemChange")).map(|c| self.update_item(c)).collect();
                response(&name, changes)
            }
            "DeleteItem" => {
                let hard = op.attr_value("DeleteType") == Some("HardDelete");
                response(&name, ids("ItemIds").iter().map(|i| self.delete_item(i, hard)).collect())
            }
            "MoveItem" => {
                let target = op.get(ns::M, "ToFolderId").and_then(|f| f.elements().next()).map(id).unwrap_or_default();
                response(&name, ids("ItemIds").iter().map(|i| self.move_item(i, &target)).collect())
            }
            "MarkAllItemsAsRead" => response(
                &name,
                ids("FolderIds")
                    .iter()
                    .map(|f| {
                        self.mailbox.messages.iter_mut().filter(|m| &m.folder_id == f).for_each(|m| m.is_read = true);
                        success(&name)
                    })
                    .collect(),
            ),
            "EmptyFolder" => response(
                &name,
                ids("FolderIds")
                    .iter()
                    .map(|f| {
                        self.mailbox.messages.retain(|m| &m.folder_id != f);
                        success(&name)
                    })
                    .collect(),
            ),
            "GetAttachment" => response(&name, ids("AttachmentIds").iter().map(|a| self.get_attachment(a)).collect()),
            "CreateItem" => {
                let answer = self.create_item(op);
                response(&name, vec![answer])
            }
            "SendItem" => response(&name, ids("ItemIds").iter().map(|i| self.send_draft(i)).collect()),
            "CreateAttachment" => {
                let answers = self.create_attachments(op);
                response(&name, answers)
            }
            "DeleteAttachment" => response(&name, ids("AttachmentIds").iter().map(|a| self.delete_attachment(a)).collect()),
            "GetMailTips" => self.mail_tips(op),
            "ResolveNames" => response(&name, vec![self.resolve_names(op)]),
            "GetUserOofSettingsRequest" => m("GetUserOofSettingsResponse").child(response_message("ResponseMessage")).child(
                t("OofSettings")
                    .child(t("OofState").text("Disabled"))
                    .child(t("ExternalAudience").text("Known"))
                    .child(
                        t("Duration")
                            .child(t("StartTime").text(utc(&self.mailbox.now)))
                            .child(t("EndTime").text(utc(&(self.mailbox.now + chrono::Duration::days(1))))),
                    )
                    .child(t("InternalReply").child(t("Message")))
                    .child(t("ExternalReply").child(t("Message"))),
            ),
            "SetUserOofSettingsRequest" => m("SetUserOofSettingsResponse").child(response_message("ResponseMessage")),
            "Subscribe" => response(&name, vec![success(&name).child(m("SubscriptionId").text("demo-subscription")).child(m("Watermark").text("demo"))]),
            // The calendar's reminders come with the calendar: none for now.
            "GetReminders" => m("GetRemindersResponse").attr("ResponseClass", "Success").child(m("ResponseCode").text("NoError")).child(m("Reminders")),
            _ => response(&name, vec![error(&name, "ErrorInvalidOperation", &format!("The demo mailbox does not support {name}."))]),
        }
    }

    fn get_folder(&self, folder_id: &str) -> El {
        let key = if folder_id == "msgfolderroot" { "root" } else { folder_id };
        match self.mailbox.folder(key) {
            Some(f) => success("GetFolder").child(m("Folders").child(self.folder_element(&f.id))),
            None => error("GetFolder", "ErrorFolderNotFound", "The folder does not exist."),
        }
    }

    fn folder_element(&self, folder_id: &str) -> El {
        let folder = self.mailbox.folder(folder_id).unwrap();
        let messages: Vec<&DemoMessage> = self.mailbox.messages.iter().filter(|m| m.folder_id == folder.id).collect();
        t("Folder")
            .child(t("FolderId").attr("Id", folder.id.clone()))
            .opt(folder.parent_id.as_ref().map(|p| t("ParentFolderId").attr("Id", p.clone())))
            .child(t("FolderClass").text("IPF.Note"))
            .child(t("DisplayName").text(folder.name.clone()))
            .child(t("TotalCount").text(messages.len().to_string()))
            .child(t("UnreadCount").text(messages.iter().filter(|m| !m.is_read).count().to_string()))
    }

    fn find_item(&self, op: &El) -> El {
        let parent = op.get(ns::M, "ParentFolderIds").and_then(|p| p.elements().next()).map(id).unwrap_or_default();
        // The calendar and the contacts come with their stages: empty for now.
        if op.get(ns::M, "CalendarView").is_some() || parent == "contacts" {
            return success("FindItem").child(
                m("RootFolder").attr("TotalItemsInView", "0").attr("IncludesLastItemInRange", "true").child(t("Items")),
            );
        }
        let query = op.child_value(ns::M, "QueryString").map(|q| q.trim().to_owned());
        let (offset, size) = paging(op);
        let mut messages: Vec<&DemoMessage> =
            self.mailbox.messages.iter().filter(|m| m.folder_id == parent && message_matches(query.as_deref(), m)).collect();
        messages.sort_by_key(|m| std::cmp::Reverse(m.received));
        let page: Vec<El> = messages.iter().skip(offset).take(size).map(|m| self.message_element(m, false)).collect();
        let shown = offset + page.len();
        success("FindItem").child(
            m("RootFolder")
                .attr("TotalItemsInView", messages.len().to_string())
                .attr("IndexedPagingOffset", shown.to_string())
                .attr("IncludesLastItemInRange", (shown >= messages.len()).to_string())
                .child(t("Items").children(page)),
        )
    }

    fn get_item(&self, item: &str) -> El {
        match self.mailbox.messages.iter().find(|m| m.id == item) {
            Some(message) => success("GetItem").child(m("Items").child(self.message_element(message, true))),
            None => error("GetItem", "ErrorItemNotFound", "The item does not exist."),
        }
    }

    fn update_item(&mut self, change: &El) -> El {
        let item = change.get(ns::T, "ItemId").map(id).unwrap_or_default();
        let read = change.descendants().into_iter().find(|e| e.is(ns::T, "IsRead")).map(|e| e.value() == "true");
        if let (Some(message), Some(read)) = (self.mailbox.messages.iter_mut().find(|m| m.id == item), read) {
            message.is_read = read;
        }
        self.update_draft(&item, change);
        success("UpdateItem").child(m("Items").child(t("Message").child(item_id(&item))))
    }

    fn delete_item(&mut self, item: &str, hard: bool) -> El {
        if let Some(at) = self.mailbox.messages.iter().position(|m| m.id == item) {
            if hard || self.mailbox.messages[at].folder_id == "deleteditems" {
                self.mailbox.messages.remove(at);
            } else {
                self.mailbox.messages[at].folder_id = "deleteditems".into();
            }
        }
        success("DeleteItem")
    }

    fn move_item(&mut self, item: &str, folder_id: &str) -> El {
        if let Some(message) = self.mailbox.messages.iter_mut().find(|m| m.id == item) {
            message.folder_id = folder_id.into();
        }
        success("MoveItem").child(m("Items").child(t("Message").child(item_id(item))))
    }

    fn get_attachment(&self, attachment: &str) -> El {
        match self.mailbox.messages.iter().flat_map(|m| &m.attachments).find(|a| a.id == attachment) {
            Some(a) => success("GetAttachment").child(
                m("Attachments").child(
                    t("FileAttachment")
                        .child(t("AttachmentId").attr("Id", a.id.clone()))
                        .child(t("Name").text(a.name.clone()))
                        .child(t("ContentType").text(a.content_type.clone()))
                        .child(t("Content").text(STANDARD.encode(a.content.as_deref().unwrap_or("Postacı demo attachment".as_bytes())))),
                ),
            ),
            None => error("GetAttachment", "ErrorAttachmentNotFound", "The attachment does not exist."),
        }
    }

    fn message_element(&self, msg: &DemoMessage, with_body: bool) -> El {
        let body = |name: &str| t(name).attr("BodyType", "HTML").text(msg.body_html.clone());
        let attachments = (with_body && !msg.attachments.is_empty()).then(|| {
            t("Attachments").children(msg.attachments.iter().map(|a| {
                t("FileAttachment")
                    .child(t("AttachmentId").attr("Id", a.id.clone()))
                    .child(t("Name").text(a.name.clone()))
                    .child(t("ContentType").text(a.content_type.clone()))
                    .child(t("Size").text(a.size.to_string()))
                    .opt(a.content_id.clone().map(|id| t("ContentId").text(id)))
                    .child(t("IsInline").text(a.content_id.is_some().to_string()))
            }))
        });
        t("Message")
            .child(item_id(&msg.id))
            .child(t("ParentFolderId").attr("Id", msg.folder_id.clone()))
            .child(t("ItemClass").text(msg.item_class.clone()))
            .child(t("Subject").text(msg.subject.clone()))
            .opt(with_body.then(|| body("Body")))
            .opt(with_body.then(|| body("UniqueBody")))
            .opt(attachments)
            .child(t("DateTimeReceived").text(utc(&msg.received)))
            .child(t("DateTimeSent").text(utc(&msg.received)))
            .child(t("HasAttachments").text(msg.has_files().to_string()))
            .child(t("Importance").text(msg.importance.clone()))
            .child(t("DisplayTo").text(msg.to.iter().map(|p| p.name.as_str()).collect::<Vec<_>>().join("; ")))
            .child(t("Preview").text(msg.preview()))
            .child(t("From").child(self.mailbox_element(&msg.from)))
            .child(t("ToRecipients").children(msg.to.iter().map(|p| self.mailbox_element(p))))
            .opt((!msg.cc.is_empty()).then(|| t("CcRecipients").children(msg.cc.iter().map(|p| self.mailbox_element(p)))))
            .child(t("IsRead").text(msg.is_read.to_string()))
    }

    fn find_conversation(&self, op: &El) -> El {
        let folder_id = op.get(ns::M, "ParentFolderId").and_then(|p| p.elements().next()).map(id).unwrap_or_default();
        let (offset, size) = paging(op);
        let mut ids: Vec<&str> = Vec::new();
        for m in self.mailbox.messages.iter().filter(|m| m.folder_id == folder_id) {
            if !ids.contains(&m.conversation_id.as_str()) {
                ids.push(&m.conversation_id);
            }
        }
        let mut conversations: Vec<(&str, Vec<&DemoMessage>, Vec<&DemoMessage>)> = ids
            .into_iter()
            .map(|c| {
                let mut in_folder: Vec<&DemoMessage> = self.mailbox.messages.iter().filter(|m| m.folder_id == folder_id && m.conversation_id == c).collect();
                in_folder.sort_by_key(|m| std::cmp::Reverse(m.received));
                (c, in_folder, self.thread(c))
            })
            .collect();
        conversations.sort_by(|a, b| b.2[0].received.cmp(&a.2[0].received));
        let names = |people: Vec<&DemoPerson>| {
            let mut unique: Vec<String> = Vec::new();
            for p in people {
                if !unique.contains(&p.name) {
                    unique.push(p.name.clone());
                }
            }
            unique.into_iter().map(|n| t("String").text(n))
        };
        let page = conversations.iter().skip(offset).take(size).map(|(c, in_folder, all)| {
            t("Conversation")
                .child(t("ConversationId").attr("Id", *c))
                .child(t("ConversationTopic").text(topic(&all[0].subject)))
                .child(t("UniqueSenders").children(names(all.iter().map(|m| &m.from).collect())))
                .child(t("UniqueRecipients").children(names(all.iter().flat_map(|m| &m.to).collect())))
                .child(t("LastDeliveryTime").text(utc(&all[0].received)))
                .child(t("MessageCount").text(in_folder.len().to_string()))
                .child(t("GlobalMessageCount").text(all.len().to_string()))
                .child(t("UnreadCount").text(in_folder.iter().filter(|m| !m.is_read).count().to_string()))
                .child(t("HasAttachments").text(all.iter().any(|m| m.has_files()).to_string()))
                .child(t("Importance").text(if in_folder.iter().any(|m| m.importance == "High") { "High" } else { "Normal" }))
                .child(t("ItemIds").children(in_folder.iter().map(|m| item_id(&m.id))))
        });
        m("FindConversationResponse")
            .attr("ResponseClass", "Success")
            .child(m("ResponseCode").text("NoError"))
            .child(m("Conversations").children(page))
            .child(m("TotalConversationsInView").text(conversations.len().to_string()))
            .child(m("IndexedOffset").text((offset + size).min(conversations.len()).to_string()))
    }

    fn get_conversation(&self, conversation_id: &str) -> El {
        success("GetConversationItems").child(
            m("Conversation").child(t("ConversationId").attr("Id", conversation_id)).child(
                t("ConversationNodes").children(
                    self.thread(conversation_id).into_iter().map(|m| t("ConversationNode").child(t("Items").child(self.message_element(m, true)))),
                ),
            ),
        )
    }

    /// The conversation's messages outside Deleted Items and Drafts, newest first.
    fn thread(&self, conversation_id: &str) -> Vec<&DemoMessage> {
        let mut thread: Vec<&DemoMessage> = self
            .mailbox
            .messages
            .iter()
            .filter(|m| m.conversation_id == conversation_id && m.folder_id != "deleteditems" && m.folder_id != "drafts")
            .collect();
        thread.sort_by_key(|m| std::cmp::Reverse(m.received));
        thread
    }

    fn resolve_names(&self, op: &El) -> El {
        let entry = op.child_value(ns::M, "UnresolvedEntry").unwrap_or_default();
        let entry = entry.trim();
        let entry = if entry.len() >= 5 && entry[..5].eq_ignore_ascii_case("smtp:") { &entry[5..] } else { entry };
        let exact = entry.contains('@');
        let candidates = self.mailbox.people.iter().chain(self.mailbox.groups.iter().map(|(g, _)| g));
        let matches: Vec<&DemoPerson> = candidates
            .filter(|p| if exact { p.address.eq_ignore_ascii_case(entry) } else { matches(Some(entry), &[&p.name, &p.address]) })
            .collect();
        if matches.is_empty() {
            return error("ResolveNames", "ErrorNameResolutionNoResults", "No results were found.");
        }
        let resolutions = matches.iter().map(|p| {
            let manager = self.mailbox.managers.iter().find(|(person, _)| person == *p).map(|(_, manager)| manager);
            let reports = self.mailbox.managers.iter().filter(|(_, manager)| manager == *p).map(|(person, _)| self.mailbox_element(person));
            t("Resolution").child(self.mailbox_element(p)).child(
                t("Contact")
                    .child(t("DisplayName").text(p.name.clone()))
                    .child(t("CompanyName").text(self.mailbox.company.clone()))
                    .child(
                        t("PhoneNumbers")
                            .child(t("Entry").attr("Key", "BusinessPhone").text(p.phone.clone()))
                            .child(t("Entry").attr("Key", "MobilePhone").text(p.mobile.clone())),
                    )
                    .child(t("Department").text(p.department.clone()))
                    .child(t("JobTitle").text(p.job_title.clone()))
                    .child(t("OfficeLocation").text(p.office.clone()))
                    .opt(manager.map(|manager| t("ManagerMailbox").child(self.mailbox_element(manager))))
                    .child(t("DirectReports").children(reports))
                    .opt(photo_for(&p.address).map(|photo| t("Photo").text(STANDARD.encode(photo)))),
            )
        });
        success("ResolveNames").child(
            m("ResolutionSet")
                .attr("TotalItemsInView", matches.len().to_string())
                .attr("IncludesLastItemInRange", "true")
                .children(resolutions),
        )
    }

/// A message in Drafts as written, or a reply or forward as Exchange makes it (default recipients, subject prefix,
    /// the original quoted under the new text; a forward keeps the files). A message sent at once goes to Sent Items.
    fn create_item(&mut self, op: &El) -> El {
        let Some(item) = op.get(ns::M, "Items").and_then(|i| i.elements().next()) else {
            return error("CreateItem", "ErrorInvalidRequest", "Nothing to create.");
        };
        let original = item.get(ns::T, "ReferenceItemId").map(id).and_then(|r| self.mailbox.messages.iter().find(|m| m.id == r).cloned());
        let text = |name: &str| item.get(ns::T, name).map(El::value).unwrap_or_default();
        let new_text = text("NewBodyContent");
        let me = self.mailbox.me.clone();
        let (subject, to, cc, body, files, importance) = match (item.local(), &original) {
            ("ReplyToItem", Some(o)) => (prefixed("RE: ", &o.subject), vec![o.from.clone()], Vec::new(), quoted(&new_text, o), Vec::new(), None),
            ("ReplyAllToItem", Some(o)) => {
                let to = std::iter::once(o.from.clone()).chain(o.to.iter().filter(|p| **p != me && **p != o.from).cloned()).collect();
                let cc = o.cc.iter().filter(|p| **p != me).cloned().collect();
                (prefixed("RE: ", &o.subject), to, cc, quoted(&new_text, o), Vec::new(), None)
            }
            ("ForwardItem", Some(o)) => {
                // The draft's own copies, so removing one leaves the original's.
                let files = o.attachments.iter().map(|a| DemoAttachment { id: self.mailbox.new_id("attachment"), ..a.clone() }).collect();
                (prefixed("FW: ", &o.subject), Vec::new(), Vec::new(), quoted(&new_text, o), files, None)
            }
            ("Message", _) => (
                text("Subject"),
                self.people(item.get(ns::T, "ToRecipients")),
                self.people(item.get(ns::T, "CcRecipients")),
                text("Body"),
                Vec::new(),
                item.get(ns::T, "Importance").map(El::value),
            ),
            _ => return error("CreateItem", "ErrorItemNotFound", "The item does not exist."),
        };
        let sent = op.attr_value("MessageDisposition") == Some("SendAndSaveCopy");
        let draft = DemoMessage {
            id: self.mailbox.new_id("draft"),
            folder_id: if sent { "sentitems" } else { "drafts" }.into(),
            // Replies and forwards stay in the original's conversation, as in Exchange.
            conversation_id: original.map_or_else(|| self.mailbox.new_id("conversation"), |o| o.conversation_id),
            subject,
            from: me,
            to,
            cc,
            received: Local::now().fixed_offset(),
            is_read: true,
            importance: importance.unwrap_or_else(|| "Normal".into()),
            item_class: "IPM.Note".into(),
            body_html: body,
            attachments: files,
        };
        let id = draft.id.clone();
        self.mailbox.messages.push(draft);
        success("CreateItem").child(m("Items").child(t("Message").child(item_id(&id))))
    }

    /// The people in a recipients element: known ones as themselves, others by their address.
    fn people(&self, recipients: Option<&El>) -> Vec<DemoPerson> {
        let Some(recipients) = recipients else { return Vec::new() };
        recipients
            .elements()
            .filter(|e| e.local() == "Mailbox")
            .map(|e| {
                let address = e.get(ns::T, "EmailAddress").map(El::value).unwrap_or_default();
                let known = self.mailbox.people.iter().chain(self.mailbox.groups.iter().map(|(g, _)| g));
                known.into_iter().find(|p| p.address.eq_ignore_ascii_case(&address)).cloned().unwrap_or_else(|| DemoPerson {
                    name: e.get(ns::T, "Name").map(El::value).filter(|n| !n.is_empty()).unwrap_or_else(|| address.clone()),
                    address,
                    job_title: String::new(),
                    department: String::new(),
                    phone: String::new(),
                    mobile: String::new(),
                    office: String::new(),
                })
            })
            .collect()
    }

    /// A draft's subject, importance, body and recipients from an UpdateItem change (set or deleted fields).
    fn update_draft(&mut self, item: &str, change: &El) {
        let mut subject = None;
        let mut importance = None;
        let mut body = None;
        let mut to = None;
        let mut cc = None;
        for set in change.descendants().into_iter().filter(|e| e.is(ns::T, "SetItemField")) {
            let Some(value) = set.get(ns::T, "Message").and_then(|m| m.elements().next()) else { continue };
            match value.local() {
                "Subject" => subject = Some(value.value()),
                "Importance" => importance = Some(value.value()),
                "Body" => body = Some(value.value()),
                "ToRecipients" => to = Some(self.people(Some(value))),
                "CcRecipients" => cc = Some(self.people(Some(value))),
                _ => {}
            }
        }
        for deleted in change.descendants().into_iter().filter(|e| e.is(ns::T, "DeleteItemField")) {
            match deleted.get(ns::T, "FieldURI").and_then(|f| f.attr_value("FieldURI")) {
                Some("message:ToRecipients") => to = Some(Vec::new()),
                Some("message:CcRecipients") => cc = Some(Vec::new()),
                _ => {}
            }
        }
        let Some(draft) = self.mailbox.messages.iter_mut().find(|m| m.id == item && m.folder_id == "drafts") else { return };
        draft.subject = subject.unwrap_or(std::mem::take(&mut draft.subject));
        draft.importance = importance.unwrap_or(std::mem::take(&mut draft.importance));
        draft.body_html = body.unwrap_or(std::mem::take(&mut draft.body_html));
        draft.to = to.unwrap_or(std::mem::take(&mut draft.to));
        draft.cc = cc.unwrap_or(std::mem::take(&mut draft.cc));
    }

    /// Files added to a draft; the answer carries the draft's new change key as Exchange's does.
    fn create_attachments(&mut self, op: &El) -> Vec<El> {
        let parent = op.get(ns::M, "ParentItemId").map(id).unwrap_or_default();
        let files: Vec<&El> = op.get(ns::M, "Attachments").map(|a| a.elements().filter(|f| f.local() == "FileAttachment").collect()).unwrap_or_default();
        let mut answers = Vec::new();
        for file in files {
            if !self.mailbox.messages.iter().any(|m| m.id == parent) {
                answers.push(error("CreateAttachment", "ErrorItemNotFound", "The item does not exist."));
                continue;
            }
            let text = |name: &str| file.get(ns::T, name).map(El::value);
            let content = STANDARD.decode(text("Content").unwrap_or_default().trim()).unwrap_or_default();
            let attachment = DemoAttachment {
                id: self.mailbox.new_id("attachment"),
                name: text("Name").unwrap_or_default(),
                content_type: text("ContentType").unwrap_or_else(|| "application/octet-stream".into()),
                size: content.len() as i64,
                content_id: text("ContentId").filter(|c| !c.is_empty()),
                content: Some(content),
            };
            let attachment_id = attachment.id.clone();
            if let Some(draft) = self.mailbox.messages.iter_mut().find(|m| m.id == parent) {
                draft.attachments.push(attachment);
            }
            answers.push(success("CreateAttachment").child(m("Attachments").child(t("FileAttachment").child(
                t("AttachmentId").attr("Id", attachment_id).attr("RootItemId", parent.clone()).attr("RootItemChangeKey", "demo"),
            ))));
        }
        answers
    }

    /// A sent draft goes to Sent Items, as Exchange's SendAndSaveCopy does.
    fn send_draft(&mut self, item: &str) -> El {
        if let Some(draft) = self.mailbox.messages.iter_mut().find(|m| m.id == item && m.folder_id == "drafts") {
            draft.folder_id = "sentitems".into();
            draft.received = Local::now().fixed_offset();
        }
        success("SendItem")
    }

    fn delete_attachment(&mut self, attachment: &str) -> El {
        self.mailbox.messages.iter_mut().for_each(|m| m.attachments.retain(|a| a.id != attachment));
        success("DeleteAttachment")
    }

    /// MailTips: each recipient's automatic reply (empty when none is on), the member counts of the demo's lists, and
    /// addresses outside the demo company as outside members.
    fn mail_tips(&self, op: &El) -> El {
        let me = &self.mailbox.me.address;
        let domain = format!("@{}", me[me.find('@').map_or(0, |i| i + 1)..].to_lowercase());
        let addresses: Vec<String> = op
            .get(ns::M, "Recipients")
            .map(|r| r.descendants().into_iter().filter(|e| e.local() == "EmailAddress").map(El::value).collect())
            .unwrap_or_default();
        let tips = addresses.into_iter().map(|address| {
            let group = self.mailbox.groups.iter().find(|(g, _)| g.address.eq_ignore_ascii_case(&address));
            let outside = !address.to_lowercase().ends_with(&domain);
            let reply = self.mailbox.auto_replies.iter().find(|(p, _, _)| p.address.eq_ignore_ascii_case(&address));
            let out_of_office = match reply {
                None => t("OutOfOffice").child(t("ReplyBody").child(t("Message"))),
                Some((_, html, end)) => t("OutOfOffice").child(t("ReplyBody").child(t("Message").text(html.clone()))).child(
                    t("Duration")
                        .child(t("StartTime").text(utc(&(self.mailbox.now - chrono::Duration::days(1)))))
                        .child(t("EndTime").text(utc(end))),
                ),
            };
            m("MailTipsResponseMessageType").attr("ResponseClass", "Success").child(m("ResponseCode").text("NoError")).child(
                m("MailTips")
                    .child(t("RecipientAddress").child(t("EmailAddress").text(address.clone())).child(t("RoutingType").text("SMTP")))
                    .child(out_of_office)
                    .child(t("TotalMemberCount").text(group.map_or(1, |(_, members)| members.len()).to_string()))
                    .child(t("ExternalMemberCount").text(if outside { "1" } else { "0" })),
            )
        });
        m("GetMailTipsResponse")
            .attr("ResponseClass", "Success")
            .child(m("ResponseCode").text("NoError"))
            .child(m("ResponseMessages").children(tips.collect::<Vec<_>>()))
    }

    fn mailbox_element(&self, p: &DemoPerson) -> El {
        let is_group = self.mailbox.groups.iter().any(|(g, _)| g == p);
        t("Mailbox")
            .child(t("Name").text(p.name.clone()))
            .child(t("EmailAddress").text(p.address.clone()))
            .child(t("RoutingType").text("SMTP"))
            .child(t("MailboxType").text(if is_group { "PublicDL" } else { "Mailbox" }))
    }
}

fn prefixed(prefix: &str, subject: &str) -> String {
    if subject.to_lowercase().starts_with(&prefix.to_lowercase()) { subject.to_owned() } else { format!("{prefix}{subject}") }
}

/// What is inside `<body>`, for HTML given as a whole document.
fn inner(html: &str) -> &str {
    let lower = html.to_ascii_lowercase();
    let Some(open) = lower.find("<body") else { return html };
    let Some(start) = lower[open..].find('>').map(|i| open + i + 1) else { return html };
    let end = lower.rfind("</body>").filter(|e| *e >= start).unwrap_or(html.len());
    &html[start..end]
}

/// A reply's or forward's body: the new text, then the original introduced as Outlook does, in one document.
fn quoted(new_text: &str, original: &DemoMessage) -> String {
    let to: Vec<&str> = original.to.iter().map(|p| p.name.as_str()).collect();
    format!(
        "<html><body>{}<hr><p><b>From:</b> {}<br><b>Sent:</b> {}<br><b>To:</b> {}<br><b>Subject:</b> {}</p>{}</body></html>",
        inner(new_text),
        encode(&original.from.name),
        encode(&original.received.format("%d.%m.%Y %H:%M").to_string()),
        encode(&to.join("; ")),
        encode(&original.subject),
        inner(&original.body_html)
    )
}

fn topic(subject: &str) -> String {
    for prefix in ["YNT: ", "RE: ", "İLT: ", "FW: "] {
        if subject.len() >= prefix.len() && subject.is_char_boundary(prefix.len()) && subject[..prefix.len()].to_lowercase() == prefix.to_lowercase() {
            return subject[prefix.len()..].to_owned();
        }
    }
    subject.to_owned()
}

fn matches(query: Option<&str>, fields: &[&str]) -> bool {
    match query.filter(|q| !q.is_empty()) {
        None => true,
        Some(q) => {
            let q = q.to_lowercase();
            fields.iter().any(|f| f.to_lowercase().contains(&q))
        }
    }
}

/// A small part of AQS, enough for the demo: every word must be in the subject, sender or text, and the property
/// terms the quick filters send (isread, hasattachment, importance) must hold.
fn message_matches(query: Option<&str>, msg: &DemoMessage) -> bool {
    let Some(query) = query.filter(|q| !q.trim().is_empty()) else { return true };
    let preview = msg.preview();
    query.split(' ').filter(|w| !w.is_empty()).all(|term| match term.to_lowercase().as_str() {
        "isread:false" => !msg.is_read,
        "isread:true" => msg.is_read,
        "hasattachment:true" | "hasattachment:yes" => msg.has_files(),
        "importance:high" => msg.importance == "High",
        _ => matches(Some(term.trim_matches('"')), &[&msg.subject, &msg.from.name, &preview]),
    })
}

fn id(e: &El) -> String {
    e.attr_value("Id").unwrap_or_default().to_owned()
}

fn item_id(id: &str) -> El {
    t("ItemId").attr("Id", id).attr("ChangeKey", "demo")
}

fn utc<Tz: TimeZone>(value: &DateTime<Tz>) -> String {
    value.with_timezone(&Utc).format("%Y-%m-%dT%H:%M:%SZ").to_string()
}

fn paging(op: &El) -> (usize, usize) {
    let view = op.get(ns::M, "IndexedPageItemView");
    let number = |key: &str, default: usize| view.and_then(|v| v.attr_value(key)).and_then(|v| v.parse().ok()).unwrap_or(default);
    (number("Offset", 0), number("MaxEntriesReturned", 100))
}

fn response(operation: &str, messages: Vec<El>) -> El {
    m(&format!("{operation}Response")).child(m("ResponseMessages").children(messages))
}

fn success(operation: &str) -> El {
    m(&format!("{operation}ResponseMessage")).attr("ResponseClass", "Success").child(m("ResponseCode").text("NoError"))
}

fn error(operation: &str, code: &str, text: &str) -> El {
    m(&format!("{operation}ResponseMessage"))
        .attr("ResponseClass", "Error")
        .child(m("MessageText").text(text))
        .child(m("ResponseCode").text(code))
}

fn response_message(name: &str) -> El {
    m(name).attr("ResponseClass", "Success").child(m("ResponseCode").text("NoError"))
}

fn envelope(body: El) -> String {
    format!("<?xml version=\"1.0\" encoding=\"utf-8\"?>{}", to_xml(&El::new(ns::SOAP, "Envelope").child(El::new(ns::SOAP, "Body").child(body))))
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;
    use postaci_core::strings::Lang;
    use postaci_ews::model::{MailboxEventKind, WellKnownFolder};
    use postaci_ews::EwsError;

    fn now() -> DateTime<Local> {
        Local.with_ymd_and_hms(2026, 10, 28, 10, 0, 0).unwrap()
    }

    fn demo(lang: Lang) -> DemoTransport {
        DemoTransport::new(DemoMailbox::new(lang, now()))
    }

    #[tokio::test]
    async fn folder_tree_has_the_well_known_folders_first() {
        let tree = demo(Lang::Tr).client().get_folder_tree().await.unwrap();
        assert_eq!(tree[0].well_known, WellKnownFolder::Inbox);
        assert_eq!(tree[0].display_name, "Gelen Kutusu");
        assert!(tree[0].unread_count > 0);
        assert!(tree.iter().any(|f| !f.children.is_empty()));
    }

    #[tokio::test]
    async fn conversations_bring_replies_from_other_folders() {
        let client = demo(Lang::En).client();
        let page = client.find_conversations("inbox", 0, 25).await.unwrap();
        let agenda = &page.items[0];
        assert_eq!(agenda.topic, "Weekly operations meeting agenda");
        assert_eq!(client.get_conversation_items(&agenda.conversation_id, Some("inbox"), true).await.unwrap().len(), 3);
        let id = agenda.conversation_id.clone();
        assert_eq!(client.get_conversations_messages(std::slice::from_ref(&id), Some("inbox")).await.unwrap()[&id].len(), 3);
        assert_eq!(client.count_conversation_messages(std::slice::from_ref(&id)).await.unwrap()[&id], 3);
    }

    #[tokio::test]
    async fn messages_can_be_read_and_marked() {
        let client = demo(Lang::Tr).client();
        let page = client.find_items("inbox", 0, 25, None).await.unwrap();
        let unread = page.items.iter().find(|m| !m.is_read).unwrap().clone();
        assert!(client.get_item(&unread.item_id).await.unwrap().body.contains("<p>"));
        client.set_read_state(std::slice::from_ref(&unread.item_id), true).await.unwrap();
        let after = client.find_items("inbox", 0, 25, None).await.unwrap();
        assert!(after.items.iter().find(|m| m.item_id.id == unread.item_id.id).unwrap().is_read);
    }

    #[tokio::test]
    async fn the_quick_filters_and_words_find_mail() {
        let client = demo(Lang::Tr).client();
        let unread = client.find_items("inbox", 0, 50, Some("isread:false")).await.unwrap();
        assert!(!unread.items.is_empty() && unread.items.iter().all(|m| !m.is_read));
        let files = client.find_items("inbox", 0, 50, Some("hasattachment:true")).await.unwrap();
        assert!(!files.items.is_empty() && files.items.iter().all(|m| m.has_attachments));
        let words = client.find_items("inbox", 0, 50, Some("masraf raporu")).await.unwrap();
        assert_eq!(words.items.len(), 1);
        let page = client.find_items("inbox", 0, 3, None).await.unwrap();
        assert_eq!(page.items.len(), 3);
        assert!(!page.is_last_page);
    }

    #[tokio::test]
    async fn moving_deleting_and_emptying_change_the_mailbox() {
        let transport = demo(Lang::Tr);
        let client = transport.client();
        let first = client.find_items("inbox", 0, 1, None).await.unwrap().items[0].item_id.clone();
        client.move_items(std::slice::from_ref(&first), "projects").await.unwrap();
        assert_eq!(client.find_items("projects", 0, 10, None).await.unwrap().items[0].item_id.id, first.id);
        client.delete_items(std::slice::from_ref(&first), postaci_ews::model::DeleteMode::MoveToDeletedItems).await.unwrap();
        assert!(client.find_items("deleteditems", 0, 50, None).await.unwrap().items.iter().any(|m| m.item_id.id == first.id));
        client.empty_folder("deleteditems").await.unwrap();
        assert!(client.find_items("deleteditems", 0, 50, None).await.unwrap().items.is_empty());
        client.mark_all_read("inbox").await.unwrap();
        assert!(client.find_items("inbox", 0, 50, None).await.unwrap().items.iter().all(|m| m.is_read));
    }

    #[tokio::test]
    async fn attachments_names_and_automatic_replies_answer() {
        let client = demo(Lang::Tr).client();
        let with_file = client.find_items("inbox", 0, 50, Some("hasattachment:true")).await.unwrap().items[0].item_id.clone();
        let detail = client.get_item(&with_file).await.unwrap();
        let content = client.get_attachment(&detail.attachments[0]).await.unwrap();
        assert_eq!(content.content, "Postacı demo attachment".as_bytes());
        assert!(!client.resolve_names("Elif").await.unwrap().is_empty());
        let reply = client.get_auto_reply("deniz.kaya@kuzeylojistik.example").await.unwrap();
        assert_eq!(reply.state, postaci_ews::model::AutoReplyState::Disabled);
        // The calendar and contacts come with their stages: empty for now.
        assert!(client.find_contacts(0, 50, None).await.unwrap().items.is_empty());
    }

    #[tokio::test]
    async fn arriving_mail_is_reported_on_the_streaming_connection() {
        let transport = demo(Lang::Tr);
        let client = transport.client();
        let subscription = client.subscribe_to_streaming().await.unwrap();
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let listening = tokio::spawn(async move { client.receive_streaming_events(&subscription, 30, move |events| drop(tx.send(events))).await });
        tokio::time::sleep(Duration::from_millis(50)).await; // the connection is open
        transport.arrive(5);
        let events = tokio::time::timeout(Duration::from_secs(10), rx.recv()).await.unwrap().unwrap();
        assert!(events.iter().any(|e| e.kind == MailboxEventKind::NewMail && e.parent_folder_id.as_deref() == Some("inbox")));
        listening.abort();
    }

    #[test]
    fn only_the_last_arrivals_stay() {
        let transport = demo(Lang::Tr);
        let before = transport.mailbox().messages.len();
        for _ in 0..12 {
            transport.arrive(5);
        }
        let mailbox = transport.mailbox();
        assert_eq!(mailbox.messages.len(), before + 5);
        let arrived: Vec<&str> = mailbox.messages[before..].iter().map(|m| m.subject.as_str()).collect();
        assert!(arrived.iter().any(|s| s.ends_with("(12)")));
        assert!(!arrived.iter().any(|s| s.ends_with("(7)")));
        assert!(mailbox.messages[before..].iter().all(|m| !m.is_read));
    }

    #[tokio::test(start_paused = true)]
    async fn the_outage_cuts_the_mailbox_off_after_a_while() {
        let transport = demo(Lang::Tr);
        let client = transport.client_with(&DemoOptions { offline_after: Some(Duration::from_secs(8)), incoming_every: None });
        assert!(client.find_items("inbox", 0, 5, None).await.is_ok());
        tokio::time::sleep(Duration::from_secs(9)).await;
        assert!(matches!(client.find_items("inbox", 0, 5, None).await, Err(EwsError::Unreachable(_))));
    }

    #[tokio::test(start_paused = true)]
    async fn mail_arrives_as_often_as_asked() {
        let transport = demo(Lang::Tr);
        let before = transport.mailbox().messages.len();
        let arrivals = transport.start(&DemoOptions { offline_after: None, incoming_every: Some(Duration::from_secs(30)) });
        tokio::time::sleep(Duration::from_secs(95)).await;
        assert_eq!(transport.mailbox().messages.len(), before + 3);
        drop(arrivals);
    }

    #[tokio::test]
    async fn a_message_carries_its_own_picture_and_one_from_the_web() {
        let client = demo(Lang::Tr).client();
        let items = client.find_items("inbox", 0, 50, None).await.unwrap().items;
        let mut found = None;
        for item in items {
            let detail = client.get_item(&item.item_id).await.unwrap();
            if detail.attachments.iter().any(|a| a.is_inline) {
                // Only a picture in the body: no paperclip in the list, as Exchange reports it.
                assert!(!item.has_attachments);
                found = Some(detail);
                break;
            }
        }
        let detail = found.expect("a message with a picture in its body");
        let picture = detail.attachments.iter().find(|a| a.is_inline).unwrap();
        let cid = picture.content_id.clone().unwrap();
        assert!(detail.body.contains(&format!("cid:{}", cid.trim_matches(['<', '>']))));
        // From a domain that never resolves: "Resimleri göster" in the demo reaches no one.
        assert!(detail.body.contains("https://images.demo.invalid/"));
        let content = client.get_attachment(picture).await.unwrap();
        assert!(content.content.starts_with(b"<svg"));
        assert_eq!(content.content_type.as_deref(), Some("image/svg+xml"));
    }

    #[tokio::test]
    async fn a_forward_draft_keeps_the_original_and_its_files() {
        use postaci_ews::model::{ComposeMode, ItemId, OutgoingAttachment, OutgoingMessage};
        let demo = demo(Lang::En);
        let client = demo.client();
        let (id, subject) = {
            let mailbox = demo.mailbox();
            let m = mailbox.messages.iter().find(|m| m.folder_id == "inbox" && m.has_files()).unwrap();
            (m.id.clone(), m.subject.clone())
        };

        let message = OutgoingMessage {
            mode: ComposeMode::Forward,
            reference_item_id: Some(ItemId::new(id, None)),
            subject: format!("FW: {subject}"),
            html_body: "<html><body><p>Can you check this?</p></body></html>".into(),
            ..OutgoingMessage::default()
        };
        let draft_id = client.save_draft(&message).await.unwrap();
        let draft = client.get_item(&draft_id).await.unwrap();

        assert!(draft.subject.starts_with("FW: "));
        assert!(draft.attachments.iter().any(|a| !a.is_inline));
        // One document: the new text, then the original under its header.
        let text = draft.body.find("Can you check this?").unwrap();
        assert!(text < draft.body.find("<b>From:</b>").unwrap());
        assert_eq!(draft.body.matches("<body").count(), 1);
        assert_eq!(demo.mailbox().messages.iter().find(|m| m.id == draft.item_id.id).unwrap().folder_id, "drafts");

        // A file added later is kept, and the recipients changed.
        let again = OutgoingMessage {
            existing_draft_id: Some(draft.item_id.clone()),
            mode: ComposeMode::Forward,
            to: vec!["emma.clarke@harbor.example".into()],
            subject: draft.subject.clone(),
            attachments: vec![OutgoingAttachment { name: "Plan.pdf".into(), content_type: "application/pdf".into(), content: vec![1, 2, 3], content_id: None }],
            ..OutgoingMessage::default()
        };
        client.save_draft(&again).await.unwrap();
        let saved = client.get_item(&draft.item_id).await.unwrap();
        assert!(saved.attachments.iter().any(|a| a.name == "Plan.pdf"));
        assert_eq!(saved.to.iter().map(|t| t.address.as_str()).collect::<Vec<_>>(), ["emma.clarke@harbor.example"]);
    }

    #[tokio::test]
    async fn a_sent_draft_moves_to_sent_items_and_a_removed_file_goes() {
        use postaci_ews::model::{ComposeMode, OutgoingAttachment, OutgoingMessage};
        let demo = demo(Lang::Tr);
        let client = demo.client();
        let to = demo.mailbox().people[1].address.clone();
        let file = OutgoingAttachment { name: "a.txt".into(), content_type: "text/plain".into(), content: vec![1], content_id: None };
        let message = OutgoingMessage { mode: ComposeMode::New, to: vec![to], subject: "Ekli".into(), attachments: vec![file], ..OutgoingMessage::default() };
        let id = client.save_draft(&message).await.unwrap();
        let draft = client.get_item(&id).await.unwrap();
        assert_eq!(draft.attachments.len(), 1);

        let removed = OutgoingMessage {
            existing_draft_id: Some(draft.item_id.clone()),
            removed_attachment_ids: vec![draft.attachments[0].id.clone()],
            attachments: Vec::new(),
            ..message
        };
        client.send(&removed).await.unwrap();
        let mailbox = demo.mailbox();
        let sent = mailbox.messages.iter().find(|m| m.id == draft.item_id.id).unwrap();
        assert_eq!(sent.folder_id, "sentitems");
        assert!(sent.attachments.is_empty());
    }
}
