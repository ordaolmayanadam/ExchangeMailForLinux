//! The rows of the message list and the message in the reading pane (C# `MessageItemViewModel`,
//! `AttachmentViewModel`, `MessageDetailViewModel`).

use crate::format::file_kind::{kind_of, FileKind};
use crate::format::groups::{group_key, GroupKey};
use crate::format::mail_format::{conversation_topic, file_size, header_date, list_date, long_date};
use crate::format::accessible_join;
use crate::message_html::{add_print_header, has_remote_content, is_open_in_thread, print_header, references_content_id, text_body, thread_html};
use crate::strings::{count, fmt, text, S};
use chrono::{DateTime, TimeZone};
use postaci_ews::model::{
    AttachmentInfo, ConversationSummary, Importance, ItemId, MailDetail, MailSummary, MailboxAddress, ThreadMessage, Time,
};

/// The folder a result of a search in all folders is in, shown on its row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResultFolder {
    pub id: String,
    pub display_name: String,
}

/// A row of the message list: a single message, or a conversation when `conversation` is set.
#[derive(Debug, Clone, PartialEq)]
pub struct MessageItemViewModel {
    pub summary: MailSummary,
    /// Current id; the change key is refreshed after updates. For a conversation, its newest item here.
    pub id: ItemId,
    /// The conversation this row stands for; none for a plain message.
    pub conversation: Option<ConversationSummary>,
    /// A conversation's newest message's sender in this folder, when known: whose initials its row shows.
    pub latest_sender: Option<MailboxAddress>,
    pub result_folder: Option<ResultFolder>,
    pub is_read: bool,
    conversation_unread: i32,
    /// Messages in the whole conversation (each once however many folders hold a copy); 1 for a plain message.
    pub message_count: i32,
    /// The conversation is open in the list (its messages under it).
    pub is_expanded: bool,
    /// For a message shown under its conversation: that conversation's id and date.
    parent: Option<(String, Time)>,
    pub is_placeholder: bool,
    show_recipients: bool,
}

fn starts_with_ignore_case(s: &str, prefix: &str) -> bool {
    s.get(..prefix.len()).is_some_and(|p| p.eq_ignore_ascii_case(prefix))
}

impl MessageItemViewModel {
    /// A plain message; `show_recipients` in folders that list recipients (Sent Items, Drafts, the Outbox).
    pub fn for_message(summary: MailSummary, show_recipients: bool) -> MessageItemViewModel {
        MessageItemViewModel {
            id: summary.item_id.clone(),
            is_read: summary.is_read,
            summary,
            conversation: None,
            latest_sender: None,
            result_folder: None,
            conversation_unread: 0,
            message_count: 1,
            is_expanded: false,
            parent: None,
            is_placeholder: false,
            show_recipients,
        }
    }

    /// A conversation row. `newest` (its newest message in this folder, when known) supplies the preview, the id
    /// replies and actions start from, and the sender of a one-person conversation. `message_count` is the
    /// deduplicated count; without it the server's (which counts each copy) is used.
    pub fn for_conversation(
        c: ConversationSummary,
        show_recipients: bool,
        newest: Option<&MailSummary>,
        message_count: Option<i32>,
    ) -> MessageItemViewModel {
        let people = if show_recipients { &c.recipients } else { &c.senders };
        let newest_from = newest.and_then(|n| n.from.clone());
        let from = if people.len() > 1 || newest_from.is_none() {
            if people.is_empty() {
                newest_from.clone()
            } else {
                Some(MailboxAddress { name: Some(people.join(", ")), address: String::new() })
            }
        } else {
            newest_from.clone()
        };
        let summary = MailSummary {
            item_id: newest.map(|n| n.item_id.clone()).or_else(|| c.item_ids.first().cloned()).unwrap_or_else(|| ItemId::new("", None)),
            subject: c.topic.clone(),
            from,
            display_to: if show_recipients { people.join(", ") } else { String::new() },
            received: c.last_delivery,
            is_read: c.unread_count == 0,
            has_attachments: c.has_attachments,
            importance: c.importance,
            preview: newest.map(|n| n.preview.clone()).unwrap_or_default(),
            item_class: newest.map_or_else(|| "IPM.Conversation".to_owned(), |n| n.item_class.clone()),
        };
        let mut row = MessageItemViewModel::for_message(summary, show_recipients);
        row.latest_sender = newest_from;
        row.message_count = message_count.unwrap_or(c.global_message_count);
        row.conversation_unread = c.unread_count;
        row.conversation = Some(c);
        row
    }

