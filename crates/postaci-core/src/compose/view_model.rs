//! A message being written (C# `ComposeViewModel`): its fields, attachments and recipient warnings. Saving and
//! sending are in the second half of this file.

use super::html::{
    data_uri, extract_head, extract_inline_images, guess_content_type, plain_text_to_html, replace_content_id, signature_html,
    wrap_composed_html, NewPicture, MAX_INLINE_PICTURE_BYTES, MAX_LOADED_IMAGE_BYTES,
};
use super::reminder;
use super::mail_tips;
use super::recipients::{self, format_recipient, RecipientMark};
use crate::diagnostics;
use crate::error_text::{describe, kind};
use crate::format::culture;
use crate::format::mail_format::{file_size, header_date, short_time};
use crate::format::recipients::{parse, parse_named};
use crate::message_html::{extract_body_html, references_content_id};
use crate::model::Model;
use crate::session::MailSession;
use crate::strings::{fmt, text, S};
use postaci_ews::model::{
    AttachmentInfo, ComposeMode, DeleteMode, Importance, ItemId, MailDetail, MailboxAddress, OutgoingAttachment,
    OutgoingMessage, RecipientMailTips,
};
use postaci_ews::{EwsClient, EwsError};
use super::reminder::AttachmentChoice;
use crate::mail::main::{Confirmation, ConfirmFn};
use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;
use tokio::sync::broadcast;
use tokio::task::AbortHandle;

const REPLY_PREFIXES: [&str; 4] = ["YNT:", "RE:", "AW:", "SV:"];
const FORWARD_PREFIXES: [&str; 5] = ["İLT:", "ILT:", "FW:", "FWD:", "WG:"];

/// Recipient warnings are asked for once typing has paused this long, so a half-typed address is not sent.
const MAIL_TIPS_DELAY: Duration = Duration::from_millis(800);

/// Reads the editor's current HTML; supplied by the window.
pub type BodyReaderFn = Arc<dyn Fn() -> Pin<Box<dyn Future<Output = String> + Send>> + Send + Sync>;

/// Asks whether to add the attachment the message mentions (the word found); supplied by the window.
pub type AskAttachmentFn = Arc<dyn Fn(String) -> Pin<Box<dyn Future<Output = AttachmentChoice> + Send>> + Send + Sync>;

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
    reference_id: Option<ItemId>,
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
    read_body: Option<BodyReaderFn>,
    ask_attachment: Option<AskAttachmentFn>,
    confirm: Option<ConfirmFn>,
    /// The draft was created only to show the quoted original; it is deleted if the window is discarded.
    is_auto_draft: bool,
    /// The window was discarded; a draft still being created is removed when it arrives.
    discarded: bool,
    /// <head> of the draft (the original's styles), put back around the editor's body when saving.
    body_head: Option<String>,
    /// Pictures shown in the editor as data: URIs, by content id; turned back into cid: when saving.
    inline_images: HashMap<String, String>,
    /// The draft's attachments behind inline_images, by content id; removed with their picture.
    inline_attachment_ids: HashMap<String, String>,
    /// Pictures added in the editor that go out with the message being saved.
    new_pictures: Vec<NewPicture>,
    /// A send is under way: from reading the body until the server answers.
    sending: bool,
    /// The send waits for the user's answer (no subject, a forgotten attachment).
    asking: bool,
    sent: bool,
    password_told: bool,
}

impl Work {
    /// The pictures just saved with the draft are now its attachments: the editor keeps showing them as data: URIs,
    /// which later saves turn back into the same cid: references instead of attaching them again.
    fn keep_new_pictures(&mut self) {
        for p in std::mem::take(&mut self.new_pictures) {
            if let Some(cid) = p.attachment.content_id {
                self.inline_images.insert(cid, p.data_uri);
            }
        }
    }

    /// Notes which of the draft's attachments the editor's pictures are; pictures whose attachment is gone are
    /// forgotten.
    fn remember_inline_attachments(&mut self, saved: &MailDetail) {
        self.inline_attachment_ids.clear();
        for a in saved.attachments.iter().filter(|a| !a.is_item_attachment) {
            let Some(cid) = a.content_id.as_deref().map(|c| c.trim_matches(|c| c == '<' || c == '>')).filter(|c| !c.is_empty()) else {
                continue;
            };
            if self.inline_images.contains_key(cid) {
                self.inline_attachment_ids.insert(cid.to_owned(), a.id.clone());
            }
        }
        let known = &self.inline_attachment_ids;
        self.inline_images.retain(|cid, _| known.contains_key(cid));
    }

    /// The editor's HTML with its pictures as cid: references: those already on the draft point to their
    /// attachment, new ones become inline attachments (`new_pictures`).
    fn outgoing_html(&mut self, mut html: String) -> String {
        for (cid, data) in &self.inline_images {
            html = html.replace(data.as_str(), &format!("cid:{cid}"));
        }
        self.new_pictures.clear();
        extract_inline_images(&html, &mut self.new_pictures)
    }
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
                reference_id: original.as_ref().map(|o| o.item_id.clone()),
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

    pub fn set_read_body(&self, f: BodyReaderFn) {
        self.work().read_body = Some(f);
    }

    pub fn set_ask_attachment(&self, f: AskAttachmentFn) {
        self.work().ask_attachment = Some(f);
    }

    /// Asks before sending without a subject.
    pub fn set_confirm(&self, f: ConfirmFn) {
        self.work().confirm = Some(f);
    }

    fn emit(&self, event: ComposeEvent) {
        let _ = self.inner.events.send(event);
    }

    /// Whether a send waits for the user's answer to one of its questions.
    pub fn is_asking(&self) -> bool {
        self.work().asking
    }

    /// Whether the message went (the window then closes).
    pub fn is_sent(&self) -> bool {
        self.work().sent
    }

    /// The window may close: nothing is being saved or sent. Closing then would leave the message half done. While
    /// the quoted original loads it may: [`discard`](Self::discard) waits for that draft and removes it.
    pub fn can_close(&self) -> bool {
        let saving = self.inner.state.read(|s| s.is_busy && !s.is_loading_original);
        !saving && !self.work().sending
    }

