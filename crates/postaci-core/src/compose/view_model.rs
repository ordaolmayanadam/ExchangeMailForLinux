//! A message being written (C# `ComposeViewModel`): its fields, attachments and recipient warnings. Saving and
//! sending are in the second half of this file.

use super::html::{
    data_uri, guess_content_type, plain_text_to_html, signature_html, MAX_INLINE_PICTURE_BYTES,
};
use super::mail_tips;
use super::recipients::{self, format_recipient, RecipientMark};
use crate::diagnostics;
use crate::error_text::{describe, kind};
use crate::format::mail_format::{file_size, header_date};
use crate::format::recipients::{last_token, parse, parse_named};
use crate::message_html::extract_body_html;
use crate::model::Model;
use crate::session::MailSession;
use crate::strings::{fmt, text, S};
use postaci_ews::model::{
    AttachmentInfo, ComposeMode, Importance, ItemId, MailDetail, MailboxAddress, OutgoingAttachment, RecipientMailTips,
};
use postaci_ews::EwsClient;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;
use tokio::sync::broadcast;
use tokio::task::AbortHandle;

const REPLY_PREFIXES: [&str; 4] = ["YNT:", "RE:", "AW:", "SV:"];
const FORWARD_PREFIXES: [&str; 5] = ["İLT:", "ILT:", "FW:", "FWD:", "WG:"];

/// Recipient warnings are asked for once typing has paused this long, so a half-typed address is not sent.
const MAIL_TIPS_DELAY: Duration = Duration::from_millis(800);

/// What the window writes: a new message, or a reply or forward of the message it needs (the type says so, where
/// C# checked it at run time).
#[derive(Debug, Clone, PartialEq)]
pub enum ComposeTarget {
    New,
    Reply(MailDetail),
    ReplyAll(MailDetail),
    Forward(MailDetail),
}

/// What the compose window shows.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ComposeState {
    pub mode: ComposeMode,
    pub is_editing_draft: bool,
    pub to: String,
    pub cc: String,
    pub bcc: String,
    pub subject: String,
    /// The Cc and Bcc rows. As in Outlook they start hidden, offered at the end of To ("Bilgi · Gizli"), and show
    /// once chosen or filled; they then stay.
    pub show_cc: bool,
    pub show_bcc: bool,
    pub is_high_importance: bool,
    pub is_busy: bool,
    /// The quoted original of a reply or forward is being loaded into the editor.
    pub is_loading_original: bool,
    pub error_message: Option<String>,
    pub info_message: Option<String>,
    /// The recipient warnings, one line each (see [`mail_tips::lines`]).
    pub mail_tips: Vec<String>,
    /// How each recipient's pill is drawn, by lower-case address.
    pub recipient_marks: HashMap<String, RecipientMark>,
    /// New files to attach.
    pub attachments: Vec<OutgoingAttachment>,
    /// Attachments already on the draft (editing a draft, or after saving).
    pub existing_attachments: Vec<AttachmentInfo>,
    /// Who wrote the original and when; the subject is already in the title and the subject box.
    pub original_summary: String,
    /// A reply or forward whose quoted original Exchange has not added to the body yet.
    pub is_response: bool,
    /// Files of the original a reply can take along (Exchange leaves them out of replies; forwards carry them).
    pub original_files: usize,
}

impl ComposeState {
    pub fn window_title(&self) -> String {
        let title = text(if self.is_editing_draft {
            S::Compose_TitleDraft
        } else {
            match self.mode {
                ComposeMode::Reply => S::Compose_TitleReply,
                ComposeMode::ReplyAll => S::Compose_TitleReplyAll,
                ComposeMode::Forward => S::Compose_TitleForward,
                ComposeMode::New => S::Compose_TitleNew,
            }
        });
        if self.subject.trim().is_empty() { title.to_owned() } else { format!("{title} – {}", self.subject) }
    }

    /// Whether To ends with a choice of copies still hidden.
    pub fn offers_copies(&self) -> bool {
        !self.show_cc || !self.show_bcc
    }

    /// Whether both are still hidden, so To ends with "Bilgi · Gizli".
    pub fn offers_both_copies(&self) -> bool {
        !self.show_cc && !self.show_bcc
    }

    pub fn mail_tips_text(&self) -> String {
        self.mail_tips.join("\n")
    }

    /// What the message's files weigh: new ones and those already on the draft.
    pub fn attachments_bytes(&self) -> i64 {
        self.attachments.iter().map(|a| a.content.len() as i64).sum::<i64>()
            + self.existing_attachments.iter().map(|a| a.size).sum::<i64>()
    }

    pub fn attachments_size_text(&self) -> String {
        file_size(self.attachments_bytes().max(0) as u64)
    }

    pub fn has_any_attachments(&self) -> bool {
        !self.attachments.is_empty() || !self.existing_attachments.is_empty()
    }

    /// "Ekler", or "Ekler · toplam 1,2 MB" once there are some.
    pub fn attachments_header(&self) -> String {
        if self.has_any_attachments() {
            format!("{} {}", text(S::Compose_AttachmentsTotal), self.attachments_size_text())
        } else {
            text(S::Compose_Attachments).to_owned()
        }
    }