    /// Brings a conversation row up to date with `fresh` (the same conversation as listed now), keeping it open.
    pub fn update_conversation(&mut self, fresh: &MessageItemViewModel) {
        self.summary = fresh.summary.clone();
        self.id = fresh.id.clone();
        self.conversation = fresh.conversation.clone();
        self.latest_sender = fresh.latest_sender.clone();
        self.message_count = fresh.message_count;
        self.conversation_unread = fresh.conversation_unread;
        self.is_read = fresh.is_read;
    }

    fn parent_of(parent: &MessageItemViewModel) -> Option<(String, Time)> {
        let id = parent.conversation.as_ref().map_or_else(|| parent.id.id.clone(), |c| c.conversation_id.clone());
        Some((id, parent.summary.received))
    }

    /// One message of an opened conversation, shown under `parent`.
    pub fn for_thread_message(m: &ThreadMessage, parent: &MessageItemViewModel) -> MessageItemViewModel {
        let summary = MailSummary {
            item_id: m.item_id.clone(),
            subject: m.subject.clone(),
            from: m.from.clone(),
            display_to: m.to.iter().map(MailboxAddress::display).collect::<Vec<_>>().join("; "),
            received: m.received.unwrap_or(DateTime::UNIX_EPOCH.fixed_offset()),
            is_read: m.is_read,
            has_attachments: false,
            importance: Importance::Normal,
            preview: m.preview.clone(),
            item_class: m.item_class.clone(),
        };
        let mut row = MessageItemViewModel::for_message(summary, false);
        row.parent = Self::parent_of(parent);
        row
    }

    /// A faint stand-in row under a conversation opened while its messages are on their way; it can't be selected.
    /// `index` tells the stand-ins of one conversation apart.
    pub fn for_placeholder(parent: &MessageItemViewModel, index: usize) -> MessageItemViewModel {
        let summary = MailSummary {
            item_id: ItemId::new(index.to_string(), None),
            subject: String::new(),
            from: None,
            display_to: String::new(),
            received: DateTime::UNIX_EPOCH.fixed_offset(),
            is_read: true,
            has_attachments: false,
            importance: Importance::Normal,
            preview: String::new(),
            item_class: "IPM.Note".to_owned(),
        };
        let mut row = MessageItemViewModel::for_message(summary, false);
        row.parent = Self::parent_of(parent);
        row.is_placeholder = true;
        row
    }

    /// What tells the row apart in the list (and keeps it selected across changes).
    pub fn key(&self) -> String {
        match (&self.conversation, &self.parent, self.is_placeholder) {
            (_, Some((p, _)), true) => format!("placeholder:{p}:{}", self.id.id),
            (Some(c), _, _) => format!("conversation:{}", c.conversation_id),
            (None, Some((p, _)), false) => format!("{p}/{}", self.id.id),
            (None, None, _) => self.id.id.clone(),
        }
    }

    /// The conversation the row is opened under, by id.
    pub fn parent_id(&self) -> Option<&str> {
        self.parent.as_ref().map(|(p, _)| p.as_str())
    }

    /// Every item the row covers in the current folder; actions (delete, move, read) apply to all of them.
    pub fn item_ids(&self) -> Vec<ItemId> {
        self.conversation.as_ref().map_or_else(|| vec![self.id.clone()], |c| c.item_ids.clone())
    }

    pub fn is_unread(&self) -> bool {
        !self.is_read
    }

    /// Unread items behind the row (0 or 1 for a message).
    pub fn unread_items(&self) -> i32 {
        match (self.is_read, &self.conversation) {
            (true, _) => 0,
            (false, None) => 1,
            (false, Some(_)) => self.conversation_unread.max(1),
        }
    }

    /// Marks the row read or unread; a conversation marked unread counts all of its items as unread.
    pub fn set_read(&mut self, is_read: bool) {
        if !is_read && self.conversation.is_some() {
            self.conversation_unread = self.item_ids().len() as i32;
        }
        self.is_read = is_read;
    }

    /// The conversation's message count, shown when more than one.
    pub fn count_text(&self) -> String {
        if self.message_count > 1 { self.message_count.to_string() } else { String::new() }
    }

    pub fn has_count(&self) -> bool {
        self.message_count > 1
    }

    /// Conversation rows keep a column for the chevron so their text lines up, opened or not.
    pub fn has_expander_column(&self) -> bool {
        self.conversation.is_some()
    }

    pub fn can_expand(&self) -> bool {
        self.conversation.is_some() && self.message_count > 1
    }

    /// A result of a search in all folders: the row says which folder it is in.
    pub fn has_result_folder(&self) -> bool {
        self.result_folder.is_some()
    }

    pub fn is_child(&self) -> bool {
        self.parent.is_some()
    }

    /// Messages under a conversation are indented by the chevron's width and as much again.
    pub fn indent_width(&self) -> f64 {
        if self.is_child() { 48.0 } else { 0.0 }
    }