    /// Called once the editor is ready. A reply or forward is saved as a draft right away so Exchange adds the
    /// quoted original (and, for a forward, its attachments), which then appears in the editor; a draft being edited
    /// gets its inline pictures and styles. Failure leaves the window usable: Exchange then adds the original when
    /// sending.
    pub async fn prepare(&self) {
        let source = self.work().draft_source.take();
        if let Some(source) = source {
            let html = self.to_editor_html(&source).await;
            self.emit(ComposeEvent::BodyReplaced(html));
            return;
        }
        let mode = self.inner.state.read(|s| s.mode);
        if mode == ComposeMode::New || self.work().draft_id.is_some() {
            return;
        }
        let Some(message) = self.build_message(false).await else { return };
        self.inner.state.update(|s| s.is_loading_original = true);
        self.run(async {
            let id = self.client().save_draft(&message).await?;
            let discarded = {
                let mut work = self.work();
                work.draft_id = Some(id);
                work.is_auto_draft = true;
                work.keep_new_pictures();
                work.discarded
            };
            self.inner.state.update(|s| s.is_response = false);
            if discarded {
                self.delete_auto_draft().await;
                return Ok(());
            }
            if let Err(e) = self.reload_draft(true).await {
                // Without the body in the editor, sending would overwrite the quote: let Exchange add the original
                // at send time, as if no draft had been made.
                self.delete_auto_draft().await;
                self.work().draft_id = None;
                self.inner.state.update(|s| s.is_response = true);
                return Err(e);
            }
            Ok(())
        })
        .await;
        self.inner.state.update(|s| s.is_loading_original = false);
    }

    /// The window is closed without sending: a draft created only to show the original is removed. Not while a
    /// send or save is under way: that draft is the message going out. While the original loads, this returns once its
    /// draft has arrived and is gone, so the window that closes afterwards leaves nothing behind.
    pub async fn discard(&self) {
        if !self.can_close() {
            return;
        }
        self.work().discarded = true;
        let mut changes = self.inner.state.subscribe();
        while self.inner.state.read(|s| s.is_loading_original) {
            if changes.changed().await.is_err() {
                break;
            }
        }
        self.delete_auto_draft().await;
    }

    async fn delete_auto_draft(&self) {
        let id = {
            let mut work = self.work();
            if !work.is_auto_draft {
                return;
            }
            work.is_auto_draft = false;
            work.draft_id.clone()
        };
        if let Some(id) = id {
            // On failure it stays in Drafts; nothing is lost.
            let _ = self.client().delete_items(&[id], DeleteMode::SoftDelete).await;
        }
    }

    /// Sends the message, after asking about a missing subject and a forgotten attachment. A second send while the
    /// first is on its way (Ctrl+Enter right after the click) does nothing; a failed one can be tried again.
    pub async fn send(&self) {
        // As C#'s CanSubmit: nothing goes while the original loads or a save is on its way, or the draft would split.
        let busy = self.inner.state.read(|s| s.is_busy);
        {
            let mut work = self.work();
            if busy || work.sending || work.sent {
                return;
            }
            work.sending = true;
        }
        let sent = self.send_once().await;
        let mut work = self.work();
        work.sending = false;
        work.sent = sent;
        if sent {
            work.is_auto_draft = false; // it is the message that went
        }
    }

    async fn send_once(&self) -> bool {
        let Some(message) = self.build_message(true).await else { return false };
        let (confirm, ask) = {
            let work = self.work();
            (work.confirm.clone(), work.ask_attachment.clone())
        };
        if let Some(confirm) = confirm
            && self.inner.state.read(|s| s.subject.trim().is_empty())
        {
            let question = Confirmation {
                title: text(S::Compose_NoSubjectTitle).to_owned(),
                question: text(S::Compose_NoSubjectQuestion).to_owned(),
                confirm: text(S::Compose_SendAnyway).to_owned(),
            };
            self.work().asking = true;
            let yes = confirm(question).await;
            self.work().asking = false;
            if !yes {
                return false;
            }
        }
        let (remind, signature) = self.inner.session.preferences.read(|p| (p.attachment_reminder, signature_html(p)));
        if let Some(ask) = ask
            && remind
            && !self.inner.state.read(ComposeState::has_any_attachments)
            && let Some(word) = reminder::find(&message.subject, &message.html_body, &signature)
        {
            self.work().asking = true;
            let choice = ask(word).await;
            self.work().asking = false;
            match choice {
                AttachmentChoice::AddAttachment => {
                    self.emit(ComposeEvent::AttachRequested);
                    return false;
                }
                AttachmentChoice::Cancel => return false,
                AttachmentChoice::SendAnyway => {}
            }
        }
        let sent = self.run(self.client().send(&message)).await;
        if sent {
            self.emit(ComposeEvent::Sent);
        }
        sent
    }

    /// Saves the message to Drafts (the first time a new draft, then the same one). Whether it was saved.
    pub async fn save_draft(&self) -> bool {
        if self.inner.state.read(|s| s.is_busy) || self.work().sending {
            return false;
        }
        let Some(message) = self.build_message(false).await else { return false };
        let was_response = self.inner.state.read(|s| s.is_response);
        self.run(async {
            let id = self.client().save_draft(&message).await?;
            {
                let mut work = self.work();
                work.draft_id = Some(id);
                work.keep_new_pictures();
                work.is_auto_draft = false; // the user wants to keep it
            }
            self.inner.state.update(|s| s.is_response = false);
            self.reload_draft(was_response).await?;
            let at = short_time(culture(), self.inner.session.clock.now().naive_local());
            let saved = fmt(S::Compose_DraftSavedAt, &[&at]);
            self.inner.state.update(|s| s.info_message = Some(saved));
            self.mark_fields_saved();
            self.emit(ComposeEvent::DraftSaved);
            Ok(())
        })
        .await
    }

    /// Reloads what the server now holds: saved attachments (and, for a forward, the original's) and, when
    /// `replace_body`, the body including the quoted original.
    async fn reload_draft(&self, replace_body: bool) -> Result<(), EwsError> {
        let Some(id) = self.work().draft_id.clone() else { return Ok(()) };
        let saved = self.client().get_item(&id).await?;
        {
            let mut work = self.work();
            work.draft_id = Some(saved.item_id.clone());
            work.removed_attachment_ids.clear();
            work.remember_inline_attachments(&saved);
        }
        self.inner.state.update(|s| {
            s.attachments.clear();
            s.existing_attachments = saved.attachments.iter().filter(|a| !a.is_inline).cloned().collect();
        });
        self.update_mail_tips();
        if replace_body {
            let html = self.to_editor_html(&saved).await;
            self.emit(ComposeEvent::BodyReplaced(html));
        }
        Ok(())
    }