    /// The attachment area shows only with something in it: files, or a reply's offer to take the original's files.
    pub fn shows_attachment_area(&self) -> bool {
        self.has_any_attachments() || self.can_add_original_attachments()
    }

    pub fn can_add_original_attachments(&self) -> bool {
        self.original_files > 0
    }

    pub fn add_original_attachments_text(&self) -> String {
        fmt(S::Compose_AddOriginalAttachments, &[&self.original_files])
    }
}

/// What the compose view model tells the window (C# events).
#[derive(Debug, Clone, PartialEq)]
pub enum ComposeEvent {
    /// The editor's body is replaced (the server added the quoted original; a draft's pictures were loaded).
    BodyReplaced(String),
    /// The message went; the window closes.
    Sent,
    /// The draft was saved; the window resets its "unsaved changes" baseline.
    DraftSaved,
    /// The user chose to add an attachment instead of sending; the window opens the file picker.
    AttachRequested,
    /// The server refused the password: nothing more is sent; the main window asks for it again.
    PasswordRefused,
}

/// Where a picture put into the editor goes.
#[derive(Debug, Clone, PartialEq)]
pub enum Picture {
    /// Into the text, as this data: URI.
    Inline(String),
    /// Too large for the text: added as a file.
    Attached,
}

/// A message being written. Cloning shares it; its work runs on the tokio runtime and lands in [`ComposeState`].
#[derive(Clone)]
pub struct ComposeViewModel {
    inner: Arc<Inner>,
}

struct Inner {
    session: Arc<MailSession>,
    /// The message replied to or forwarded.
    original: Option<MailDetail>,
    initial_html: String,
    state: Model<ComposeState>,
    events: broadcast::Sender<ComposeEvent>,
    work: Mutex<Work>,
}

/// What the view model keeps for itself.
#[derive(Default)]
struct Work {
    /// The draft this window writes to, once it exists on the server.
    draft_id: Option<ItemId>,
    /// The draft opened for editing, loaded into the editor in full when the editor is ready.
    draft_source: Option<MailDetail>,
    removed_attachment_ids: Vec<String>,
    saved_fields: Option<String>,
    check_recipients: bool,
    tips: Vec<RecipientMailTips>,
    tip_recipients: Vec<MailboxAddress>,
    tips_key: Option<String>,
    tips_gen: u64,
    tips_wait: Option<AbortHandle>,
    original_attachments_added: bool,
}

/// "A; B; " for a prefilled field: the trailing separator leaves the caret after the last pill.
fn join_prefill<'a>(addresses: impl IntoIterator<Item = &'a MailboxAddress>) -> String {
    let parts: Vec<String> = addresses.into_iter().filter(|a| !a.address.is_empty()).map(format_recipient).collect();
    if parts.is_empty() { String::new() } else { parts.join("; ") + "; " }
}

/// The subject with `prefix` before it, unless it already starts with one of `known`.
fn prefixed(prefix: S, subject: &str, known: &[&str]) -> String {
    let trimmed = subject.trim_start();
    let lower = trimmed.to_lowercase();
    if known.iter().any(|p| lower.starts_with(&p.to_lowercase())) {
        trimmed.to_owned()
    } else {
        format!("{}{trimmed}", text(prefix))
    }
}