    pub fn show_subject(&self) -> bool {
        !self.is_child()
    }

    pub fn has_preview(&self) -> bool {
        !self.preview().is_empty()
    }

    pub fn sender(&self) -> String {
        if self.show_recipients {
            if self.summary.display_to.is_empty() { text(S::Mail_NoRecipient).to_owned() } else { self.summary.display_to.clone() }
        } else {
            self.summary.from.as_ref().map_or_else(|| text(S::Mail_NoSender).to_owned(), |f| f.display().to_owned())
        }
    }

    /// The address whose photo the row shows: the sender's, or a conversation's newest sender's. None in folders that
    /// list recipients.
    pub fn photo_address(&self) -> Option<&str> {
        if self.show_recipients {
            return None;
        }
        let from = self.summary.from.as_ref().map(|f| f.address.as_str()).filter(|a| !a.is_empty());
        from.or_else(|| self.latest_sender.as_ref().map(|s| s.address.as_str()).filter(|a| !a.is_empty()))
    }

    /// The name the row's initials come from: the sender, or a conversation's newest sender; not the joined names.
    pub fn avatar_name(&self) -> String {
        match &self.latest_sender {
            Some(s) if !self.show_recipients && !s.display().trim().is_empty() => s.display().to_owned(),
            _ => self.sender(),
        }
    }

    /// What picks the initials color: the sender's address, else the name the initials come from.
    pub fn avatar_key(&self) -> String {
        self.photo_address().map_or_else(|| self.avatar_name(), str::to_owned)
    }

    pub fn subject(&self) -> String {
        if self.summary.subject.trim().is_empty() { text(S::Common_NoSubject).to_owned() } else { self.summary.subject.clone() }
    }

    pub fn preview(&self) -> String {
        self.summary.preview.replace("\r\n", " ").replace(['\r', '\n'], " ")
    }

    pub fn date_text<Tz: TimeZone>(&self, now: &DateTime<Tz>) -> String {
        list_date(&self.summary.received, now, !self.is_child())
    }

    /// The heading the row goes under: its conversation's when opened under one.
    pub fn group_key<Tz: TimeZone>(&self, now: &DateTime<Tz>) -> GroupKey {
        group_key(self.parent.as_ref().map_or(&self.summary.received, |(_, t)| t), now)
    }

    pub fn has_attachments(&self) -> bool {
        self.summary.has_attachments
    }

    pub fn is_high_importance(&self) -> bool {
        self.summary.importance == Importance::High
    }

    pub fn is_meeting(&self) -> bool {
        starts_with_ignore_case(&self.summary.item_class, "IPM.Schedule.Meeting")
    }

    pub fn is_meeting_cancellation(&self) -> bool {
        starts_with_ignore_case(&self.summary.item_class, "IPM.Schedule.Meeting.Canceled")
    }

    /// An accept, tentative or decline answer to an invitation.
    pub fn is_meeting_response(&self) -> bool {
        let prefix = "IPM.Schedule.Meeting.Resp.";
        starts_with_ignore_case(&self.summary.item_class, prefix)
            && ["Pos", "Tent", "Neg"].iter().any(|k| starts_with_ignore_case(&self.summary.item_class[prefix.len()..], k))
    }

    /// What the row shows, in reading order, with the state its icons and accent bar carry.
    pub fn accessible_name<Tz: TimeZone>(&self, now: &DateTime<Tz>) -> String {
        if self.is_placeholder {
            return text(S::Mail_LoadingMessage).to_owned();
        }
        let messages = if self.has_count() {
            count(i64::from(self.message_count), S::A11y_MessageCount_One, S::A11y_MessageCount)
        } else {
            String::new()
        };
        let meeting = if self.is_meeting_cancellation() {
            text(S::A11y_MeetingCancellation)
        } else if self.is_meeting_response() {
            text(S::A11y_MeetingResponse)
        } else if self.is_meeting() {
            text(S::A11y_MeetingInvitation)
        } else {
            ""
        };
        let folder = self.result_folder.as_ref().map_or_else(String::new, |f| fmt(S::A11y_InFolder, &[&f.display_name]));
        accessible_join(&[
            if self.is_unread() { text(S::A11y_Unread) } else { "" },
            &self.sender(),
            &if self.show_subject() { self.subject() } else { String::new() },
            &self.date_text(now),
            &messages,
            meeting,
            if self.has_attachments() { text(S::A11y_HasAttachments) } else { "" },
            if self.is_high_importance() { text(S::A11y_HighImportance) } else { "" },
            &folder,
        ])
    }
}