    /// The body of a saved draft for the editor, with its pictures loaded and its head kept aside.
    async fn to_editor_html(&self, saved: &MailDetail) -> String {
        if !saved.is_html {
            return plain_text_to_html(&saved.body);
        }
        self.work().body_head = extract_head(&saved.body);
        let mut html = extract_body_html(&saved.body);
        let mut loaded: u64 = 0;
        let pictures: Vec<&AttachmentInfo> = saved
            .attachments
            .iter()
            .filter(|a| !a.is_item_attachment && references_content_id(&html, a.content_id.as_deref()))
            .collect();
        for a in pictures {
            if loaded + a.size.max(0) as u64 > MAX_LOADED_IMAGE_BYTES {
                break;
            }
            // A picture that cannot be loaded stays a cid: reference: broken in the editor, intact in the message.
            let Ok(content) = self.client().get_attachment(a).await else { continue };
            loaded += content.content.len() as u64;
            let content_type = content.content_type.as_deref().or(a.content_type.as_deref()).unwrap_or("image/png");
            let data = data_uri(content_type, &content.content);
            let cid = a.content_id.clone().unwrap_or_default();
            html = replace_content_id(&html, &cid, &data);
            self.work().inline_images.insert(cid.trim_matches(|c| c == '<' || c == '>').to_owned(), data);
        }
        self.work().remember_inline_attachments(saved);
        html
    }

    /// The message as the fields and the editor hold it, or none (with the reason shown) when it cannot be built.
    async fn build_message(&self, require_recipients: bool) -> Option<OutgoingMessage> {
        let s = self.inner.state.update(|s| {
            s.error_message = None;
            s.info_message = None;
            s.clone()
        });
        let ((to, bad_to), (cc, bad_cc), (bcc, bad_bcc)) = (parse(&s.to), parse(&s.cc), parse(&s.bcc));
        let invalid: Vec<String> = bad_to.into_iter().chain(bad_cc).chain(bad_bcc).collect();
        if !invalid.is_empty() {
            let message = fmt(S::Compose_InvalidAddresses, &[&invalid.join(", ")]);
            self.inner.state.update(|s| s.error_message = Some(message));
            return None;
        }
        if require_recipients && to.is_empty() && cc.is_empty() && bcc.is_empty() {
            self.inner.state.update(|s| s.error_message = Some(text(S::Compose_RecipientRequired).to_owned()));
            return None;
        }

        let reader = self.work().read_body.clone();
        let html = match reader {
            Some(read) => read().await,
            None => self.inner.initial_html.clone(),
        };
        let (font, size) = self.inner.session.preferences.read(|p| (p.compose_font_family.clone(), p.compose_font_size));
        let mut work = self.work();
        let html = work.outgoing_html(html);
        // Pictures deleted in the editor take their attachment off the draft.
        let removed_pictures: Vec<String> = work
            .inline_attachment_ids
            .iter()
            .filter(|(cid, _)| !references_content_id(&html, Some(cid.as_str())))
            .map(|(_, id)| id.clone())
            .collect();
        let html_body = match (&work.draft_id, &work.body_head) {
            (None, _) => wrap_composed_html(&html, &font, size),
            (Some(_), None) => html,
            (Some(_), Some(head)) => format!("<html><head>{head}</head><body>{html}</body></html>"),
        };
        Some(OutgoingMessage {
            mode: s.mode,
            reference_item_id: self.inner.reference_id.clone(),
            existing_draft_id: work.draft_id.clone(),
            removed_attachment_ids: work.removed_attachment_ids.iter().cloned().chain(removed_pictures).collect(),
            to,
            cc,
            bcc,
            subject: s.subject.trim().to_owned(),
            html_body,
            importance: if s.is_high_importance { Importance::High } else { Importance::Normal },
            attachments: s.attachments.iter().cloned().chain(work.new_pictures.iter().map(|p| p.attachment.clone())).collect(),
        })
    }