fn same(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

/// The file's name without its folders (the error, the attachment): a path is never shown or kept.
fn file_name_of(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}

impl ComposeViewModel {
    pub fn new(session: Arc<MailSession>, target: ComposeTarget) -> ComposeViewModel {
        ComposeViewModel::build(session, target, None)
    }

    /// Opens an existing message from the Drafts folder for editing.
    pub fn for_draft(session: Arc<MailSession>, draft: MailDetail) -> ComposeViewModel {
        ComposeViewModel::build(session, ComposeTarget::New, Some(draft))
    }

    fn build(session: Arc<MailSession>, target: ComposeTarget, draft: Option<MailDetail>) -> ComposeViewModel {
        let me = session.account.email.clone();
        let not_me = |m: &&MailboxAddress| !same(&m.address, &me);
        let mut s = ComposeState::default();
        let original = match target {
            ComposeTarget::New => None,
            ComposeTarget::Reply(o) => {
                s.mode = ComposeMode::Reply;
                s.to = join_prefill(o.from.iter());
                s.subject = prefixed(S::Compose_ReplyPrefix, &o.subject, &REPLY_PREFIXES);
                Some(o)
            }
            ComposeTarget::ReplyAll(o) => {
                s.mode = ComposeMode::ReplyAll;
                let mut to: Vec<&MailboxAddress> = Vec::new();
                for m in o.from.iter().chain(o.to.iter().filter(not_me)) {
                    if !to.iter().any(|t| same(&t.address, &m.address)) {
                        to.push(m);
                    }
                }
                s.to = join_prefill(to);
                s.cc = join_prefill(o.cc.iter().filter(not_me));
                s.subject = prefixed(S::Compose_ReplyPrefix, &o.subject, &REPLY_PREFIXES);
                Some(o)
            }
            ComposeTarget::Forward(o) => {
                s.mode = ComposeMode::Forward;
                s.subject = prefixed(S::Compose_ForwardPrefix, &o.subject, &FORWARD_PREFIXES);
                Some(o)
            }
        };
        if let Some(o) = &original {
            let from = o.from.as_ref().map_or("", |f| f.display());
            s.original_summary = format!("{from} · {}", header_date(o.received.as_ref().or(o.sent.as_ref()), &session.clock.now()));
            if s.mode != ComposeMode::Forward {
                s.original_files = o.attachments.iter().filter(|a| !a.is_inline).count();
            }
        }
        s.is_response = s.mode != ComposeMode::New;

        // Two empty paragraphs to type in, then the signature.
        let signature = session.preferences.read(signature_html);
        let mut initial_html =
            if signature.is_empty() { "<p><br></p>".to_owned() } else { format!("<p><br></p><p><br></p>{signature}") };

        let mut work = Work::default();
        if let Some(d) = draft {
            s.is_editing_draft = true;
            s.is_response = false;
            s.to = join_prefill(&d.to);
            s.cc = join_prefill(&d.cc);
            s.bcc = join_prefill(&d.bcc);
            s.subject = d.subject.clone();
            s.is_high_importance = d.importance == Importance::High;
            s.existing_attachments = d.attachments.iter().filter(|a| !a.is_inline).cloned().collect();
            initial_html = if d.is_html { extract_body_html(&d.body) } else { plain_text_to_html(&d.body) };
            work.draft_id = Some(d.item_id.clone());
            work.draft_source = Some(d);
        }
        s.show_cc = !s.cc.is_empty();
        s.show_bcc = !s.bcc.is_empty();

        ComposeViewModel {
            inner: Arc::new(Inner {
                original,
                session,
                initial_html,
                state: Model::new(s),
                events: broadcast::channel(16).0,
                work: Mutex::new(work),
            }),
        }
    }

    pub fn state(&self) -> &Model<ComposeState> {
        &self.inner.state
    }

    pub fn events(&self) -> broadcast::Receiver<ComposeEvent> {
        self.inner.events.subscribe()
    }

    pub fn session(&self) -> &Arc<MailSession> {
        &self.inner.session
    }

    /// The HTML the editor starts with (the signature, or the draft's body).
    pub fn initial_html(&self) -> String {
        self.inner.initial_html.clone()
    }

    fn client(&self) -> &EwsClient {
        &self.inner.session.client
    }

    fn work(&self) -> MutexGuard<'_, Work> {
        self.inner.work.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn set_to(&self, value: &str) {
        self.inner.state.update(|s| s.to = value.to_owned());
        self.schedule_mail_tips();
    }

    pub fn set_cc(&self, value: &str) {
        self.inner.state.update(|s| {
            s.cc = value.to_owned();
            s.show_cc |= !value.is_empty();
        });
        self.schedule_mail_tips();
    }

    pub fn set_bcc(&self, value: &str) {
        self.inner.state.update(|s| {
            s.bcc = value.to_owned();
            s.show_bcc |= !value.is_empty();
        });
        self.schedule_mail_tips();
    }

    pub fn set_subject(&self, value: &str) {
        self.inner.state.update(|s| s.subject = value.to_owned());
    }

    pub fn set_high_importance(&self, value: bool) {
        self.inner.state.update(|s| s.is_high_importance = value);
    }

    pub fn show_cc(&self) {
        self.inner.state.update(|s| s.show_cc = true);
    }

    pub fn show_bcc(&self) {
        self.inner.state.update(|s| s.show_bcc = true);
    }

    /// Ask Exchange about the recipients as they are typed (MailTips); the window turns it on once shown.
    pub fn set_check_recipients(&self, on: bool) {
        self.work().check_recipients = on;
    }

    fn schedule_mail_tips(&self) {
        let mut work = self.work();
        if !work.check_recipients {
            return;
        }
        if let Some(wait) = work.tips_wait.take() {
            wait.abort(); // more typing
        }
        let vm = self.clone();
        work.tips_wait = Some(
            tokio::spawn(async move {
                tokio::time::sleep(MAIL_TIPS_DELAY).await;
                vm.refresh_mail_tips().await;
            })
            .abort_handle(),
        );
    }

    /// Asks Exchange about the complete addresses in To, Cc and Bcc (not again for the same ones) and shows the
    /// warnings. A failure shows none: the warnings only inform, sending does not depend on them.
    pub async fn refresh_mail_tips(&self) {
        let (to, cc, bcc) = self.inner.state.read(|s| (s.to.clone(), s.cc.clone(), s.bcc.clone()));
        let mut recipients: Vec<MailboxAddress> = Vec::new();
        for r in parse_named(&to).into_iter().chain(parse_named(&cc)).chain(parse_named(&bcc)) {
            if !recipients.iter().any(|x| same(&x.address, &r.address)) {
                recipients.push(r);
            }
        }
        let mut keys: Vec<String> = recipients.iter().map(|r| r.address.to_lowercase()).collect();
        keys.sort();
        let key = keys.join(";");

        let asked = {
            let mut work = self.work();
            work.tips_gen += 1;
            if work.tips_key.as_deref() == Some(key.as_str()) {
                drop(work);
                self.update_mail_tips();
                return;
            }
            work.tips_gen
        };
        let mut tips = Vec::new();
        if !recipients.is_empty() {
            let addresses: Vec<String> = recipients.iter().map(|r| r.address.clone()).collect();
            match self.client().get_mail_tips(&self.inner.session.account.email, &addresses).await {
                Ok(found) => tips = found,
                Err(e) => diagnostics::log("MailTips", kind(&e)),
            }
        }
        {
            let mut work = self.work();
            if work.tips_gen != asked {
                return; // a newer question is on its way
            }
            work.tips = tips;
            work.tip_recipients = recipients;
            work.tips_key = Some(key);
        }
        self.update_mail_tips();
    }

    /// Size limits depend on the attachments, which change without asking Exchange again.
    fn update_mail_tips(&self) {
        let (tips, recipients) = {
            let work = self.work();
            (work.tips.clone(), work.tip_recipients.clone())
        };
        let zone = self.inner.session.clock.now().timezone();
        self.inner.state.update(|s| {
            let bytes = s.attachments_bytes();
            s.mail_tips = mail_tips::lines(&tips, &recipients, bytes, &zone);
            s.recipient_marks = recipients::marks(&tips, bytes);
        });
    }

    fn fields_key(&self) -> String {
        fn addresses(text: &str) -> String {
            let (valid, invalid) = parse(text);
            let mut all: Vec<String> = valid.into_iter().chain(invalid).map(|a| a.trim().to_lowercase()).collect();
            all.sort();
            all.join(";")
        }
        self.inner.state.read(|s| {
            format!("{}\n{}\n{}\n{}\n{}", addresses(&s.to), addresses(&s.cc), addresses(&s.bcc), s.subject.trim(), s.is_high_importance)
        })
    }

    /// Takes the fields as they are now as unchanged: the window calls it once it has filled them.
    pub fn mark_fields_saved(&self) {
        let key = self.fields_key();
        self.work().saved_fields = Some(key);
    }

    /// Recipients, subject or importance changed since the window filled its fields or the last save. Recipients
    /// compare by address, so a pill that only got its name is no change.
    pub fn has_field_changes(&self) -> bool {
        let saved = self.work().saved_fields.clone();
        saved.is_some_and(|saved| saved != self.fields_key())
    }

    /// Attachments were added or removed since the last save.
    pub fn has_attachment_changes(&self) -> bool {
        !self.work().removed_attachment_ids.is_empty() || self.inner.state.read(|s| !s.attachments.is_empty())
    }

    pub fn add_attachment(&self, file_name: &str, content: Vec<u8>) {
        let name = file_name_of(file_name);
        let attachment =
            OutgoingAttachment { name: name.to_owned(), content_type: guess_content_type(name).to_owned(), content, content_id: None };
        self.inner.state.update(|s| s.attachments.push(attachment));
        self.update_mail_tips();
    }

    /// A file that could not be read: said by its name and the kind of error, never its path.
    pub fn attach_failed(&self, file_name: &str, error: &std::io::Error) {
        let message = fmt(S::Compose_AttachFailed, &[&file_name_of(file_name), &error.kind()]);
        self.inner.state.update(|s| s.error_message = Some(message));
    }

    pub fn remove_attachment(&self, index: usize) {
        self.inner.state.update(|s| {
            if index < s.attachments.len() {
                s.attachments.remove(index);
            }
        });
        self.update_mail_tips();
    }

    pub fn remove_existing_attachment(&self, id: &str) {
        let removed = self.inner.state.update(|s| {
            let before = s.existing_attachments.len();
            s.existing_attachments.retain(|a| a.id != id);
            before != s.existing_attachments.len()
        });
        if removed {
            self.work().removed_attachment_ids.push(id.to_owned());
            self.update_mail_tips();
        }
    }

    /// The files of the original a reply can still take along.
    fn original_files(&self) -> Vec<AttachmentInfo> {
        let mode = self.inner.state.read(|s| s.mode);
        if !matches!(mode, ComposeMode::Reply | ComposeMode::ReplyAll) || self.work().original_attachments_added {
            return Vec::new();
        }
        self.inner.original.as_ref().map(|o| o.attachments.iter().filter(|a| !a.is_inline).cloned().collect()).unwrap_or_default()
    }

    /// Downloads the original's files and attaches them to this reply.
    pub async fn add_original_attachments(&self) {
        let files = self.original_files();
        if files.is_empty() {
            return;
        }
        for file in &files {
            match self.client().get_attachment(file).await {
                Ok(content) => {
                    let content_type = content.content_type.unwrap_or_else(|| guess_content_type(&content.file_name).to_owned());
                    let attachment = OutgoingAttachment { name: content.file_name, content_type, content: content.content, content_id: None };
                    self.inner.state.update(|s| s.attachments.push(attachment));
                }
                Err(e) => {
                    let message = fmt(S::Compose_AddOriginalAttachmentsFailed, &[&describe(&e)]);
                    self.inner.state.update(|s| s.error_message = Some(message));
                    self.update_mail_tips();
                    return;
                }
            }
        }
        self.work().original_attachments_added = true;
        self.inner.state.update(|s| s.original_files = 0);
        self.update_mail_tips();
    }

    /// A picture pasted or inserted: into the text up to [`MAX_INLINE_PICTURE_BYTES`], above it as a file.
    pub fn picture(&self, file_name: &str, content: Vec<u8>) -> Picture {
        if content.len() as u64 > MAX_INLINE_PICTURE_BYTES {
            self.add_attachment(file_name, content);
            Picture::Attached
        } else {
            Picture::Inline(data_uri(guess_content_type(file_name), &content))
        }
    }

    /// People for the name being typed last in a recipient field, from the directory; nothing for fewer than two
    /// letters, a typed address or when the server cannot answer.
    pub async fn suggest_recipients(&self, field_text: &str) -> Vec<MailboxAddress> {
        let token = last_token(field_text);
        if token.chars().count() < 2 || token.contains('@') {
            return Vec::new();
        }
        self.client().resolve_names(token).await.unwrap_or_default()
    }

    /// The directory's name for a recipient typed as an address, or none: the pill then keeps the address.
    pub async fn find_name(&self, address: &str) -> Option<String> {
        let found = self.client().resolve_names(address).await.ok()?;
        let name = found.into_iter().find(|f| same(&f.address, address))?.name?;
        let name = name.trim();
        (!name.is_empty() && !same(name, address)).then(|| name.to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::format::recipients::parse;
    use crate::mail::fixtures::{clock, ME};
    use crate::preferences::UserPreferences;
    use crate::settings::AccountSettings;
    use postaci_ews::fake::{ok_body, FakeEwsServer};
    use postaci_ews::model::{Importance, ItemId};
    use std::time::Duration;

    pub(super) fn session_with(server: &FakeEwsServer, preferences: UserPreferences) -> Arc<MailSession> {
        let account = AccountSettings { email: ME.into(), ..AccountSettings::default() };
        Arc::new(MailSession::new(server.client(), account, preferences, clock()))
    }

    pub(super) fn session(server: &FakeEwsServer) -> Arc<MailSession> {
        session_with(server, UserPreferences::default())
    }

    fn person(name: Option<&str>, address: &str) -> MailboxAddress {
        MailboxAddress { name: name.map(str::to_owned), address: address.into() }
    }

    fn file(id: &str, name: &str, content_id: Option<&str>, size: i64, inline: bool) -> AttachmentInfo {
        AttachmentInfo {
            id: id.into(),
            name: name.into(),
            content_type: None,
            content_id: content_id.map(str::to_owned),
            size,
            is_inline: inline,
            is_item_attachment: false,
        }
    }

    pub(super) fn original(subject: &str, from: MailboxAddress, to: Vec<MailboxAddress>, cc: Vec<MailboxAddress>) -> MailDetail {
        MailDetail {
            item_id: ItemId::new("O", Some("o1".into())),
            subject: subject.into(),
            from: Some(from),
            to,
            cc,
            bcc: vec![],
            sent: None,
            received: Some(clock().now().fixed_offset()),
            body: "<p>x</p>".into(),
            is_html: true,
            is_read: true,
            importance: Importance::Normal,
            attachments: vec![],
            item_class: None,
        }
    }

    const ONE_AWAY: &str = r#"<m:GetMailTipsResponse ResponseClass="Success"><m:ResponseCode>NoError</m:ResponseCode><m:ResponseMessages>
          <m:MailTipsResponseMessageType ResponseClass="Success"><m:ResponseCode>NoError</m:ResponseCode>
            <m:MailTips><t:RecipientAddress><t:EmailAddress>elif@sirket.com</t:EmailAddress></t:RecipientAddress>
              <t:OutOfOffice><t:ReplyBody><t:Message>İzindeyim.</t:Message></t:ReplyBody></t:OutOfOffice></m:MailTips>
          </m:MailTipsResponseMessageType>
        </m:ResponseMessages></m:GetMailTipsResponse>"#;

    fn asked(server: &FakeEwsServer, op: &str) -> usize {
        server.operations().iter().filter(|o| *o == op).count()
    }

    #[test]
    fn reply_all_prefill_excludes_own_address_and_prefixes_subject() {
        let server = FakeEwsServer::new();
        let o = original(
            "Teklif",
            person(Some("Kaya, Ayşe"), "ayse@sirket.com"),
            vec![person(Some("Ben"), "BEN@sirket.com"), person(None, "veli@sirket.com")],
            vec![person(Some("Can"), "can@sirket.com")],
        );
        let vm = ComposeViewModel::new(session(&server), ComposeTarget::ReplyAll(o.clone()));
        let s = vm.state().snapshot();
        assert_eq!(s.to, "\"Kaya, Ayşe\" <ayse@sirket.com>; veli@sirket.com; ");
        assert_eq!(s.cc, "Can <can@sirket.com>; ");
        assert_eq!(s.subject, "YNT: Teklif");
        assert_eq!(parse(&s.to).0, ["ayse@sirket.com", "veli@sirket.com"]);

        let forward = ComposeViewModel::new(session(&server), ComposeTarget::Forward(MailDetail { subject: "FW: Teklif".into(), ..o }));
        assert_eq!(forward.state().read(|s| (s.subject.clone(), s.to.clone())), ("FW: Teklif".into(), String::new()));
    }

    #[test]
    fn replying_to_yourself_keeps_you_as_the_recipient() {
        let server = FakeEwsServer::new();
        let mine = original("Not", person(Some("Ben"), ME), vec![person(None, "ali@sirket.com")], vec![]);
        let reply = ComposeViewModel::new(session(&server), ComposeTarget::Reply(mine));
        assert_eq!(reply.state().read(|s| s.to.clone()), "Ben <ben@sirket.com>; ");

        let theirs = original("Not", person(None, "ali@sirket.com"), vec![person(None, "BEN@sirket.com")], vec![person(None, ME)]);
        let all = ComposeViewModel::new(session(&server), ComposeTarget::ReplyAll(theirs));
        assert_eq!(all.state().read(|s| (s.to.clone(), s.cc.clone())), ("ali@sirket.com; ".into(), String::new()));
    }

    #[test]
    fn forward_prefix_is_not_doubled() {
        let server = FakeEwsServer::new();
        for (subject, expected) in [("İLT: x", "İLT: x"), ("fw: x", "fw: x"), ("  x", "İLT: x"), ("YNT: x", "İLT: YNT: x")] {
            let o = original(subject, person(None, "ali@sirket.com"), vec![], vec![]);
            let vm = ComposeViewModel::new(session(&server), ComposeTarget::Forward(o));
            assert_eq!(vm.state().read(|s| s.subject.clone()), expected);
        }
        let o = original("re: x", person(None, "ali@sirket.com"), vec![], vec![]);
        let vm = ComposeViewModel::new(session(&server), ComposeTarget::Reply(o));
        assert_eq!(vm.state().read(|s| s.subject.clone()), "re: x");
    }

    #[test]
    fn new_message_starts_with_html_signature_or_converted_legacy_signature() {
        let server = FakeEwsServer::new();
        let html = ComposeViewModel::new(
            session_with(&server, UserPreferences { signature_html: "<b>Ali</b>".into(), ..UserPreferences::default() }),
            ComposeTarget::New,
        );
        assert_eq!(html.initial_html(), "<p><br></p><p><br></p><b>Ali</b>");
        assert!(!html.has_attachment_changes());

        let legacy = ComposeViewModel::new(
            session_with(&server, UserPreferences { signature: "Ali Veli\nBT".into(), ..UserPreferences::default() }),
            ComposeTarget::New,
        );
        assert!(legacy.initial_html().ends_with("Ali Veli<br>BT</div>"), "{}", legacy.initial_html());

        assert_eq!(ComposeViewModel::new(session(&server), ComposeTarget::New).initial_html(), "<p><br></p>");
    }

    #[test]
    fn the_window_title_follows_the_subject() {
        let server = FakeEwsServer::new();
        let o = original("Konu", person(None, "ali@sirket.com"), vec![], vec![]);
        let vm = ComposeViewModel::new(session(&server), ComposeTarget::Reply(o));
        vm.set_subject("Konu");
        assert_eq!(vm.state().read(ComposeState::window_title), "Yanıtla – Konu");
        vm.set_subject("  ");
        assert_eq!(vm.state().read(ComposeState::window_title), "Yanıtla");
        let new = ComposeViewModel::new(session(&server), ComposeTarget::New);
        assert_eq!(new.state().read(ComposeState::window_title), "Yeni ileti");
    }

    #[test]
    fn typed_recipients_subject_or_importance_count_as_changes_to_ask_about() {
        let server = FakeEwsServer::new();
        let vm = ComposeViewModel::new(session(&server), ComposeTarget::New);
        vm.set_to("ali@sirket.com");
        assert!(!vm.has_field_changes(), "before the window filled its fields there is nothing to compare with");

        vm.mark_fields_saved();
        assert!(!vm.has_field_changes());
        vm.set_to("Ali Veli <ali@sirket.com>");
        assert!(!vm.has_field_changes(), "the pill only got its name");
        vm.set_subject("Bütçe");
        assert!(vm.has_field_changes());
        vm.set_subject("");
        assert!(!vm.has_field_changes());
        vm.set_bcc("ayse@sirket.com");
        assert!(vm.has_field_changes());
        vm.set_bcc("");
        vm.set_high_importance(true);
        assert!(vm.has_field_changes());
    }

    #[test]
    fn the_attachment_area_shows_only_with_something_in_it() {
        let server = FakeEwsServer::new();
        let vm = ComposeViewModel::new(session(&server), ComposeTarget::New);
        assert!(!vm.state().read(ComposeState::shows_attachment_area));
        vm.add_attachment("Bütçe.xlsx", vec![1, 2, 3]);
        let s = vm.state().snapshot();
        assert!(s.shows_attachment_area());
        assert_eq!(s.attachments[0].name, "Bütçe.xlsx");
        assert_eq!(s.attachments_header(), "Ekler · toplam 3 B");
        assert!(vm.has_attachment_changes());
        vm.remove_attachment(0);
        assert!(!vm.state().read(ComposeState::shows_attachment_area));
    }

    #[test]
    fn a_reply_shows_the_area_to_offer_the_originals_files() {
        let server = FakeEwsServer::new();
        let o = MailDetail {
            attachments: vec![file("A1", "Bütçe.xlsx", None, 1200, false)],
            ..original("Bütçe", person(Some("Ali Veli"), "ali@sirket.com"), vec![person(Some("Ben"), ME)], vec![])
        };
        let vm = ComposeViewModel::new(session(&server), ComposeTarget::Reply(o));
        let s = vm.state().snapshot();
        assert!(s.can_add_original_attachments());
        assert!(s.shows_attachment_area());
    }

    #[test]
    fn cc_and_bcc_rows_show_when_chosen_or_filled() {
        let server = FakeEwsServer::new();
        let vm = ComposeViewModel::new(session(&server), ComposeTarget::New);
        let s = vm.state().snapshot();
        assert!(!s.show_cc && !s.show_bcc && s.offers_copies() && s.offers_both_copies());
        vm.show_cc();
        let s = vm.state().snapshot();
        assert!(!s.offers_both_copies() && s.offers_copies(), "Gizli is still offered");
        vm.show_bcc();
        assert!(!vm.state().read(ComposeState::offers_copies));

        let o = original("Konu", person(Some("Ali"), "ali@sirket.com"), vec![person(Some("Ben"), ME)], vec![person(Some("Ayşe"), "ayse@sirket.com")]);
        assert!(ComposeViewModel::new(session(&server), ComposeTarget::ReplyAll(o.clone())).state().read(|s| s.show_cc));
        assert!(!ComposeViewModel::new(session(&server), ComposeTarget::Reply(o)).state().read(|s| s.show_cc));

        let typed = ComposeViewModel::new(session(&server), ComposeTarget::New);
        typed.set_cc("ayse@sirket.com");
        assert!(typed.state().read(|s| s.show_cc));
        typed.set_cc("");
        assert!(typed.state().read(|s| s.show_cc), "it stays when emptied again");
    }

    #[test]
    fn editing_a_draft_prefills_fields_and_existing_attachments() {
        let server = FakeEwsServer::new();
        let draft = MailDetail {
            item_id: ItemId::new("D", Some("c".into())),
            subject: "Taslak konu".into(),
            from: None,
            to: vec![person(Some("Ali"), "ali@sirket.com")],
            cc: vec![],
            bcc: vec![person(None, "gizli@sirket.com")],
            sent: None,
            received: None,
            body: "<html><body><p>Merhaba</p><script>x()</script></body></html>".into(),
            is_html: true,
            is_read: true,
            importance: Importance::High,
            attachments: vec![file("A1", "rapor.xlsx", None, 2048, false), file("A2", "logo.png", Some("logo"), 10, true)],
            item_class: None,
        };
        let vm = ComposeViewModel::for_draft(session(&server), draft);
        let s = vm.state().snapshot();
        assert_eq!(s.to, "Ali <ali@sirket.com>; ");
        assert!(s.show_bcc && s.is_high_importance && s.is_editing_draft && !s.is_response);
        assert_eq!(vm.initial_html(), "<p>Merhaba</p>");
        assert_eq!(s.existing_attachments.len(), 1);
        assert_eq!(s.existing_attachments[0].name, "rapor.xlsx");
        assert!(s.window_title().starts_with("Taslak"));

        vm.remove_existing_attachment("A1");
        assert!(vm.has_attachment_changes());
        assert!(vm.state().read(|s| s.existing_attachments.is_empty()));
    }

    #[tokio::test]
    async fn shows_the_warnings_for_the_recipients() {
        let server = FakeEwsServer::new();
        server.on("GetMailTips", ONE_AWAY);
        let vm = ComposeViewModel::new(session(&server), ComposeTarget::New);
        vm.set_to("Elif Kaya <elif@sirket.com>; ali@");
        vm.refresh_mail_tips().await;
        let s = vm.state().snapshot();
        assert!(s.mail_tips_text().starts_with("Elif Kaya otomatik yanıt veriyor"), "{}", s.mail_tips_text());
        assert_eq!(s.recipient_marks.get("elif@sirket.com"), Some(&RecipientMark::Warning));
        let request = server.request("GetMailTips");
        assert_eq!(request.descendants().into_iter().filter(|d| d.local() == "Mailbox").count(), 1, "only complete addresses");
    }

    #[tokio::test]
    async fn the_same_recipients_are_not_asked_again() {
        let server = FakeEwsServer::new();
        server.on("GetMailTips", ONE_AWAY);
        let vm = ComposeViewModel::new(session(&server), ComposeTarget::New);
        vm.set_to("elif@sirket.com");
        vm.refresh_mail_tips().await;
        vm.set_to("ELIF@sirket.com; ");
        vm.refresh_mail_tips().await;
        assert_eq!(asked(&server, "GetMailTips"), 1);
    }

    #[tokio::test]
    async fn no_recipients_no_warnings_and_errors_stay_quiet() {
        let server = FakeEwsServer::new();
        server.on("GetMailTips", ONE_AWAY);
        let vm = ComposeViewModel::new(session(&server), ComposeTarget::New);
        vm.set_to("elif@sirket.com");
        vm.refresh_mail_tips().await;
        vm.set_to("");
        vm.refresh_mail_tips().await;
        assert!(vm.state().read(|s| s.mail_tips.is_empty()));

        let failing = FakeEwsServer::new(); // no answer for GetMailTips
        let vm = ComposeViewModel::new(session(&failing), ComposeTarget::New);
        vm.set_to("elif@sirket.com");
        vm.refresh_mail_tips().await;
        assert!(vm.state().read(|s| s.mail_tips.is_empty() && s.error_message.is_none()));
    }

    #[tokio::test(start_paused = true)]
    async fn typing_asks_for_warnings_once_it_pauses() {
        let server = FakeEwsServer::new();
        server.on("GetMailTips", ONE_AWAY);
        let vm = ComposeViewModel::new(session(&server), ComposeTarget::New);
        vm.set_to("elif@sirket.com"); // the window has not turned it on yet
        vm.set_check_recipients(true);
        vm.set_to("eli");
        tokio::time::sleep(Duration::from_millis(500)).await;
        vm.set_to("elif@sirket.com");
        tokio::time::sleep(Duration::from_millis(700)).await;
        assert_eq!(asked(&server, "GetMailTips"), 0, "still typing");
        tokio::time::sleep(Duration::from_millis(200)).await;
        for _ in 0..20 {
            tokio::task::yield_now().await;
        }
        assert_eq!(asked(&server, "GetMailTips"), 1);
        assert!(vm.state().read(|s| !s.mail_tips.is_empty()));
    }

    #[tokio::test]
    async fn a_reply_can_take_the_original_attachments_along() {
        let server = FakeEwsServer::new();
        server
            .on("GetAttachment", &ok_body("GetAttachment", r#"<m:Attachments><t:FileAttachment><t:AttachmentId Id="A1" /><t:Name>teklif.pdf</t:Name><t:ContentType>application/pdf</t:ContentType><t:Content>AQID</t:Content></t:FileAttachment></m:Attachments>"#))
            .on("GetAttachment", &ok_body("GetAttachment", r#"<m:Attachments><t:FileAttachment><t:AttachmentId Id="A2" /><t:Name>liste.xlsx</t:Name><t:Content>BAUG</t:Content></t:FileAttachment></m:Attachments>"#));
        let o = MailDetail {
            attachments: vec![
                AttachmentInfo { content_type: Some("application/pdf".into()), ..file("A1", "teklif.pdf", None, 3, false) },
                file("A2", "liste.xlsx", None, 3, false),
                AttachmentInfo { content_type: Some("image/png".into()), ..file("LOGO", "logo.png", Some("logo@x"), 3, true) },
            ],
            ..original("Teklif", person(Some("Ali"), "ali@sirket.com"), vec![], vec![])
        };
        let reply = ComposeViewModel::new(session(&server), ComposeTarget::Reply(o.clone()));
        let s = reply.state().snapshot();
        assert!(s.can_add_original_attachments());
        assert_eq!(s.add_original_attachments_text(), "Özgün iletinin eklerini ekle (2)", "inline pictures don't count");

        reply.add_original_attachments().await;
        let s = reply.state().snapshot();
        assert_eq!(s.attachments.iter().map(|a| a.name.as_str()).collect::<Vec<_>>(), ["teklif.pdf", "liste.xlsx"]);
        assert_eq!(s.attachments[0].content, [1, 2, 3]);
        assert!(!s.can_add_original_attachments());
        assert!(!ComposeViewModel::new(session(&server), ComposeTarget::Forward(o)).state().read(ComposeState::can_add_original_attachments));
    }

    #[test]
    fn a_picture_over_ten_megabytes_goes_as_a_file() {
        let server = FakeEwsServer::new();
        let vm = ComposeViewModel::new(session(&server), ComposeTarget::New);
        let limit = MAX_INLINE_PICTURE_BYTES as usize;
        match vm.picture("foto.png", vec![0; limit]) {
            Picture::Inline(uri) => assert!(uri.starts_with("data:image/png;base64,")),
            Picture::Attached => panic!("exactly ten megabytes goes in the text"),
        }
        assert!(vm.state().read(|s| s.attachments.is_empty()));
        assert_eq!(vm.picture("büyük.jpg", vec![0; limit + 1]), Picture::Attached);
        let s = vm.state().snapshot();
        assert_eq!(s.attachments.len(), 1);
        assert_eq!((s.attachments[0].name.as_str(), s.attachments[0].content_type.as_str()), ("büyük.jpg", "image/jpeg"));
        assert_eq!(s.attachments[0].content_id, None);
    }

    #[test]
    fn an_unreadable_file_is_reported_by_name() {
        let server = FakeEwsServer::new();
        let vm = ComposeViewModel::new(session(&server), ComposeTarget::New);
        let error = std::io::Error::from(std::io::ErrorKind::PermissionDenied);
        vm.attach_failed("/home/ben/gizli/rapor.pdf", &error);
        let s = vm.state().snapshot();
        let message = s.error_message.unwrap();
        assert!(message.starts_with("rapor.pdf eklenemedi: "), "{message}");
        assert!(!message.contains("/home"), "the name, not the path");
        assert!(s.attachments.is_empty());
    }
}