/// An attachment card in the reading pane.
#[derive(Debug, Clone, PartialEq)]
pub struct AttachmentViewModel {
    pub info: AttachmentInfo,
}

impl AttachmentViewModel {
    pub fn name(&self) -> &str {
        &self.info.name
    }

    pub fn size_text(&self) -> String {
        if self.info.size > 0 { file_size(self.info.size as u64) } else { String::new() }
    }

    pub fn kind(&self) -> FileKind {
        kind_of(&self.info.name, self.info.is_item_attachment)
    }

    pub fn accessible_name(&self) -> String {
        accessible_join(&[&self.info.name, &self.size_text()])
    }
}

/// The message shown in the reading pane: its header and attachments. The body is prepared by
/// [`message_html`](crate::message_html).
#[derive(Debug, Clone, PartialEq)]
pub struct MessageDetailViewModel {
    pub detail: MailDetail,
    /// The conversation's messages (newest first), or none for a single message.
    pub thread: Option<Vec<ThreadMessage>>,
    /// The attachments, without the pictures the body shows.
    pub attachments: Vec<AttachmentViewModel>,
    /// Remote pictures load ("Resimleri göster", or always in Settings).
    pub allow_remote_content: bool,
    thread_expanded: bool,
}

impl MessageDetailViewModel {
    /// `thread`, with more than one message, is shown instead of `detail`'s body; `detail` stays the message that
    /// replies and attachments use.
    pub fn new(detail: MailDetail, thread: Option<Vec<ThreadMessage>>) -> MessageDetailViewModel {
        let attachments = detail
            .attachments
            .iter()
            .filter(|a| !(a.is_inline && references_content_id(&detail.body, a.content_id.as_deref())))
            .map(|a| AttachmentViewModel { info: a.clone() })
            .collect();
        MessageDetailViewModel { thread: thread.filter(|t| t.len() > 1), detail, attachments, allow_remote_content: false, thread_expanded: false }
    }

    pub fn thread_count(&self) -> usize {
        self.thread.as_ref().map_or(1, Vec::len)
    }

    pub fn is_thread(&self) -> bool {
        self.thread_count() > 1
    }

    pub fn thread_text(&self) -> String {
        if self.is_thread() {
            count(self.thread_count() as i64, S::Mail_ThreadCount_One, S::Mail_ThreadCount)
        } else {
            String::new()
        }
    }

    /// The attachments' number and total size: "2 ek · 353,3 KB".
    pub fn attachment_summary(&self) -> String {
        let n = count(self.attachments.len() as i64, S::Mail_AttachmentCount_One, S::Mail_AttachmentCount);
        let size = self.attachments_size();
        if size.is_empty() { n } else { format!("{n} · {size}") }
    }

    /// The attachments' total size: "353,3 KB"; empty when the server gave none.
    pub fn attachments_size(&self) -> String {
        let size: i64 = self.attachments.iter().map(|a| a.info.size.max(0)).sum();
        if size > 0 { file_size(size as u64) } else { String::new() }
    }

    pub fn has_several_attachments(&self) -> bool {
        self.attachments.len() > 1
    }

    pub fn has_attachments(&self) -> bool {
        !self.attachments.is_empty()
    }

    pub fn subject(&self) -> String {
        if self.detail.subject.trim().is_empty() { text(S::Common_NoSubject).to_owned() } else { self.detail.subject.clone() }
    }

    /// The title over the reading pane: a conversation's topic as the list shows it (no "RE:" or "FW:").
    pub fn header_subject(&self) -> String {
        if self.is_thread() { conversation_topic(&self.subject()) } else { self.subject() }
    }

    pub fn from_name(&self) -> &str {
        self.detail.from.as_ref().map_or("", |f| f.display())
    }

    pub fn from_address(&self) -> &str {
        self.detail.from.as_ref().map_or("", |f| f.address.as_str())
    }

    pub fn avatar_key(&self) -> &str {
        if self.from_address().is_empty() { self.from_name() } else { self.from_address() }
    }

    pub fn to_text(&self) -> String {
        self.detail.to.iter().map(MailboxAddress::display).collect::<Vec<_>>().join("; ")
    }

    pub fn cc_text(&self) -> String {
        self.detail.cc.iter().map(MailboxAddress::display).collect::<Vec<_>>().join("; ")
    }

    pub fn has_cc(&self) -> bool {
        !self.detail.cc.is_empty()
    }

    fn date(&self) -> Option<&Time> {
        self.detail.received.as_ref().or(self.detail.sent.as_ref())
    }

    /// The full date, as a tooltip.
    pub fn date_text<Tz: TimeZone>(&self, zone: &Tz) -> String {
        long_date(self.date(), zone)
    }