    /// Runs a save or send: busy meanwhile, a failure shown. A refused password is also told to the main window,
    /// once; the client sends nothing more after it. Whether it worked.
    async fn run(&self, work: impl Future<Output = Result<(), EwsError>>) -> bool {
        self.inner.state.update(|s| s.is_busy = true);
        let result = work.await;
        let ok = result.is_ok();
        if let Err(e) = result {
            diagnostics::log("Compose", &kind(&e));
            let message = describe(&e);
            self.inner.state.update(|s| s.error_message = Some(message));
            if matches!(e, EwsError::PasswordRefused) && !std::mem::replace(&mut self.work().password_told, true) {
                self.emit(ComposeEvent::PasswordRefused);
            }
        }
        self.inner.state.update(|s| s.is_busy = false);
        ok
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

    /// The error bar's close button.
    pub fn dismiss_error(&self) {
        self.inner.state.update(|s| s.error_message = None);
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
                Err(e) => diagnostics::log("MailTips", &kind(&e)),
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

    /// A picture file from the desktop's picker: read off the event loop; one that cannot be read is said in the error
    /// bar by name, and nothing goes in.
    pub async fn picture_from_file(&self, path: &std::path::Path) -> Option<Picture> {
        let owned = path.to_owned();
        let read = tokio::task::spawn_blocking(move || std::fs::read(owned)).await.unwrap_or_else(|e| Err(std::io::Error::other(e)));
        match read {
            Ok(content) => Some(self.picture(file_name_of(&path.to_string_lossy()), content)),
            Err(error) => {
                self.attach_failed(&path.to_string_lossy(), &error);
                None
            }
        }
    }

    /// People for the name being typed last in a recipient field, from the directory; nothing for fewer than two
    /// letters, a typed address or when the server cannot answer.
    pub async fn suggest_recipients(&self, field_text: &str) -> Vec<MailboxAddress> {
        recipients::suggest(self.client(), field_text).await
    }

    /// The directory's name for a recipient typed as an address, or none: the pill then keeps the address.
    pub async fn find_name(&self, address: &str) -> Option<String> {
        recipients::find_name(self.client(), address).await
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

    const TWO_ALIS: &str = r#"<m:ResolveNamesResponse><m:ResponseMessages><m:ResolveNamesResponseMessage ResponseClass="Warning">
      <m:MessageText>Multiple results were found.</m:MessageText><m:ResponseCode>ErrorNameResolutionMultipleResults</m:ResponseCode>
      <m:ResolutionSet TotalItemsInView="2" IncludesLastItemInRange="true">
        <t:Resolution><t:Mailbox><t:Name>Ali Veli</t:Name><t:EmailAddress>ali@sirket.com</t:EmailAddress><t:RoutingType>SMTP</t:RoutingType></t:Mailbox></t:Resolution>
        <t:Resolution><t:Mailbox><t:Name>ali.can@sirket.com</t:Name><t:EmailAddress>ALI.CAN@sirket.com</t:EmailAddress><t:RoutingType>SMTP</t:RoutingType></t:Mailbox></t:Resolution>
      </m:ResolutionSet>
    </m:ResolveNamesResponseMessage></m:ResponseMessages></m:ResolveNamesResponse>"#;

    #[tokio::test]
    async fn suggestions_are_asked_for_the_last_name_typed_from_two_letters() {
        let server = FakeEwsServer::new();
        server.on("ResolveNames", TWO_ALIS);
        let compose = ComposeViewModel::new(session(&server), ComposeTarget::New);
        // One letter, or an address being typed: the directory is not asked.
        assert!(compose.suggest_recipients("Burak; a").await.is_empty());
        assert!(compose.suggest_recipients("ali@sir").await.is_empty());
        assert!(server.operations().iter().all(|o| o != "ResolveNames"));
        let found = compose.suggest_recipients("Burak <b@x.example>; al").await;
        assert_eq!(found.iter().map(|m| m.address.as_str()).collect::<Vec<_>>(), ["ali@sirket.com", "ALI.CAN@sirket.com"]);
        // The server failing: no suggestions, nothing shown.
        server.on("ResolveNames", &crate::mail::fixtures::no_person());
        assert!(compose.suggest_recipients("zz").await.is_empty());
    }

    #[tokio::test]
    async fn a_typed_address_takes_the_directory_name_but_never_its_own_address_as_a_name() {
        let server = FakeEwsServer::new();
        server.on("ResolveNames", TWO_ALIS).on("ResolveNames", TWO_ALIS).on("ResolveNames", &crate::mail::fixtures::no_person());
        let compose = ComposeViewModel::new(session(&server), ComposeTarget::New);
        assert_eq!(compose.find_name("ALI@sirket.com").await.as_deref(), Some("Ali Veli"));
        // Found, but its name is only an address: the pill keeps the address.
        assert_eq!(compose.find_name("ali.can@sirket.com").await, None);
        assert_eq!(compose.find_name("kimse@sirket.com").await, None);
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

    #[tokio::test]
    async fn an_unreadable_picture_file_is_reported_and_nothing_goes_in() {
        let server = FakeEwsServer::new();
        let vm = ComposeViewModel::new(session(&server), ComposeTarget::New);
        let missing = std::env::temp_dir().join("postaci-yok-boyle-bir-klasor").join("plan.png");
        assert_eq!(vm.picture_from_file(&missing).await, None);
        let s = vm.state().snapshot();
        assert!(s.error_message.unwrap().starts_with("plan.png eklenemedi: "));
        assert!(s.attachments.is_empty());

        let small = std::env::temp_dir().join(format!("postaci-resim-{}.png", std::process::id()));
        std::fs::write(&small, [1u8, 2, 3]).unwrap();
        let read = vm.picture_from_file(&small).await;
        std::fs::remove_file(&small).unwrap();
        assert!(matches!(read, Some(Picture::Inline(uri)) if uri.starts_with("data:image/png;base64,")));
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

/// Saving, sending and discarding (C# `FeatureTests`, `PersonAndForwardTests`, `AttachmentReminderSendTests`).
#[cfg(test)]
mod send_tests {
    use super::tests::{original, session, session_with};
    use super::*;
    use crate::compose::reminder::AttachmentChoice;
    use crate::mail::main::Confirmation;
    use crate::message_html::encode;
    use crate::preferences::UserPreferences;
    use chrono::{FixedOffset, TimeZone};
    use postaci_ews::fake::{ok_body, FakeEwsServer, FakeReply};
    use postaci_ews::xml::El;
    use std::time::Duration;

    fn item_id_response(op: &str, id: &str, change_key: &str) -> String {
        ok_body(op, &format!(r#"<m:Items><t:Message><t:ItemId Id="{id}" ChangeKey="{change_key}" /></t:Message></m:Items>"#))
    }

    fn draft_detail(id: &str, body: &str, attachments: &str) -> String {
        ok_body(
            "GetItem",
            &format!(
                r#"<m:Items><t:Message><t:ItemId Id="{id}" ChangeKey="ck9" /><t:Subject>Konu</t:Subject><t:Body BodyType="HTML">{}</t:Body><t:Attachments>{attachments}</t:Attachments><t:IsRead>true</t:IsRead></t:Message></m:Items>"#,
                encode(body)
            ),
        )
    }

    fn ops(server: &FakeEwsServer) -> Vec<String> {
        server.operations()
    }

    fn count(server: &FakeEwsServer, op: &str) -> usize {
        ops(server).iter().filter(|o| *o == op).count()
    }

    fn values(request: &El, local: &str) -> Vec<String> {
        request.descendants().into_iter().filter(|d| d.local() == local).map(|d| d.value()).collect()
    }

    fn body_of(request: &El) -> String {
        values(request, "Body").pop().unwrap_or_default()
    }

    fn requests(server: &FakeEwsServer, local: &str) -> Vec<El> {
        server.requests().into_iter().filter(|r| r.local() == local).collect()
    }

    fn reader(body: &Arc<Mutex<String>>) -> BodyReaderFn {
        let body = body.clone();
        Arc::new(move || {
            let html = body.lock().unwrap().clone();
            Box::pin(async move { html })
        })
    }

    /// The editor of the tests: what the view model put in it last, read back when it asks.
    struct Editor {
        events: Mutex<broadcast::Receiver<ComposeEvent>>,
        current: Mutex<String>,
        bodies: Mutex<Vec<String>>,
    }

    impl Editor {
        fn attach(vm: &ComposeViewModel) -> Arc<Editor> {
            let editor = Arc::new(Editor {
                events: Mutex::new(vm.events()),
                current: Mutex::new(vm.initial_html()),
                bodies: Mutex::new(Vec::new()),
            });
            let e = editor.clone();
            vm.set_read_body(Arc::new(move || {
                let html = e.html();
                Box::pin(async move { html })
            }));
            editor
        }

        fn sync(&self) {
            while let Ok(event) = self.events.lock().unwrap().try_recv() {
                if let ComposeEvent::BodyReplaced(html) = event {
                    *self.current.lock().unwrap() = html.clone();
                    self.bodies.lock().unwrap().push(html);
                }
            }
        }

        fn html(&self) -> String {
            self.sync();
            self.current.lock().unwrap().clone()
        }

        fn bodies(&self) -> Vec<String> {
            self.sync();
            self.bodies.lock().unwrap().clone()
        }
    }

    const ORIGINAL_HTML: &str = r#"<html><head><style>p.MsoNormal{margin:0}</style></head><body><p class="MsoNormal">Yeni metin</p><hr><p>Özgün ileti <img src="cid:logo@x"></p></body></html>"#;

    fn forward_draft() -> String {
        ok_body(
            "GetItem",
            &format!(
                r#"<m:Items><t:Message><t:ItemId Id="D1" ChangeKey="k3" /><t:Subject>İLT: Teklif</t:Subject><t:Body BodyType="HTML">{}</t:Body><t:Attachments><t:FileAttachment><t:AttachmentId Id="LOGO" /><t:Name>logo.png</t:Name><t:ContentType>image/png</t:ContentType><t:ContentId>logo@x</t:ContentId><t:Size>3</t:Size><t:IsInline>true</t:IsInline></t:FileAttachment><t:FileAttachment><t:AttachmentId Id="PDF" /><t:Name>teklif.pdf</t:Name><t:Size>1000</t:Size><t:IsInline>false</t:IsInline></t:FileAttachment></t:Attachments><t:IsRead>true</t:IsRead></t:Message></m:Items>"#,
                encode(ORIGINAL_HTML)
            ),
        )
    }

    const LOGO: &str = r#"<m:Attachments><t:FileAttachment><t:AttachmentId Id="LOGO" /><t:Name>logo.png</t:Name><t:ContentType>image/png</t:ContentType><t:Content>AQID</t:Content></t:FileAttachment></m:Attachments>"#;

    /// A forward of "Teklif" whose draft the server fills with the quoted original, its logo and a PDF.
    fn forward(after: &[(&str, String)]) -> (FakeEwsServer, ComposeViewModel, Arc<Editor>) {
        let server = FakeEwsServer::new();
        server
            .on("GetItem", &item_id_response("GetItem", "O", "o2"))
            .on("CreateItem", &item_id_response("CreateItem", "D1", "k1"))
            .on("UpdateItem", &item_id_response("UpdateItem", "D1", "k2"))
            .on("GetItem", &forward_draft())
            .on("GetAttachment", &ok_body("GetAttachment", LOGO));
        for (op, body) in after {
            server.on(op, body);
        }
        let o = MailDetail {
            body: "<p>Özgün ileti</p>".into(),
            ..original("Teklif", MailboxAddress { name: Some("Ali".into()), address: "ali@sirket.com".into() }, vec![], vec![])
        };
        let vm = ComposeViewModel::new(session(&server), ComposeTarget::Forward(o));
        let editor = Editor::attach(&vm);
        (server, vm, editor)
    }

    #[tokio::test]
    async fn compose_saves_once_then_updates_the_same_draft() {
        let server = FakeEwsServer::new();
        server
            .on("CreateItem", &item_id_response("CreateItem", "D1", "k1"))
            .on("GetItem", &draft_detail("D1", "<p>ilk</p>", ""))
            .on("UpdateItem", &item_id_response("UpdateItem", "D1", "k2"))
            .on("GetItem", &draft_detail("D1", "<p>ikinci</p>", ""));
        let vm = ComposeViewModel::new(session(&server), ComposeTarget::New);
        vm.set_to("a@sirket.com");
        let mut events = vm.events();
        let body = Arc::new(Mutex::new("<p>ilk</p>".to_owned()));
        vm.set_read_body(reader(&body));

        assert!(vm.save_draft().await);
        *body.lock().unwrap() = "<p>ikinci</p>".into();
        assert!(vm.save_draft().await);

        assert_eq!(vm.state().read(|s| s.error_message.clone()), None);
        assert_eq!((events.try_recv(), events.try_recv()), (Ok(ComposeEvent::DraftSaved), Ok(ComposeEvent::DraftSaved)));
        assert_eq!(ops(&server), ["CreateItem", "GetItem", "UpdateItem", "GetItem"]);
        assert!(body_of(&server.request("UpdateItem")).contains("<p>ikinci</p>"));
    }

    #[tokio::test]
    async fn saving_the_draft_makes_the_fields_unchanged_again() {
        let server = FakeEwsServer::new();
        server.on("CreateItem", &item_id_response("CreateItem", "D1", "k1")).on("GetItem", &draft_detail("D1", "<p>x</p>", ""));
        let vm = ComposeViewModel::new(session(&server), ComposeTarget::New);
        vm.set_read_body(reader(&Arc::new(Mutex::new("<p>x</p>".into()))));
        vm.mark_fields_saved();
        vm.set_to("ali@sirket.com");
        vm.set_subject("Bütçe");
        assert!(vm.has_field_changes());

        assert!(vm.save_draft().await);

        assert!(!vm.has_field_changes());
        assert!(vm.state().read(|s| s.info_message.clone()).unwrap().starts_with("Taslak kaydedildi · "));
    }

    #[tokio::test]
    async fn draft_saved_time_uses_the_session_clock() {
        let server = FakeEwsServer::new();
        server.on("CreateItem", &item_id_response("CreateItem", "D1", "k1")).on("GetItem", &draft_detail("D1", "<p>x</p>", ""));
        let session = session(&server);
        session.clock.set(FixedOffset::east_opt(3 * 3600).unwrap().with_ymd_and_hms(2026, 12, 13, 17, 52, 30).unwrap());
        let vm = ComposeViewModel::new(session, ComposeTarget::New);
        assert!(vm.save_draft().await);
        assert_eq!(vm.state().read(|s| s.info_message.clone()).as_deref(), Some("Taslak kaydedildi · 17:52"));
    }

    #[tokio::test]
    async fn saving_a_reply_loads_the_quoted_original_into_the_editor() {
        let attachment = r#"<t:FileAttachment><t:AttachmentId Id="A1" /><t:Name>ek.pdf</t:Name><t:Size>10</t:Size><t:IsInline>false</t:IsInline></t:FileAttachment>"#;
        let server = FakeEwsServer::new();
        server
            .on("GetItem", &item_id_response("GetItem", "O", "c2"))
            .on("CreateItem", &item_id_response("CreateItem", "D1", "k1"))
            .on("UpdateItem", &item_id_response("UpdateItem", "D1", "k2"))
            .on("CreateAttachment", &ok_body("CreateAttachment", r#"<m:Attachments><t:FileAttachment><t:AttachmentId Id="A1" RootItemId="D1" RootItemChangeKey="k3" /></t:FileAttachment></m:Attachments>"#))
            .on("GetItem", &draft_detail("D1", "<html><body><p>Teşekkürler</p><hr><p>Özgün ileti</p></body></html>", attachment));
        let o = original("Teklif", MailboxAddress { name: Some("Ali".into()), address: "ali@sirket.com".into() }, vec![], vec![]);
        let vm = ComposeViewModel::new(session(&server), ComposeTarget::Reply(o));
        let editor = Editor::attach(&vm);
        vm.add_attachment("ek.pdf", vec![1, 2, 3]);
        assert!(vm.state().read(|s| s.is_response));

        assert!(vm.save_draft().await);

        let s = vm.state().snapshot();
        assert_eq!(s.error_message, None);
        assert_eq!(editor.bodies(), ["<p>Teşekkürler</p><hr><p>Özgün ileti</p>"]);
        assert!(!s.is_response);
        assert!(s.attachments.is_empty());
        assert_eq!(s.existing_attachments.iter().map(|a| a.name.as_str()).collect::<Vec<_>>(), ["ek.pdf"]);
    }

    #[tokio::test]
    async fn a_picture_is_attached_once_and_removed_from_the_draft_with_its_image() {
        let server = FakeEwsServer::new();
        let cid = Arc::new(Mutex::new(String::new()));
        let saved = |cid: &Arc<Mutex<String>>, with_picture: bool| {
            let cid = cid.clone();
            move |_: &El| {
                let picture = if with_picture {
                    format!(r#"<t:FileAttachment><t:AttachmentId Id="P1" /><t:Name>image001.png</t:Name><t:ContentType>image/png</t:ContentType><t:ContentId>{}</t:ContentId><t:Size>3</t:Size><t:IsInline>true</t:IsInline></t:FileAttachment>"#, cid.lock().unwrap())
                } else {
                    String::new()
                };
                draft_detail("D1", "<p>x</p>", &picture)
            }
        };
        let seen = cid.clone();
        server
            .on("CreateItem", &item_id_response("CreateItem", "D1", "k1"))
            .on_fn("CreateAttachment", move |request| {
                *seen.lock().unwrap() = values(request, "ContentId").pop().unwrap();
                ok_body("CreateAttachment", r#"<m:Attachments><t:FileAttachment><t:AttachmentId Id="P1" RootItemId="D1" RootItemChangeKey="k2" /></t:FileAttachment></m:Attachments>"#)
            })
            .on_fn("GetItem", saved(&cid, true))
            .on("UpdateItem", &item_id_response("UpdateItem", "D1", "k3"))
            .on_fn("GetItem", saved(&cid, true))
            .on("UpdateItem", &item_id_response("UpdateItem", "D1", "k4"))
            .on("DeleteAttachment", &ok_body("DeleteAttachment", r#"<m:RootItemId RootItemId="D1" RootItemChangeKey="k5" />"#))
            .on("GetItem", &item_id_response("GetItem", "D1", "k5"))
            .on_fn("GetItem", saved(&cid, false));
        let vm = ComposeViewModel::new(session(&server), ComposeTarget::New);
        vm.set_to("a@sirket.com");
        let body = Arc::new(Mutex::new(r#"<p>Bak</p><img src="data:image/png;base64,AAEC">"#.to_owned()));
        vm.set_read_body(reader(&body));

        assert!(vm.save_draft().await);
        let attachment = server.request("CreateAttachment");
        assert_eq!(values(&attachment, "IsInline"), ["true"]);
        let cid = cid.lock().unwrap().clone();
        let created = body_of(&server.request("CreateItem"));
        assert!(created.contains(&format!("cid:{cid}")) && !created.contains("data:"), "{created}");

        // Saving again with the picture still in the editor refers to the same attachment.
        assert!(vm.save_draft().await);
        assert_eq!(count(&server, "CreateAttachment"), 1);
        assert!(body_of(&requests(&server, "UpdateItem")[0]).contains(&format!("cid:{cid}")));

        // Deleting the picture in the editor takes its attachment off the draft.
        *body.lock().unwrap() = "<p>Bak</p>".into();
        assert!(vm.save_draft().await);
        assert_eq!(vm.state().read(|s| s.error_message.clone()), None);
        let delete = server.request("DeleteAttachment");
        let ids: Vec<_> = delete.descendants().into_iter().filter(|d| d.local() == "AttachmentId").filter_map(|d| d.attr_value("Id")).map(str::to_owned).collect();
        assert_eq!(ids, ["P1"]);
    }

    #[tokio::test]
    async fn forward_loads_the_original_with_images_and_attachments_into_the_editor() {
        let (server, vm, editor) = forward(&[]);
        assert!(vm.state().read(|s| s.is_response));

        vm.prepare().await;

        assert_eq!(ops(&server), ["GetItem", "CreateItem", "UpdateItem", "GetItem", "GetAttachment"]);
        assert!(server.request("CreateItem").descendants().iter().any(|d| d.local() == "ForwardItem"));
        let s = vm.state().snapshot();
        assert!(!s.is_response, "the quote is in the editor now");
        let bodies = editor.bodies();
        assert_eq!(bodies.len(), 1);
        assert!(bodies[0].contains("Özgün ileti"));
        assert!(bodies[0].contains(r#"src="data:image/png;base64,AQID""#), "{}", bodies[0]);
        assert!(!bodies[0].contains("<style>"), "the head is kept aside");
        assert_eq!(s.existing_attachments.iter().map(|a| a.name.as_str()).collect::<Vec<_>>(), ["teklif.pdf"]);
        assert!(s.has_any_attachments() && s.attachments.is_empty());
        assert!(s.attachments_header().starts_with("Ekler · toplam"));
        assert!(!s.is_loading_original);
        assert_eq!((s.error_message, s.info_message), (None, None));
    }

    #[tokio::test]
    async fn sending_restores_cid_images_and_the_original_styles() {
        let (server, vm, _editor) = forward(&[
            ("UpdateItem", item_id_response("UpdateItem", "D1", "k4")),
            ("SendItem", ok_body("SendItem", "")),
        ]);
        vm.prepare().await;
        vm.set_to("ayse@sirket.com; ");
        let mut events = vm.events();

        vm.send().await;

        let body = body_of(requests(&server, "UpdateItem").last().unwrap());
        assert!(body.contains(r#"src="cid:logo@x""#) && !body.contains("data:image"), "{body}");
        assert!(body.starts_with("<html><head><style>p.MsoNormal{margin:0}</style></head><body>"), "{body}");
        assert_eq!(ops(&server).last().map(String::as_str), Some("SendItem"));
        assert_eq!(vm.state().read(|s| s.error_message.clone()), None);
        assert_eq!(events.try_recv(), Ok(ComposeEvent::Sent));
    }

    #[tokio::test]
    async fn discarding_removes_the_automatic_draft_but_a_saved_one_stays() {
        let (server, vm, _editor) = forward(&[("DeleteItem", ok_body("DeleteItem", ""))]);
        vm.prepare().await;
        vm.discard().await;
        let delete = server.request("DeleteItem");
        assert_eq!(delete.attr_value("DeleteType"), Some("SoftDelete"));
        let ids: Vec<_> = delete.descendants().into_iter().filter(|d| d.local() == "ItemId").filter_map(|d| d.attr_value("Id")).map(str::to_owned).collect();
        assert_eq!(ids, ["D1"]);

        let (server, vm, _editor) = forward(&[
            ("UpdateItem", item_id_response("UpdateItem", "D1", "k5")),
            ("GetItem", forward_draft()),
            ("GetAttachment", ok_body("GetAttachment", LOGO)),
        ]);
        vm.prepare().await;
        assert!(vm.save_draft().await);
        vm.discard().await;
        assert_eq!(count(&server, "DeleteItem"), 0);
    }

    /// The forward above, with the server taking five seconds to make the draft that brings the original.
    fn forward_with_a_slow_draft() -> (FakeEwsServer, ComposeViewModel, Arc<Editor>) {
        let server = FakeEwsServer::new();
        server.on("GetItem", &item_id_response("GetItem", "O", "o2"));
        let created = postaci_ews::fake::envelope(&item_id_response("CreateItem", "D1", "k1"));
        server.on_reply("CreateItem", FakeReply::After(Duration::from_secs(5), Box::new(FakeReply::Status(200, created))));
        server
            .on("UpdateItem", &item_id_response("UpdateItem", "D1", "k2"))
            .on("GetItem", &forward_draft())
            .on("GetAttachment", &ok_body("GetAttachment", LOGO))
            .on("DeleteItem", &ok_body("DeleteItem", ""));
        let o = MailDetail {
            body: "<p>Özgün ileti</p>".into(),
            ..original("Teklif", MailboxAddress { name: Some("Ali".into()), address: "ali@sirket.com".into() }, vec![], vec![])
        };
        let vm = ComposeViewModel::new(session(&server), ComposeTarget::Forward(o));
        let editor = Editor::attach(&vm);
        (server, vm, editor)
    }

    async fn while_the_original_loads(vm: &ComposeViewModel) -> tokio::task::JoinHandle<()> {
        let preparing = tokio::spawn({
            let vm = vm.clone();
            async move { vm.prepare().await }
        });
        while !vm.state().read(|s| s.is_loading_original) {
            tokio::task::yield_now().await;
        }
        preparing
    }

    #[tokio::test(start_paused = true)]
    async fn sending_or_saving_while_the_original_loads_does_nothing() {
        let (server, vm, _editor) = forward_with_a_slow_draft();
        vm.set_to("ayse@sirket.com");
        let preparing = while_the_original_loads(&vm).await;
        vm.send().await;
        assert!(!vm.save_draft().await);
        preparing.await.unwrap();
        assert_eq!(count(&server, "CreateItem"), 1, "only the draft that brings the original");
        assert_eq!(count(&server, "SendItem"), 0);
    }

    #[tokio::test(start_paused = true)]
    async fn closing_while_the_original_loads_removes_its_draft_once_it_arrives() {
        let (server, vm, _editor) = forward_with_a_slow_draft();
        let preparing = while_the_original_loads(&vm).await;
        assert!(vm.can_close(), "only a save or send holds the window");
        vm.discard().await;
        assert_eq!(count(&server, "DeleteItem"), 1, "the window closes after the draft is gone");
        preparing.await.unwrap();
        assert_eq!(count(&server, "DeleteItem"), 1);
    }

    #[tokio::test(start_paused = true)]
    async fn closing_while_a_send_is_under_way_is_refused_and_keeps_the_draft() {
        let (server, vm, _editor) = forward(&[("UpdateItem", item_id_response("UpdateItem", "D1", "k4"))]);
        server.on_reply("SendItem", FakeReply::After(Duration::from_secs(5), Box::new(FakeReply::Status(200, postaci_ews::fake::envelope(&ok_body("SendItem", ""))))));
        vm.prepare().await;
        vm.set_to("ayse@sirket.com");
        assert!(vm.can_close());
        let mut events = vm.events();

        let sending = tokio::spawn({
            let vm = vm.clone();
            async move { vm.send().await }
        });
        while count(&server, "SendItem") == 0 {
            tokio::task::yield_now().await;
        }
        assert!(!vm.can_close());
        vm.discard().await; // closing anyway (the window refuses, but whatever asks)
        assert_eq!(count(&server, "DeleteItem"), 0, "the draft being sent is not deleted");

        sending.await.unwrap();
        assert_eq!(events.try_recv(), Ok(ComposeEvent::Sent));
        vm.discard().await;
        assert_eq!(count(&server, "DeleteItem"), 0, "the sent message's draft is gone already");
    }

    #[tokio::test]
    async fn a_second_send_while_the_first_is_preparing_is_ignored() {
        let server = FakeEwsServer::new();
        server.on("CreateItem", &ok_body("CreateItem", ""));
        let vm = ComposeViewModel::new(session(&server), ComposeTarget::New);
        vm.set_to("ayse@sirket.com; ");
        vm.set_subject("Merhaba");
        let gate = Arc::new(tokio::sync::Notify::new());
        let g = gate.clone();
        vm.set_read_body(Arc::new(move || {
            let g = g.clone();
            Box::pin(async move {
                g.notified().await;
                "<p>Merhaba</p>".to_owned()
            })
        }));
        let mut events = vm.events();

        tokio::join!(vm.send(), vm.send(), async { gate.notify_one() }); // e.g. Ctrl+Enter right after the click

        assert_eq!(count(&server, "CreateItem"), 1);
        assert_eq!(events.try_recv(), Ok(ComposeEvent::Sent));
        assert!(events.try_recv().is_err());
    }

    #[tokio::test]
    async fn a_new_message_without_attachments_goes_in_one_request() {
        let server = FakeEwsServer::new();
        server.on("CreateItem", &ok_body("CreateItem", ""));
        let vm = ComposeViewModel::new(session(&server), ComposeTarget::New);
        vm.set_to("ayse@sirket.com");
        vm.set_subject("Merhaba");
        vm.send().await;
        assert_eq!(ops(&server), ["CreateItem"]);
        assert_eq!(server.request("CreateItem").attr_value("MessageDisposition"), Some("SendAndSaveCopy"));
    }

    #[tokio::test]
    async fn new_messages_are_wrapped_in_the_compose_font() {
        let server = FakeEwsServer::new();
        server.on("CreateItem", &ok_body("CreateItem", ""));
        let preferences = UserPreferences { compose_font_family: "Calibri".into(), compose_font_size: 12, ..UserPreferences::default() };
        let vm = ComposeViewModel::new(session_with(&server, preferences), ComposeTarget::New);
        vm.set_to("a@sirket.com");
        vm.set_subject("s");
        vm.set_read_body(reader(&Arc::new(Mutex::new("<p>merhaba</p>".into()))));
        vm.send().await;
        assert_eq!(vm.state().read(|s| s.error_message.clone()), None);
        assert_eq!(
            body_of(&server.request("CreateItem")),
            "<div style=\"font-family:'Calibri','Segoe UI',Calibri,Arial,sans-serif;font-size:12pt\"><p>merhaba</p></div>"
        );
    }

    #[tokio::test]
    async fn a_failed_send_can_be_tried_again() {
        let server = FakeEwsServer::new();
        server.on_reply("CreateItem", FakeReply::Status(500, "kapalı".into())).on("CreateItem", &ok_body("CreateItem", ""));
        let vm = ComposeViewModel::new(session(&server), ComposeTarget::New);
        vm.set_to("ayse@sirket.com");
        vm.set_subject("Merhaba");
        let mut events = vm.events();
        vm.send().await;
        assert!(vm.state().read(|s| s.error_message.is_some() && !s.is_busy));
        assert!(events.try_recv().is_err());
        assert!(vm.can_close());
        vm.send().await;
        assert_eq!(count(&server, "CreateItem"), 2);
        assert_eq!(events.try_recv(), Ok(ComposeEvent::Sent));
    }

    #[tokio::test]
    async fn a_refused_password_is_told_once_and_not_tried_again() {
        let server = FakeEwsServer::new();
        server.on_reply("CreateItem", FakeReply::Status(401, String::new()));
        let vm = ComposeViewModel::new(session(&server), ComposeTarget::New);
        vm.set_to("ayse@sirket.com");
        vm.set_subject("Merhaba");
        let mut events = vm.events();
        vm.send().await;
        vm.send().await;
        assert_eq!(events.try_recv(), Ok(ComposeEvent::PasswordRefused));
        assert!(events.try_recv().is_err());
        assert_eq!(count(&server, "CreateItem"), 1, "nothing more goes to the server");
        assert!(vm.state().read(|s| s.error_message.is_some()));
    }

    #[tokio::test]
    async fn missing_or_invalid_recipients_are_said_before_anything_is_sent() {
        let server = FakeEwsServer::new();
        let vm = ComposeViewModel::new(session(&server), ComposeTarget::New);
        vm.send().await;
        assert_eq!(vm.state().read(|s| s.error_message.clone()).as_deref(), Some(text(S::Compose_RecipientRequired)));
        vm.set_to("ayse; ali@x.com");
        vm.send().await;
        assert!(vm.state().read(|s| s.error_message.clone()).unwrap().contains("ayse"));
        assert!(ops(&server).is_empty());
    }

    #[tokio::test]
    async fn the_send_says_while_it_waits_for_an_answer() {
        // Closing every window waits for a send; one waiting for the user's answer is brought forward instead.
        let server = FakeEwsServer::new();
        server.on("CreateItem", &ok_body("CreateItem", ""));
        let vm = ComposeViewModel::new(session(&server), ComposeTarget::New);
        vm.set_to("ayse@sirket.com");
        let seen = Arc::new(Mutex::new(Vec::new()));
        let (s, v) = (seen.clone(), vm.clone());
        vm.set_confirm(Arc::new(move |_| {
            s.lock().unwrap().push(v.is_asking());
            Box::pin(async { true })
        }));
        assert!(!vm.is_asking());
        vm.send().await;
        assert_eq!(*seen.lock().unwrap(), [true]);
        assert!(!vm.is_asking() && vm.is_sent());
    }

    #[tokio::test]
    async fn sending_without_a_subject_asks_first() {
        let server = FakeEwsServer::new();
        server.on("CreateItem", &ok_body("CreateItem", ""));
        let vm = ComposeViewModel::new(session(&server), ComposeTarget::New);
        vm.set_to("ayse@sirket.com");
        let asked = Arc::new(Mutex::new(Vec::<Confirmation>::new()));
        let answer = Arc::new(Mutex::new(false));
        let (a, yes) = (asked.clone(), answer.clone());
        vm.set_confirm(Arc::new(move |c| {
            a.lock().unwrap().push(c);
            let yes = *yes.lock().unwrap();
            Box::pin(async move { yes })
        }));
        vm.send().await;
        assert!(ops(&server).is_empty());
        assert_eq!(asked.lock().unwrap()[0].confirm, text(S::Compose_SendAnyway));
        *answer.lock().unwrap() = true;
        vm.send().await;
        assert_eq!(count(&server, "CreateItem"), 1);
    }

    fn reminded(body: &str, reminder: bool) -> (FakeEwsServer, ComposeViewModel, Arc<Mutex<Vec<String>>>) {
        let server = FakeEwsServer::new();
        server.on("CreateItem", &ok_body("CreateItem", ""));
        let preferences = UserPreferences { attachment_reminder: reminder, ..UserPreferences::default() };
        let vm = ComposeViewModel::new(session_with(&server, preferences), ComposeTarget::New);
        vm.set_to("a@sirket.com");
        vm.set_subject("Fiyatlar");
        vm.set_read_body(reader(&Arc::new(Mutex::new(body.to_owned()))));
        let asked = Arc::new(Mutex::new(Vec::new()));
        let a = asked.clone();
        vm.set_ask_attachment(Arc::new(move |word| {
            a.lock().unwrap().push(word);
            Box::pin(async { AttachmentChoice::Cancel })
        }));
        (server, vm, asked)
    }

    fn answer(vm: &ComposeViewModel, choice: AttachmentChoice) {
        vm.set_ask_attachment(Arc::new(move |_| Box::pin(async move { choice })));
    }

    #[tokio::test]
    async fn cancel_keeps_the_message() {
        let (server, vm, asked) = reminded("<p>Fiyat listesi ekte.</p>", true);
        vm.send().await;
        assert_eq!(*asked.lock().unwrap(), ["ekte"]);
        assert_eq!(count(&server, "CreateItem"), 0);
    }

    #[tokio::test]
    async fn add_attachment_asks_the_window_and_does_not_send() {
        let (server, vm, _) = reminded("<p>Fiyat listesi ekte.</p>", true);
        answer(&vm, AttachmentChoice::AddAttachment);
        let mut events = vm.events();
        vm.send().await;
        assert_eq!(events.try_recv(), Ok(ComposeEvent::AttachRequested));
        assert_eq!(count(&server, "CreateItem"), 0);
    }

    #[tokio::test]
    async fn send_anyway_sends() {
        let (server, vm, _) = reminded("<p>Fiyat listesi ekte.</p>", true);
        answer(&vm, AttachmentChoice::SendAnyway);
        vm.send().await;
        assert_eq!(count(&server, "CreateItem"), 1);
    }

    #[tokio::test]
    async fn not_asked_with_an_attachment_or_when_turned_off() {
        let (server, vm, asked) = reminded("<p>Fiyat listesi ekte.</p>", true);
        server.on("CreateAttachment", &ok_body("CreateAttachment", ""));
        vm.add_attachment("fiyat.pdf", vec![1, 2, 3]);
        vm.send().await;
        assert!(asked.lock().unwrap().is_empty());
        assert_eq!(count(&server, "CreateItem"), 1);

        let (off_server, off, off_asked) = reminded("<p>Fiyat listesi ekte.</p>", false);
        off.send().await;
        assert!(off_asked.lock().unwrap().is_empty());
        assert_eq!(count(&off_server, "CreateItem"), 1);
    }

    #[tokio::test]
    async fn a_shown_error_can_be_put_away() {
        let server = FakeEwsServer::new();
        let compose = ComposeViewModel::new(session(&server), ComposeTarget::New);
        compose.send().await;
        assert!(compose.state().read(|s| s.error_message.is_some()));
        compose.dismiss_error();
        assert_eq!(compose.state().read(|s| s.error_message.clone()), None);
    }
}
