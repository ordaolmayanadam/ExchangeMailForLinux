//! The data the EWS client reads and writes; the Windows version's `ExchangeMail.Core/Models`.

use std::fmt;

use chrono::{DateTime, FixedOffset, NaiveDate};

/// When something happened, with the offset the server gave.
pub type Time = DateTime<FixedOffset>;

/// An item's id and the change key that must accompany a change to it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ItemId {
    pub id: String,
    pub change_key: Option<String>,
}

impl ItemId {
    pub fn new(id: impl Into<String>, change_key: Option<String>) -> ItemId {
        ItemId { id: id.into(), change_key }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct MailboxAddress {
    pub name: Option<String>,
    pub address: String,
}

impl MailboxAddress {
    /// The name, or the address when there is no name.
    pub fn display(&self) -> &str {
        match &self.name {
            Some(n) if !n.trim().is_empty() => n,
            _ => &self.address,
        }
    }
}

impl fmt::Display for MailboxAddress {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.name {
            Some(n) if !n.trim().is_empty() && *n != self.address => write!(f, "{n} <{}>", self.address),
            _ => f.write_str(&self.address),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Importance {
    Low,
    #[default]
    Normal,
    High,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum WellKnownFolder {
    #[default]
    None,
    Inbox,
    Drafts,
    SentItems,
    DeletedItems,
    JunkEmail,
    Outbox,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum DeleteMode {
    #[default]
    MoveToDeletedItems,
    SoftDelete,
    HardDelete,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ComposeMode {
    #[default]
    New,
    Reply,
    ReplyAll,
    Forward,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MailFolder {
    pub id: String,
    pub parent_id: Option<String>,
    pub display_name: String,
    pub total_count: i32,
    pub unread_count: i32,
    pub well_known: WellKnownFolder,
    pub children: Vec<MailFolder>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct FolderCounts {
    pub unread: i32,
    pub total: i32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MailSummary {
    pub item_id: ItemId,
    pub subject: String,
    pub from: Option<MailboxAddress>,
    pub display_to: String,
    pub received: Time,
    pub is_read: bool,
    pub has_attachments: bool,
    pub importance: Importance,
    pub preview: String,
    pub item_class: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MailPage {
    pub items: Vec<MailSummary>,
    pub total_count: i32,
    pub next_offset: i32,
    pub is_last_page: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AttachmentInfo {
    pub id: String,
    pub name: String,
    pub content_type: Option<String>,
    pub content_id: Option<String>,
    pub size: i64,
    pub is_inline: bool,
    pub is_item_attachment: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AttachmentContent {
    pub file_name: String,
    pub content_type: Option<String>,
    pub content: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MailDetail {
    pub item_id: ItemId,
    pub subject: String,
    pub from: Option<MailboxAddress>,
    pub to: Vec<MailboxAddress>,
    pub cc: Vec<MailboxAddress>,
    pub bcc: Vec<MailboxAddress>,
    pub sent: Option<Time>,
    pub received: Option<Time>,
    pub body: String,
    pub is_html: bool,
    pub is_read: bool,
    pub importance: Importance,
    pub attachments: Vec<AttachmentInfo>,
    pub item_class: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ConversationSummary {
    pub conversation_id: String,
    pub topic: String,
    pub senders: Vec<String>,
    pub recipients: Vec<String>,
    pub last_delivery: Time,
    pub message_count: i32,
    pub global_message_count: i32,
    pub unread_count: i32,
    pub has_attachments: bool,
    pub importance: Importance,
    pub item_ids: Vec<ItemId>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ConversationPage {
    pub items: Vec<ConversationSummary>,
    pub total_count: i32,
    pub next_offset: i32,
    pub is_last_page: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MeetingInvitation {
    pub start: Time,
    pub end: Time,
    pub is_all_day: bool,
    pub location: String,
    pub organizer: Option<MailboxAddress>,
    pub calendar_item_id: Option<ItemId>,
    /// An invitation to a whole series: the times are its first meeting's.
    pub is_series: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ThreadMessage {
    pub item_id: ItemId,
    pub subject: String,
    pub from: Option<MailboxAddress>,
    pub to: Vec<MailboxAddress>,
    pub received: Option<Time>,
    pub body: String,
    pub is_html: bool,
    pub preview: String,
    pub item_class: String,
    pub is_read: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct OutgoingAttachment {
    pub name: String,
    pub content_type: String,
    pub content: Vec<u8>,
    pub content_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct OutgoingMessage {
    pub mode: ComposeMode,
    pub reference_item_id: Option<ItemId>,
    pub to: Vec<String>,
    pub cc: Vec<String>,
    pub bcc: Vec<String>,
    pub subject: String,
    pub html_body: String,
    pub importance: Importance,
    pub attachments: Vec<OutgoingAttachment>,
    pub existing_draft_id: Option<ItemId>,
    pub removed_attachment_ids: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ResponseType {
    #[default]
    Unknown,
    Organizer,
    Tentative,
    Accept,
    Decline,
    NoResponseReceived,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum FreeBusyStatus {
    #[default]
    Free,
    Tentative,
    Busy,
    OOF,
    WorkingElsewhere,
    NoData,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MeetingResponse {
    Accept,
    Tentative,
    Decline,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CalendarEvent {
    pub item_id: ItemId,
    pub subject: String,
    pub start: Time,
    pub end: Time,
    pub is_all_day: bool,
    pub location: String,
    pub organizer: Option<MailboxAddress>,
    pub my_response: ResponseType,
    pub is_meeting: bool,
    pub is_cancelled: bool,
    pub is_recurring: bool,
    /// Marked Personal, Private or Confidential in Exchange, or without a mark at all (then not taken for a public one).
    pub is_private: bool,
    pub free_busy: FreeBusyStatus,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Attendee {
    pub mailbox: MailboxAddress,
    pub response: ResponseType,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CalendarEventDetail {
    pub event: CalendarEvent,
    pub body: String,
    pub is_html: bool,
    pub required_attendees: Vec<Attendee>,
    pub optional_attendees: Vec<Attendee>,
    pub reminder_minutes: Option<i32>,
    pub join_url: Option<String>,
    pub attachments: Option<Vec<AttachmentInfo>>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EventReminder {
    pub item_id: ItemId,
    pub subject: String,
    pub location: String,
    pub start: Time,
    pub end: Time,
    pub reminder_time: Time,
    pub is_calendar: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BusyInterval {
    pub start: Time,
    pub end: Time,
    pub status: FreeBusyStatus,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AttendeeAvailability {
    pub address: String,
    pub busy: Vec<BusyInterval>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RecurrenceKind {
    Daily,
    Weekdays,
    Weekly,
    Monthly,
    Yearly,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RecurrencePattern {
    pub kind: RecurrenceKind,
    pub until: Option<NaiveDate>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NewAppointment {
    pub subject: String,
    pub location: String,
    pub start: Time,
    pub end: Time,
    pub is_all_day: bool,
    pub html_body: String,
    pub required_attendees: Vec<String>,
    pub optional_attendees: Vec<String>,
    pub reminder_minutes: Option<i32>,
    pub free_busy: FreeBusyStatus,
    pub recurrence: Option<RecurrencePattern>,
}

impl Default for NewAppointment {
    fn default() -> Self {
        let epoch = DateTime::UNIX_EPOCH.fixed_offset();
        NewAppointment {
            subject: String::new(),
            location: String::new(),
            start: epoch,
            end: epoch,
            is_all_day: false,
            html_body: String::new(),
            required_attendees: Vec::new(),
            optional_attendees: Vec::new(),
            reminder_minutes: Some(15),
            free_busy: FreeBusyStatus::Busy,
            recurrence: None,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ContactInfo {
    pub item_id: Option<ItemId>,
    pub display_name: String,
    pub email: Option<String>,
    pub company: Option<String>,
    pub job_title: Option<String>,
    pub department: Option<String>,
    pub business_phone: Option<String>,
    pub mobile_phone: Option<String>,
    pub is_distribution_list: bool,
    pub given_name: Option<String>,
    pub surname: Option<String>,
    /// Your own contact's other addresses.
    pub email2: Option<String>,
    pub email3: Option<String>,
}

impl ContactInfo {
    /// A company directory entry rather than one of the user's own contacts.
    pub fn is_directory_entry(&self) -> bool {
        self.item_id.is_none()
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct DirectoryPerson {
    pub display_name: String,
    pub email: Option<String>,
    pub job_title: Option<String>,
    pub department: Option<String>,
    pub company: Option<String>,
    pub office: Option<String>,
    pub business_phone: Option<String>,
    pub mobile_phone: Option<String>,
    pub manager_name: Option<String>,
    pub manager_email: Option<String>,
    pub direct_reports: Vec<MailboxAddress>,
    pub photo: Option<Vec<u8>>,
    pub is_distribution_list: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AutomaticReply {
    pub message: String,
    pub start: Option<Time>,
    pub end: Option<Time>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DistributionListMember {
    pub address: MailboxAddress,
    pub is_group: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DistributionListMembers {
    pub members: Vec<DistributionListMember>,
    pub total_count: i32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ContactPage {
    pub items: Vec<ContactInfo>,
    pub total_count: i32,
    pub next_offset: i32,
    pub is_last_page: bool,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct NewContact {
    pub given_name: String,
    pub surname: String,
    pub email: String,
    pub company: String,
    pub job_title: String,
    pub department: String,
    pub business_phone: String,
    pub mobile_phone: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RecipientMailTips {
    pub address: String,
    pub out_of_office: Option<AutomaticReply>,
    pub mailbox_full: bool,
    pub custom_tip: Option<String>,
    pub total_member_count: Option<i32>,
    pub external_member_count: Option<i32>,
    pub max_message_size: Option<i64>,
    pub delivery_restricted: bool,
    pub is_moderated: bool,
    pub invalid_recipient: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AutoReplyState {
    Disabled,
    Enabled,
    Scheduled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ExternalAudience {
    None,
    Known,
    All,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AutoReplySettings {
    pub state: AutoReplyState,
    pub start: Option<Time>,
    pub end: Option<Time>,
    pub internal_reply_html: String,
    pub external_reply_html: String,
    pub external_audience: ExternalAudience,
}

impl AutoReplySettings {
    /// Whether replies are going out at `now`.
    pub fn is_active(&self, now: Time) -> bool {
        match self.state {
            AutoReplyState::Enabled => true,
            AutoReplyState::Scheduled => match (self.start, self.end) {
                (Some(s), Some(e)) => s <= now && now < e,
                _ => false,
            },
            AutoReplyState::Disabled => false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MailboxEventKind {
    NewMail,
    Created,
    Deleted,
    Modified,
    Moved,
    Copied,
    Other,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MailboxEvent {
    pub kind: MailboxEventKind,
    pub folder_id: Option<String>,
    pub parent_folder_id: Option<String>,
    pub old_parent_folder_id: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{DateTime, Duration};

    #[test]
    fn mailbox_display_matches_windows() {
        assert_eq!(MailboxAddress { name: Some("Ayşe".into()), address: "a@x".into() }.to_string(), "Ayşe <a@x>");
        assert_eq!(MailboxAddress { name: Some("a@x".into()), address: "a@x".into() }.to_string(), "a@x");
    }

    #[test]
    fn auto_reply_scheduled_is_active_only_inside_range() {
        let start = DateTime::parse_from_rfc3339("2026-12-01T09:00:00+03:00").unwrap();
        let end = start + Duration::days(2);
        let s = AutoReplySettings {
            state: AutoReplyState::Scheduled,
            start: Some(start),
            end: Some(end),
            internal_reply_html: String::new(),
            external_reply_html: String::new(),
            external_audience: ExternalAudience::None,
        };
        assert!(!s.is_active(start - Duration::seconds(1)));
        assert!(s.is_active(start));
        assert!(s.is_active(end - Duration::seconds(1)));
        assert!(!s.is_active(end));
    }
}