    /// The short date beside the sender.
    pub fn header_date_text<Tz: TimeZone>(&self, now: &DateTime<Tz>) -> String {
        header_date(self.date(), now)
    }

    pub fn is_high_importance(&self) -> bool {
        self.detail.importance == Importance::High
    }

    /// The conversation's older read messages are shown folded.
    pub fn can_expand_thread(&self) -> bool {
        !self.thread_expanded && self.thread.as_ref().is_some_and(|t| t.iter().enumerate().any(|(i, m)| !is_open_in_thread(m, i, false)))
    }

    /// "Tümünü aç": every message of the conversation open.
    pub fn expand_thread(&mut self) {
        if self.thread.is_some() {
            self.thread_expanded = true;
        }
    }

    /// The body has remote pictures (the strip offers to show them).
    pub fn has_blocked_content(&self) -> bool {
        match &self.thread {
            Some(thread) => thread.iter().any(|m| m.is_html && has_remote_content(&m.body)),
            None => self.detail.is_html && has_remote_content(&self.detail.body),
        }
    }

    pub fn show_remote_content_banner(&self) -> bool {
        self.has_blocked_content() && !self.allow_remote_content
    }

    /// The body for the reading pane (to go through [`prepare`](crate::message_html::prepare)), with a header that
    /// only printing shows: the subject; for a single message also who sent it, to whom and when (a conversation's
    /// messages each print their own).
    pub fn body_html<Tz: TimeZone>(&self, now: &DateTime<Tz>) -> String {
        let html = match &self.thread {
            Some(thread) => thread_html(thread, self.thread_expanded, now),
            None if self.detail.is_html => self.detail.body.clone(),
            None => text_body(&self.detail.body),
        };
        let rows = if self.is_thread() {
            Vec::new()
        } else {
            let (name, address) = (self.from_name(), self.from_address());
            let from = if address.is_empty() || address == name { name.to_owned() } else { format!("{name} <{address}>") };
            vec![
                (text(S::Mail_FromLabel), from),
                (text(S::Mail_ToLabel), self.to_text()),
                (text(S::Mail_CcLabel), self.cc_text()),
                (text(S::Mail_DateLabel), self.date_text(&now.timezone())),
            ]
        };
        add_print_header(&html, &print_header(&self.header_subject(), &rows))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::format::mail_format::list_date;
    use crate::strings::{text, S};
    use chrono::{DateTime, Duration, FixedOffset, TimeZone};
    use postaci_ews::model::{AttachmentInfo, ConversationSummary, Importance, ItemId, MailDetail, MailSummary, MailboxAddress, ThreadMessage};

    fn now() -> DateTime<FixedOffset> {
        FixedOffset::east_opt(3 * 3600).unwrap().with_ymd_and_hms(2026, 12, 3, 14, 0, 0).unwrap()
    }

    fn person(name: &str, address: &str) -> MailboxAddress {
        MailboxAddress { name: Some(name.into()), address: address.into() }
    }

    fn summary(from: Option<MailboxAddress>) -> MailSummary {
        MailSummary {
            item_id: ItemId::new("1", None),
            subject: "Ekim raporu".into(),
            from,
            display_to: "Mert Kaya".into(),
            received: now() - Duration::minutes(5),
            is_read: true,
            has_attachments: false,
            importance: Importance::Normal,
            preview: "Ekte\r\nrapor".into(),
            item_class: "IPM.Note".into(),
        }
    }

    fn conversation(senders: &[&str], unread: i32, count: i32, ids: &[&str]) -> ConversationSummary {
        ConversationSummary {
            conversation_id: "c1".into(),
            topic: "Weekly agenda".into(),
            senders: senders.iter().map(|s| s.to_string()).collect(),
            recipients: vec!["Deniz".into()],
            last_delivery: now() - Duration::hours(1),
            message_count: count,
            global_message_count: count,
            unread_count: unread,
            has_attachments: false,
            importance: Importance::Normal,
            item_ids: ids.iter().map(|i| ItemId::new(*i, None)).collect(),
        }
    }

    #[test]
    fn a_row_shows_the_senders_photo_but_not_in_folders_that_list_recipients() {
        let from = person("Ayşe Demir", "ayse@example.com");
        assert_eq!(MessageItemViewModel::for_message(summary(Some(from.clone())), false).photo_address(), Some("ayse@example.com"));
        assert_eq!(MessageItemViewModel::for_message(summary(Some(from)), true).photo_address(), None);
        // A conversation of several people has their names joined and no address.
        let joined = MailboxAddress { name: Some("Ayşe, Mert".into()), address: String::new() };
        assert_eq!(MessageItemViewModel::for_message(summary(Some(joined)), false).photo_address(), None);
    }

    #[test]
    fn a_row_in_sent_items_names_the_recipients() {
        let row = MessageItemViewModel::for_message(summary(Some(person("Ben", "ben@x.example"))), true);
        assert_eq!(row.sender(), "Mert Kaya");
        let mut s = summary(None);
        s.display_to = String::new();
        assert_eq!(MessageItemViewModel::for_message(s.clone(), true).sender(), text(S::Mail_NoRecipient));
        assert_eq!(MessageItemViewModel::for_message(s, false).sender(), text(S::Mail_NoSender));
    }

    #[test]
    fn a_conversation_row_takes_its_newest_senders_initials() {
        let c = conversation(&["Emma Clarke", "Alex Morgan"], 0, 3, &["m1"]);
        let mut newest = summary(Some(person("Emma Clarke", "emma@harbor.example")));
        newest.item_id = ItemId::new("m1", None);
        let row = MessageItemViewModel::for_conversation(c.clone(), false, Some(&newest), None);
        assert_eq!(row.sender(), "Emma Clarke, Alex Morgan");
        assert_eq!(row.avatar_name(), "Emma Clarke");
        assert_eq!(row.avatar_key(), "emma@harbor.example");
        assert_eq!(row.subject(), "Weekly agenda");
        assert_eq!(row.preview(), "Ekte rapor");

        let unknown = MessageItemViewModel::for_conversation(c, false, None, None);
        assert_eq!(unknown.sender(), unknown.avatar_name());
    }

    #[test]
    fn message_row_reads_state_sender_subject_and_flags() {
        let mut s = summary(Some(person("Ayşe Demir", "ayse@example.com")));
        s.is_read = false;
        s.has_attachments = true;
        s.importance = Importance::High;
        let row = MessageItemViewModel::for_message(s, false);
        assert_eq!(row.accessible_name(&now()), format!("okunmamış, Ayşe Demir, Ekim raporu, {}, ekli, önemli", row.date_text(&now())));
    }

    #[test]
    fn read_message_without_flags_reads_only_what_the_row_shows() {
        let row = MessageItemViewModel::for_message(summary(Some(person("Ayşe Demir", "ayse@example.com"))), false);
        assert_eq!(row.accessible_name(&now()), format!("Ayşe Demir, Ekim raporu, {}", row.date_text(&now())));
        assert_eq!(row.date_text(&now()), "13:55");
    }

    #[test]
    fn a_message_opened_under_a_newer_conversation_keeps_its_day() {
        let parent = MessageItemViewModel::for_conversation(conversation(&["Elif"], 0, 2, &["k1", "k2"]), false, None, None);
        let yesterday = FixedOffset::east_opt(3 * 3600).unwrap().with_ymd_and_hms(2026, 12, 2, 16, 0, 0).unwrap();
        let m = ThreadMessage {
            item_id: ItemId::new("k1", None),
            subject: "RE: Weekly agenda".into(),
            from: Some(person("Elif", "elif@x.example")),
            to: vec![],
            received: Some(yesterday),
            body: String::new(),
            is_html: false,
            preview: String::new(),
            item_class: "IPM.Note".into(),
            is_read: false,
        };
        let child = MessageItemViewModel::for_thread_message(&m, &parent);
        assert!(child.is_child());
        assert!(!child.show_subject());
        assert_eq!(child.indent_width(), 48.0);
        assert_eq!(child.date_text(&now()), list_date(&yesterday, &now(), false));
        assert_eq!(child.date_text(&now()), "Çar 16:00");
        assert_eq!(child.group_key(&now()), parent.group_key(&now()));
        let placeholder = MessageItemViewModel::for_placeholder(&parent, 0);
        assert!(placeholder.is_placeholder && placeholder.is_child());
        assert_eq!(placeholder.accessible_name(&now()), text(S::Mail_LoadingMessage));
        assert_ne!(placeholder.key(), child.key());
    }

    #[test]
    fn marking_a_conversation_unread_counts_all_its_items() {
        let mut row = MessageItemViewModel::for_conversation(conversation(&["Elif"], 0, 3, &["a", "b", "c"]), false, None, None);
        assert!(row.is_read);
        assert_eq!(row.unread_items(), 0);
        row.set_read(false);
        assert_eq!(row.unread_items(), 3);
        assert_eq!(row.item_ids().len(), 3);
        let one = MessageItemViewModel::for_message(summary(None), false);
        assert_eq!(one.item_ids(), [ItemId::new("1", None)]);
    }

    #[test]
    fn a_conversation_with_several_messages_opens_in_the_list() {
        let row = MessageItemViewModel::for_conversation(conversation(&["Elif"], 1, 3, &["a"]), false, None, Some(2));
        assert!(row.can_expand() && row.has_expander_column());
        assert_eq!(row.count_text(), "2");
        assert!(row.accessible_name(&now()).contains("2 ileti"));
        let single = MessageItemViewModel::for_conversation(conversation(&["Elif"], 0, 1, &["a"]), false, None, None);
        assert!(!single.can_expand() && single.has_expander_column() && !single.has_count());
    }

    #[test]
    fn updating_a_conversation_keeps_it_open() {
        let mut row = MessageItemViewModel::for_conversation(conversation(&["Elif"], 0, 2, &["a", "b"]), false, None, None);
        row.is_expanded = true;
        let fresh = MessageItemViewModel::for_conversation(conversation(&["Elif", "Can"], 1, 3, &["a", "b", "x"]), false, None, None);
        row.update_conversation(&fresh);
        assert!(row.is_expanded);
        assert_eq!(row.message_count, 3);
        assert!(!row.is_read);
        assert_eq!(row.sender(), "Elif, Can");
    }

    #[test]
    fn meeting_rows_say_what_they_are() {
        let mut s = summary(None);
        s.item_class = "IPM.Schedule.Meeting.Request".into();
        assert!(MessageItemViewModel::for_message(s.clone(), false).accessible_name(&now()).contains(text(S::A11y_MeetingInvitation)));
        s.item_class = "IPM.Schedule.Meeting.Canceled".into();
        assert!(MessageItemViewModel::for_message(s.clone(), false).is_meeting_cancellation());
        s.item_class = "IPM.Schedule.Meeting.Resp.Pos".into();
        assert!(MessageItemViewModel::for_message(s, false).accessible_name(&now()).contains(text(S::A11y_MeetingResponse)));
    }

    fn detail(attachments: Vec<AttachmentInfo>, body: &str) -> MailDetail {
        MailDetail {
            item_id: ItemId::new("1", None),
            subject: "Ekler".into(),
            from: Some(person("Zeynep Arslan", "zeynep@sirket.example")),
            to: vec![person("Deniz", "deniz@sirket.example"), person("Burak", "b@x.example")],
            cc: vec![],
            bcc: vec![],
            sent: Some(now()),
            received: Some(now()),
            body: body.into(),
            is_html: true,
            is_read: true,
            importance: Importance::Normal,
            attachments,
            item_class: None,
        }
    }

    fn attachment(id: &str, name: &str, size: i64, cid: Option<&str>, inline: bool) -> AttachmentInfo {
        AttachmentInfo {
            id: id.into(),
            name: name.into(),
            content_type: None,
            content_id: cid.map(Into::into),
            size,
            is_inline: inline,
            is_item_attachment: false,
        }
    }

    #[test]
    fn several_attachments_are_counted_and_summed() {
        let vm = MessageDetailViewModel::new(
            detail(vec![attachment("a", "Program.pdf", 312_422, None, false), attachment("b", "Liste.xlsx", 49_357, None, false)], ""),
            None,
        );
        assert!(vm.has_several_attachments());
        assert_eq!(vm.attachment_summary(), "2 ek · 353,3 KB");
        assert_eq!(vm.attachments_size(), "353,3 KB");
        assert_eq!(vm.attachments[0].size_text(), "305,1 KB");
        assert_eq!(vm.attachments[0].accessible_name(), "Program.pdf, 305,1 KB");
    }

    #[test]
    fn pictures_in_the_body_are_not_listed_as_attachments() {
        let vm = MessageDetailViewModel::new(
            detail(
                vec![attachment("a", "logo.png", 100, Some("logo@01"), true), attachment("b", "imza.png", 100, Some("imza@01"), true)],
                "<img src=\"cid:logo@01\">",
            ),
            None,
        );
        assert_eq!(vm.attachments.iter().map(|a| a.info.name.as_str()).collect::<Vec<_>>(), ["imza.png"]);
    }

    #[test]
    fn the_reading_pane_header_names_the_people_and_the_date() {
        let vm = MessageDetailViewModel::new(detail(vec![], ""), None);
        assert_eq!(vm.from_name(), "Zeynep Arslan");
        assert_eq!(vm.from_address(), "zeynep@sirket.example");
        assert_eq!(vm.avatar_key(), "zeynep@sirket.example");
        assert_eq!(vm.to_text(), "Deniz; Burak");
        assert!(!vm.has_cc());
        assert_eq!(vm.header_date_text(&now()), "Per 3 Aralık, 14:00");
        assert_eq!(vm.date_text(&now().timezone()), "3 Aralık 2026 Perşembe 14:00");
        assert!(!vm.is_thread());
        assert_eq!(vm.header_subject(), "Ekler");
    }

    #[test]
    fn a_conversation_in_the_reading_pane_is_titled_by_its_topic() {
        let mut d = detail(vec![], "");
        d.subject = "RE: Weekly agenda".into();
        let message = |id: &str| ThreadMessage {
            item_id: ItemId::new(id, None),
            subject: "RE: Weekly agenda".into(),
            from: None,
            to: vec![],
            received: Some(now()),
            body: String::new(),
            is_html: false,
            preview: String::new(),
            item_class: "IPM.Note".into(),
            is_read: true,
        };
        let vm = MessageDetailViewModel::new(d.clone(), Some(vec![message("a"), message("b")]));
        assert!(vm.is_thread());
        assert_eq!(vm.thread_text(), "Konuşmada 2 ileti");
        assert_eq!(vm.header_subject(), "Weekly agenda");
        d.subject = "  ".into();
        assert_eq!(MessageDetailViewModel::new(d, None).subject(), text(S::Common_NoSubject));
    }

    fn thread_message(id: &str, body: &str, is_read: bool) -> ThreadMessage {
        ThreadMessage {
            item_id: ItemId::new(id, None),
            subject: "Gündem".into(),
            from: Some(person("Elif", "elif@sirket.example")),
            to: vec![],
            received: Some(now()),
            body: format!("<p>{body}</p>"),
            is_html: true,
            preview: body.into(),
            item_class: "IPM.Note".into(),
            is_read,
        }
    }

    #[test]
    fn expanding_a_conversation_opens_its_folded_messages() {
        let thread = vec![thread_message("3", "En yeni", true), thread_message("2", "Orta", true), thread_message("1", "En eski", true)];
        let mut vm = MessageDetailViewModel::new(detail(vec![], "<p>x</p>"), Some(thread));
        assert!(vm.can_expand_thread());
        assert_eq!(vm.body_html(&now()).matches("<details class=\"pc-msg\" open>").count(), 1);

        vm.expand_thread();

        assert!(!vm.can_expand_thread());
        assert_eq!(vm.body_html(&now()).matches("<details class=\"pc-msg\" open>").count(), 3);
        // Nothing to open when every message already is.
        let unread = vec![thread_message("2", "a", false), thread_message("1", "b", false)];
        assert!(!MessageDetailViewModel::new(detail(vec![], ""), Some(unread)).can_expand_thread());
        assert!(!MessageDetailViewModel::new(detail(vec![], "<p>x</p>"), None).can_expand_thread());
    }

    #[test]
    fn remote_pictures_wait_for_the_reader() {
        let mut vm = MessageDetailViewModel::new(detail(vec![], r#"<img src="https://x/a.png">"#), None);
        assert!(vm.has_blocked_content());
        assert!(vm.show_remote_content_banner());
        vm.allow_remote_content = true;
        assert!(!vm.show_remote_content_banner());
        assert!(!MessageDetailViewModel::new(detail(vec![], "<p>x</p>"), None).has_blocked_content());
        // Plain text has no pictures to block, whatever it says.
        let mut text = detail(vec![], "https://x/a.png src=https://y");
        text.is_html = false;
        assert!(!MessageDetailViewModel::new(text, None).has_blocked_content());
        let remote_in_thread = vec![thread_message("2", "<img src=https://x/a.png>", true), thread_message("1", "b", true)];
        assert!(MessageDetailViewModel::new(detail(vec![], ""), Some(remote_in_thread)).has_blocked_content());
    }

    #[test]
    fn the_body_starts_with_a_header_only_printing_shows() {
        let vm = MessageDetailViewModel::new(detail(vec![], "<html><body><p>Merhaba</p></body></html>"), None);
        let html = vm.body_html(&now());
        assert!(html.starts_with("<html><body><style>@media screen{.pc-print{display:none}}</style><div class=\"pc-print\""), "{html}");
        assert!(html.contains("<div><b>Kimden:</b> Zeynep Arslan &lt;zeynep@sirket.example&gt;</div>"));
        assert!(html.contains("<div><b>Kime:</b> Deniz; Burak</div>"));
        assert!(!html.contains("Bilgi:")); // no Cc
        assert!(html.contains("<p>Merhaba</p>"));
        // A plain-text body is shown as written; a conversation prints only its topic (each message has its header).
        let mut text = detail(vec![], "a < b");
        text.is_html = false;
        assert!(MessageDetailViewModel::new(text, None).body_html(&now()).contains("<pre style=\"white-space:pre-wrap;font-family:inherit;font-size:inherit\">a &lt; b</pre>"));
        let thread = MessageDetailViewModel::new(detail(vec![], ""), Some(vec![thread_message("2", "a", true), thread_message("1", "b", true)]));
        assert!(!thread.body_html(&now()).contains("Kimden:"));
    }
}
