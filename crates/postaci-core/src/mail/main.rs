//! The mail page (C# `MainViewModel`): its folders, its list, what is selected and what the reading pane shows.

use crate::calendar::band::{self, is_meeting_message, MeetingBand, MeetingReply};
use crate::compose::view_model::{ComposeEvent, ComposeTarget, ComposeViewModel};
use crate::diagnostics;
use crate::error_text::{describe, kind};
use crate::format::culture;
use crate::format::mail_format::{day_month, short_time};
use crate::mail::cache::Entry;
use crate::mail::cache::ReadingCache;
use crate::mail::folders::{flatten_tree, is_inside, FolderViewModel};
use crate::mail::items::{AttachmentViewModel, MessageDetailViewModel, MessageItemViewModel, ResultFolder};
use crate::mail::search::{self, MergedSearch, SearchScope};
use crate::mail::list::{MailFilter, MailFilters, MailState};
use crate::model::Model;
use crate::preferences::MarkAsReadMode;
use crate::session::MailSession;
use crate::strings::{count, fmt, text, S};
use postaci_ews::model::{WellKnownFolder, AttachmentContent, ConversationSummary, ItemId, MailDetail, MailSummary, MailboxAddress, ThreadMessage, Time};
use postaci_ews::{EwsClient, EwsError};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, MutexGuard};
use std::pin::Pin;
use std::time::Duration;
use tokio::sync::{broadcast, watch};
use tokio::task::{AbortHandle, JoinHandle};

/// Rows asked for at a time.
const PAGE_SIZE: i32 = 50;
/// Stand-in rows shown at most under a conversation whose messages are on their way.
const MAX_PLACEHOLDERS: i32 = 5;
/// Conversations whose messages are kept; when full, the quarter used longest ago makes room.
const KNOWN_THREADS_KEPT: usize = 500;

/// What is done to the selection: deleting, moving, undoing, the folder menu.
#[path = "actions.rs"]
mod actions;

/// A lost connection, the check for new mail, a refused password.
#[path = "connection.rs"]
mod connection;

/// What a new mail notification's buttons and click do.
#[path = "from_notification.rs"]
mod from_notification;

/// What a person card shows and opens here.
#[path = "from_person.rs"]
mod from_person;

/// A question asked before what cannot be undone ("Kalıcı olarak sil"): its title, the question, and the words on
/// the button that goes ahead.
#[derive(Debug, Clone, PartialEq)]
pub struct Confirmation {
    pub title: String,
    pub question: String,
    pub confirm: String,
}

/// Asks the user and answers yes (go ahead) or no.
pub type ConfirmFn = Arc<dyn Fn(Confirmation) -> Pin<Box<dyn std::future::Future<Output = bool> + Send>> + Send + Sync>;

/// What the mail page tells the rest of the app (C# events).
#[derive(Debug, Clone, PartialEq)]
pub enum MailEvent {
    /// Item ids of messages that are read now, marked here: their new-mail notifications can go.
    MessagesRead(Vec<String>),
    /// Unread mail new in the inbox since the last check (for a notification).
    NewMailArrived(Vec<MailSummary>),
    /// The server refused the password while signed in: nothing more is sent; the app asks for it again. Sent once.
    PasswordRefused,
    /// "Takvimde göster" on a meeting message: the calendar opens on the meeting's calendar item (none: its day).
    ShowInCalendar { item_id: String, start: Time },
}

/// The mail page. Cloning shares it; its work runs on the tokio runtime and lands in [`MailState`].
#[derive(Clone)]
pub struct MainViewModel {
    inner: Arc<Inner>,
}

struct Inner {
    session: Arc<MailSession>,
    state: Model<MailState>,
    events: broadcast::Sender<MailEvent>,
    work: Mutex<Work>,
    confirm: Mutex<Option<ConfirmFn>>,
}

/// What the page keeps for itself: the work in flight (newest wins) and what it has read.
#[derive(Default)]
struct Work {
    list_gen: u64,
    list_task: Option<AbortHandle>,
    next_offset: i32,
    detail_gen: u64,
    detail_task: Option<AbortHandle>,
    mark_delay: Option<AbortHandle>,
    read_ahead: Vec<AbortHandle>,
    /// Messages read lately, shown again without asking the server.
    reading: ReadingCache,
    /// Messages being read ahead, by reading key: opening one waits for that answer instead of asking again.
    reading_coming: HashMap<String, (u64, watch::Receiver<bool>)>,
    /// Conversations' messages as last listed here, by folder and conversation.
    threads: HashMap<String, KnownThread>,
    thread_use: u64,
    /// Conversations whose messages are on their way in the background.
    threads_coming: HashMap<String, (u64, watch::Receiver<bool>)>,
    coming_id: u64,
    /// The search in all folders being shown, for its next page.
    merged: Option<MergedSearch>,
    /// The last move or delete while Undo is offered, and the timer that ends the offer.
    undo: Option<(u64, actions::LastMove)>,
    undo_close: Option<AbortHandle>,
    /// The inbox's mail as last seen, to tell new mail from what was there; none before the first look.
    known_inbox_ids: Option<HashSet<String>>,
    polling: bool,
    poll_again: bool,
    /// A meeting band command (an answer, taking a meeting off the calendar) is under way.
    answering_meeting: bool,
    /// A check found the list loading: it runs again once the list is there.
    poll_after_load: bool,
    check_error: Option<String>,
    password_told: bool,
    /// An inbox message to show once the folders are loaded (the app was started from its notification).
    open_when_loaded: Option<String>,
}

struct KnownThread {
    /// The conversation's newest delivery then: something newer means the messages are asked for again.
    last_delivery: Time,
    messages: Vec<ThreadMessage>,
    used: u64,
}

/// What the reading pane shows for a row, as kept: a single message by its id and change key (a change on the
/// server gives it a new one), a conversation by its newest delivery (a new message arrived). None for stand-ins and
/// meeting messages.
fn reading_key(row: &MessageItemViewModel, folder: Option<&str>) -> Option<String> {
    if row.is_placeholder || is_meeting_message(&row.summary.item_class) {
        return None;
    }
    Some(match &row.conversation {
        Some(c) if row.message_count > 1 => {
            format!("c|{}|{}|{}", folder.unwrap_or(""), c.conversation_id, c.last_delivery.timestamp_micros())
        }
        _ => format!("m|{}|{}", row.id.id, row.id.change_key.as_deref().unwrap_or("")),
    })
}

fn thread_key(folder: Option<&str>, c: &ConversationSummary) -> String {
    format!("{}|{}", folder.unwrap_or(""), c.conversation_id)
}

/// "12 ileti" under the list; nothing when it is empty (the empty state says so).
fn list_count(total: i32, one: S, other: S) -> String {
    if total == 0 { String::new() } else { count(i64::from(total), one, other) }
}

/// Waits until work on its way is done (or gone).
async fn wait_done(coming: Option<watch::Receiver<bool>>) {
    if let Some(mut rx) = coming {
        let _ = rx.wait_for(|done| *done).await;
    }
}

impl MainViewModel {
    pub fn new(session: Arc<MailSession>) -> MainViewModel {
        let (conversation_view, search_all_folders) = session.preferences.read(|p| (p.conversation_view, p.search_all_folders));
        let state = MailState { account_email: session.account.email.clone(), is_conversation_view: conversation_view, search_all_folders,
            search_all_folders_chosen: search_all_folders, ..MailState::default() };
        MainViewModel {
            inner: Arc::new(Inner {
                session,
                state: Model::new(state),
                events: broadcast::channel(16).0,
                work: Mutex::new(Work::default()),
                confirm: Mutex::new(None),
            }),
        }
    }

    pub fn state(&self) -> &Model<MailState> {
        &self.inner.state
    }

    pub fn events(&self) -> broadcast::Receiver<MailEvent> {
        self.inner.events.subscribe()
    }

    pub fn session(&self) -> &Arc<MailSession> {
        &self.inner.session
    }

    fn client(&self) -> &EwsClient {
        &self.inner.session.client
    }

    fn work(&self) -> MutexGuard<'_, Work> {
        self.inner.work.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn folder_id(&self) -> Option<String> {
        self.inner.state.read(|s| s.selected_folder.clone())
    }

    /// A load failed: a lost connection shows as `is_offline`, a refused password as what to do about it, anything
    /// else as an error.
    fn show_load_error(&self, e: &EwsError, message: Option<String>) {
        match e {
            EwsError::Unreachable(_) => self.went_offline(),
            EwsError::PasswordRefused => self.password_refused(),
            _ => self.inner.state.update(|s| s.error_message = Some(message.unwrap_or_else(|| describe(e)))),
        }
    }

    /// Loads the folders and opens the inbox (or the first folder).
    pub async fn initialize(&self) {
        let me = self.clone();
        tokio::spawn(async move { me.load_account_name().await });
        self.load_folders().await;
        let first = self.inner.state.read(|s| match s.selected() {
            Some(_) => None,
            None => s.inbox().or(s.folders.first()).map(|f| f.id.clone()),
        });
        if let Some(id) = first {
            self.select_folder(&id);
        }
        let open = self.work().open_when_loaded.take();
        if let Some(id) = open {
            self.open_inbox_message(&id).await;
        }
    }

    /// The account's name in the company directory, over the folders; the address stands alone without it.
    async fn load_account_name(&self) {
        let email = self.inner.session.account.email.clone();
        match self.client().get_directory_person(&email).await {
            Ok(person) => {
                let name = person.map(|p| p.display_name.trim().to_owned()).filter(|n| !n.is_empty() && !n.eq_ignore_ascii_case(&email));
                self.inner.state.update(|s| s.account_name = name);
            }
            Err(e) => diagnostics::log("Reading the account's name", &kind(&e)),
        }
    }

    async fn load_folders(&self) {
        match self.client().get_folder_tree().await {
            Ok(tree) => {
                let collapsed: HashSet<String> = self.inner.session.preferences.read(|p| p.collapsed_folders.iter().cloned().collect());
                let list = flatten_tree(&tree, &collapsed);
                let gone = self.inner.state.update(|s| {
                    s.folders = list;
                    s.is_offline = false;
                    let gone = s.selected_folder.as_ref().is_some_and(|id| s.folder(id).is_none());
                    if gone {
                        s.selected_folder = None;
                    }
                    gone
                });
                if gone {
                    self.reload_list();
                }
            }
            Err(e) => self.show_load_error(&e, Some(fmt(S::Mail_FoldersLoadFailed, &[&describe(&e)]))),
        }
    }

    /// Opens a folder: its folders around it open, the search ends, its list loads.
    pub fn select_folder(&self, id: &str) {
        let ancestors = self.inner.state.read(|s| {
            let mut chain = Vec::new();
            let mut parent = s.folder(id).and_then(|f| f.parent_id.clone());
            while let Some(p) = parent {
                parent = s.folder(&p).and_then(|f| f.parent_id.clone());
                chain.push(p);
            }
            (s.folder(id).is_some() && s.selected_folder.as_deref() != Some(id)).then_some(chain)
        });
        let Some(ancestors) = ancestors else { return };
        // A folder opened from elsewhere inside a closed one: its folders open.
        for a in ancestors {
            self.set_folder_expanded(&a, true);
        }
        self.inner.state.update(|s| {
            s.selected_folder = Some(id.to_owned());
            s.reset_search();
        });
        self.reload_list();
    }

    /// Shows or hides a folder's subfolders.
    pub fn toggle_folder(&self, id: &str) {
        if let Some(expanded) = self.inner.state.read(|s| s.folder(id).map(|f| f.is_expanded)) {
            self.set_folder_expanded(id, !expanded);
        }
    }

    /// Shows or hides a folder's subfolders, and remembers it. Closing the folder that holds the open one opens it
    /// instead, as in a file manager.
    pub fn set_folder_expanded(&self, id: &str, expanded: bool) {
        let holds_open = self.inner.state.update(|s| {
            let at = s.folders.iter().position(|f| f.id == id)?;
            if !s.folders[at].has_children || s.folders[at].is_expanded == expanded {
                return None;
            }
            s.folders[at].is_expanded = expanded;
            let open = s.selected_folder.as_ref().and_then(|sel| s.folders.iter().position(|f| &f.id == sel));
            Some(open.is_some_and(|o| is_inside(&s.folders, o, at)))
        });
        let Some(holds_open) = holds_open else { return };
        self.inner.session.preferences.update(|p| {
            p.collapsed_folders.retain(|c| c != id);
            if !expanded {
                p.collapsed_folders.push(id.to_owned());
            }
        });
        if !expanded && holds_open {
            self.select_folder(id);
        }
    }

    /// A new message.
    pub fn new_mail(&self) -> ComposeViewModel {
        self.request_compose(ComposeViewModel::new(self.inner.session.clone(), ComposeTarget::New))
    }

    /// A new message to `person`, with `files` attached (E-posta and Dosya gönder on a person card or a contact).
    pub fn new_mail_to(&self, person: &MailboxAddress, files: Vec<(String, Vec<u8>)>) -> ComposeViewModel {
        let compose = ComposeViewModel::new(self.inner.session.clone(), ComposeTarget::New);
        compose.set_to(&format!("{}; ", crate::compose::recipients::format_recipient(person)));
        for (name, content) in files {
            compose.add_attachment(&name, content);
        }
        self.request_compose(compose)
    }

    /// A reply to the open message; none when no message is open.
    pub fn reply(&self) -> Option<ComposeViewModel> {
        self.respond(ComposeTarget::Reply)
    }

    pub fn reply_all(&self) -> Option<ComposeViewModel> {
        self.respond(ComposeTarget::ReplyAll)
    }

    pub fn forward(&self) -> Option<ComposeViewModel> {
        self.respond(ComposeTarget::Forward)
    }

    /// The open draft, for editing; none outside Drafts.
    pub fn edit_draft(&self) -> Option<ComposeViewModel> {
        let draft = self.inner.state.read(|s| s.can_edit_draft().then(|| s.current.as_ref().map(|c| c.detail.clone())).flatten())?;
        Some(self.request_compose(ComposeViewModel::for_draft(self.inner.session.clone(), draft)))
    }

    fn respond(&self, target: fn(MailDetail) -> ComposeTarget) -> Option<ComposeViewModel> {
        let detail = self.inner.state.read(|s| s.current.as_ref().map(|c| c.detail.clone()))?;
        Some(self.request_compose(ComposeViewModel::new(self.inner.session.clone(), target(detail))))
    }

    /// Follows what the compose window does: sending or saving changes Drafts, kept current when on screen (the
    /// sent copy is reported by the mailbox's notifications like any other mail); a refused password signs out.
    fn request_compose(&self, compose: ComposeViewModel) -> ComposeViewModel {
        let mut events = compose.events();
        let page = self.clone();
        tokio::spawn(async move {
            loop {
                match events.recv().await {
                    Ok(ComposeEvent::Sent | ComposeEvent::DraftSaved) => page.refresh_drafts_if_shown(),
                    Ok(ComposeEvent::PasswordRefused) => page.password_refused(),
                    Ok(_) | Err(broadcast::error::RecvError::Lagged(_)) => {}
                    Err(broadcast::error::RecvError::Closed) => break, // the window is gone
                }
            }
        });
        compose
    }

    fn refresh_drafts_if_shown(&self) {
        if self.inner.state.read(|s| s.is_drafts_folder() && !s.is_loading_list && !s.is_search_active()) {
            self.reload_list();
        }
    }

    /// Loads the open folder's list again from its first page.
    fn reload_list(&self) {
        drop(self.spawn_list(true));
    }

    /// Starts loading the open folder's list (its first page, or the next one); a newer load replaces it.
    fn spawn_list(&self, reset: bool) -> JoinHandle<()> {
        let (generation, offset) = {
            let mut w = self.work();
            if let Some(t) = w.list_task.take() {
                t.abort();
            }
            w.list_gen += 1;
            (w.list_gen, if reset { 0 } else { w.next_offset })
        };
        let folder = self.inner.state.update(|s| {
            let folder = s.selected().cloned();
            s.is_loading_list = folder.is_some();
            if folder.is_some() {
                s.error_message = None;
            } else {
                s.messages.clear();
            }
            folder
        });
        if folder.is_none() {
            self.select_none();
        }
        let me = self.clone();
        let handle = tokio::spawn(async move {
            if let Some(folder) = folder {
                me.load_messages(folder, reset, offset, generation).await;
            }
        });
        self.work().list_task = Some(handle.abort_handle());
        handle
    }

    fn is_list(&self, generation: u64) -> bool {
        self.work().list_gen == generation
    }

    async fn load_messages(&self, folder: FolderViewModel, reset: bool, offset: i32, generation: u64) {
        let result = if self.inner.state.read(MailState::uses_conversations) {
            self.load_conversations(&folder, reset, offset, generation).await
        } else if self.inner.state.read(MailState::searches_all_folders) {
            self.load_merged(reset, generation).await
        } else {
            self.work().merged = None;
            self.load_items(&folder, reset, offset, generation).await
        };
        if !self.is_list(generation) {
            return; // another list was asked for meanwhile: this answer is not shown
        }
        if let Err(e) = result {
            // Without a connection, another folder's rows must not stay under this folder's name.
            if matches!(e, EwsError::Unreachable(_)) && reset {
                self.select_none();
                self.inner.state.update(|s| {
                    s.messages.clear();
                    s.has_more = false;
                    s.status_text.clear();
                });
            }
            self.show_load_error(&e, None);
        }
        self.inner.state.update(|s| s.is_loading_list = false);
        if std::mem::take(&mut self.work().poll_after_load) {
            tokio::spawn(self.refresh_later());
        }
    }

    /// The words and filters as the server's query; none while not searching.
    fn server_query(&self) -> Option<String> {
        self.inner.state.read(MailState::server_query)
    }

    async fn load_items(&self, folder: &FolderViewModel, reset: bool, offset: i32, generation: u64) -> Result<(), EwsError> {
        let query = self.server_query();
        let page = self.client().find_items(&folder.id, offset, PAGE_SIZE, query.as_deref()).await?;
        if !self.is_list(generation) {
            return Ok(());
        }
        let rows: Vec<MessageItemViewModel> =
            page.items.into_iter().map(|i| MessageItemViewModel::for_message(i, folder.shows_recipients())).collect();
        self.work().next_offset = page.next_offset;
        if reset && folder.well_known == WellKnownFolder::Inbox && query.is_none() {
            self.work().known_inbox_ids.get_or_insert_with(|| rows.iter().map(|r| r.id.id.clone()).collect());
        }
        if reset {
            self.select_none();
        }
        self.inner.state.update(|s| {
            if reset {
                s.messages.clear();
            }
            s.messages.extend(rows);
            s.has_more = !page.is_last_page;
            // While searching the count is in the title.
            s.status_text = if s.is_search_active() { String::new() } else { list_count(page.total_count, S::Mail_ItemCount_One, S::Mail_ItemCount) };
            s.result_count = s.is_search_active().then_some(page.total_count);
            s.is_offline = false;
        });
        Ok(())
    }

    async fn load_conversations(&self, folder: &FolderViewModel, reset: bool, offset: i32, generation: u64) -> Result<(), EwsError> {
        let page = self.client().find_conversations(&folder.id, offset, PAGE_SIZE).await?;
        let (newest, counts) = tokio::join!(self.newest_messages(&page.items), self.message_counts(&page.items));
        if !self.is_list(generation) {
            return Ok(());
        }
        let rows: Vec<MessageItemViewModel> = page
            .items
            .iter()
            .map(|c| {
                let id = &c.conversation_id;
                MessageItemViewModel::for_conversation(c.clone(), folder.shows_recipients(), newest.get(id), counts.get(id).copied())
            })
            .collect();
        self.work().next_offset = page.next_offset;
        // What is already in the inbox is not new mail; the conversations list every item they have here.
        if reset && folder.well_known == WellKnownFolder::Inbox {
            self.work().known_inbox_ids.get_or_insert_with(|| page.items.iter().flat_map(|c| c.item_ids.iter().map(|i| i.id.clone())).collect());
        }
        if reset {
            self.select_none();
        }
        self.inner.state.update(|s| {
            if reset {
                s.messages.clear();
            }
            s.messages.extend(rows.iter().cloned());
            s.has_more = !page.is_last_page;
            s.status_text = list_count(page.total_count, S::Mail_ConversationCount_One, S::Mail_ConversationCount);
            s.is_offline = false;
        });
        self.prefetch_threads(&rows, Some(&folder.id));
        Ok(())
    }

    /// The newest message of each conversation in this folder, for the row's preview and sender, in one batch. On
    /// failure rows just lack previews.
    async fn newest_messages(&self, conversations: &[ConversationSummary]) -> HashMap<String, MailSummary> {
        let mut owner: HashMap<&str, &str> = HashMap::new();
        for c in conversations {
            for id in &c.item_ids {
                owner.entry(id.id.as_str()).or_insert(c.conversation_id.as_str());
            }
        }
        if owner.is_empty() {
            return HashMap::new();
        }
        let ids: Vec<ItemId> = conversations.iter().flat_map(|c| c.item_ids.iter().cloned()).collect();
        let Ok(summaries) = self.client().get_item_summaries(&ids).await else { return HashMap::new() };
        let mut newest: HashMap<String, MailSummary> = HashMap::new();
        for s in summaries {
            let Some(conversation) = owner.get(s.item_id.id.as_str()) else { continue };
            if newest.get(*conversation).is_none_or(|n| s.received > n.received) {
                newest.insert((*conversation).to_owned(), s);
            }
        }
        newest
    }

    /// Message counts of the conversations the server reports more than one item for: its count includes every
    /// copy, so a message sent to oneself would look like two. Only ids are asked for. On failure the server's
    /// counts are used.
    async fn message_counts(&self, conversations: &[ConversationSummary]) -> HashMap<String, i32> {
        let ids: Vec<String> =
            conversations.iter().filter(|c| c.global_message_count > 1).map(|c| c.conversation_id.clone()).collect();
        if ids.is_empty() {
            return HashMap::new();
        }
        self.client().count_conversation_messages(&ids).await.unwrap_or_default()
    }

    /// Once listed rows are on screen, asks for the messages of those that can be opened, all in one request, and
    /// keeps them: opening one then needs no wait. Failure only means opening asks for itself.
    fn prefetch_threads(&self, rows: &[MessageItemViewModel], folder: Option<&str>) {
        let wanted: Vec<ConversationSummary> = rows
            .iter()
            .filter(|r| r.can_expand())
            .filter_map(|r| r.conversation.clone())
            .filter(|c| self.known_thread(folder, c).is_none())
            .collect();
        if wanted.is_empty() {
            return;
        }
        let (done, rx) = watch::channel(false);
        let id = {
            let mut w = self.work();
            w.threads_coming.retain(|_, (_, rx)| rx.has_changed().is_ok());
            w.coming_id += 1;
            let id = w.coming_id;
            for c in &wanted {
                w.threads_coming.insert(thread_key(folder, c), (id, rx.clone()));
            }
            id
        };
        let me = self.clone();
        let folder = folder.map(str::to_owned);
        tokio::spawn(async move {
            let ids: Vec<String> = wanted.iter().map(|c| c.conversation_id.clone()).collect();
            if let Ok(lists) = me.client().get_conversations_messages(&ids, folder.as_deref()).await {
                for c in &wanted {
                    if let Some(messages) = lists.get(&c.conversation_id) {
                        me.remember(folder.as_deref(), c, messages.clone());
                    }
                }
            }
            let mut w = me.work();
            for c in &wanted {
                let key = thread_key(folder.as_deref(), c);
                if w.threads_coming.get(&key).is_some_and(|(i, _)| *i == id) {
                    w.threads_coming.remove(&key);
                }
            }
            drop(w);
            let _ = done.send(true);
        });
    }

    /// The conversation's messages as listed here before, while nothing has arrived in it since.
    fn known_thread(&self, folder: Option<&str>, c: &ConversationSummary) -> Option<Vec<ThreadMessage>> {
        let mut w = self.work();
        w.thread_use += 1;
        let used = w.thread_use;
        let known = w.threads.get_mut(&thread_key(folder, c)).filter(|k| k.last_delivery == c.last_delivery)?;
        known.used = used;
        Some(known.messages.clone())
    }

    fn remember(&self, folder: Option<&str>, c: &ConversationSummary, messages: Vec<ThreadMessage>) {
        let mut w = self.work();
        if w.threads.len() >= KNOWN_THREADS_KEPT {
            let mut by_use: Vec<(u64, String)> = w.threads.iter().map(|(k, t)| (t.used, k.clone())).collect();
            by_use.sort();
            for (_, key) in by_use.into_iter().take(KNOWN_THREADS_KEPT / 4) {
                w.threads.remove(&key);
            }
        }
        w.thread_use += 1;
        let used = w.thread_use;
        w.threads.insert(thread_key(folder, c), KnownThread { last_delivery: c.last_delivery, messages, used });
    }

    /// Kept messages take the read state just set here.
    fn set_known_threads_read(&self, item_ids: &HashSet<String>, is_read: bool) {
        let mut w = self.work();
        w.reading.set_read(item_ids, is_read);
        for known in w.threads.values_mut() {
            for m in &mut known.messages {
                if item_ids.contains(&m.item_id.id) {
                    m.is_read = is_read;
                }
            }
        }
    }

    /// Opens or closes a conversation in the list: its messages appear indented under it.
    pub async fn toggle_conversation(&self, key: &str) {
        let Some(row) = self.inner.state.read(|s| s.row(key).cloned()) else { return };
        let Some(conversation) = row.conversation.clone().filter(|_| row.can_expand()) else { return };
        if row.is_expanded {
            self.collapse(key, &conversation.conversation_id);
            return;
        }
        let folder = self.folder_id();
        // Opened before, or just read in the reading pane, with nothing new since: its messages open at once.
        if let Some(known) = self.known_thread(folder.as_deref(), &conversation) {
            self.show_thread(key, &known);
            return;
        }

        // Otherwise it opens now with faint stand-ins (as many as it has messages, up to five) that its messages
        // replace when they arrive.
        let stand_ins = row.message_count.clamp(1, MAX_PLACEHOLDERS) as usize;
        self.inner.state.update(|s| {
            if let Some(at) = s.row_index(key) {
                let parent = s.messages[at].clone();
                for n in 0..stand_ins {
                    s.messages.insert(at + 1 + n, MessageItemViewModel::for_placeholder(&parent, n));
                }
                s.messages[at].is_expanded = true;
            }
        });
        // Asked for already with the rest of the page: that answer, rather than a second request.
        let coming = self.work().threads_coming.get(&thread_key(folder.as_deref(), &conversation)).map(|(_, rx)| rx.clone());
        wait_done(coming).await;
        let thread = match self.known_thread(folder.as_deref(), &conversation) {
            Some(known) => Ok(known),
            None => self.client().get_conversation_items(&conversation.conversation_id, folder.as_deref(), false).await.inspect(|t| {
                self.remember(folder.as_deref(), &conversation, t.clone());
            }),
        };
        let id = conversation.conversation_id.as_str();
        let still_open = self.inner.state.update(|s| {
            s.messages.retain(|m| !(m.is_placeholder && m.parent_id() == Some(id)));
            let open = s.row(key).is_some_and(|r| r.is_expanded);
            if thread.is_err()
                && let Some(r) = s.row_mut(key)
            {
                r.is_expanded = false;
            }
            open
        });
        match thread {
            Ok(thread) if still_open => self.show_thread(key, &thread), // not closed or gone meanwhile
            Ok(_) => {}
            Err(e) => self.show_load_error(&e, Some(fmt(S::Mail_OpenFailed, &[&describe(&e)]))),
        }
    }

    /// Lists a conversation's messages under its row and marks it open.
    fn show_thread(&self, key: &str, thread: &[ThreadMessage]) {
        self.inner.state.update(|s| {
            let Some(at) = s.row_index(key) else { return };
            s.messages[at].is_expanded = true;
            let parent = s.messages[at].clone();
            let id = parent.conversation.as_ref().map(|c| c.conversation_id.as_str());
            if s.messages.iter().any(|m| m.parent_id() == id && !m.is_placeholder) {
                return; // already listed
            }
            for (n, m) in thread.iter().enumerate() {
                s.messages.insert(at + 1 + n, MessageItemViewModel::for_thread_message(m, &parent));
            }
        });
    }

    fn collapse(&self, key: &str, conversation_id: &str) {
        self.inner.state.update(|s| {
            s.messages.retain(|m| m.parent_id() != Some(conversation_id));
            if let Some(r) = s.row_mut(key) {
                r.is_expanded = false;
            }
        });
    }

    /// The list's selection changed (the view says so): the reading pane shows the one selected row.
    pub fn set_selection(&self, keys: &[String]) {
        let changed = self.inner.state.update(|s| {
            // Stand-ins for loading messages are no choice.
            let selection: Vec<String> = keys.iter().filter(|k| s.row(k).is_some_and(|r| !r.is_placeholder)).cloned().collect();
            let single = (selection.len() == 1).then(|| selection[0].clone());
            s.selection = selection;
            (s.selected_message != single).then(|| {
                s.selected_message = single.clone();
                single
            })
        });
        if let Some(single) = changed {
            self.start_detail(single);
        }
    }

    /// Selects one row (or none), as after a delete or from a notification.
    pub fn select_message(&self, key: Option<&str>) {
        self.set_selection(&key.map(|k| vec![k.to_owned()]).unwrap_or_default());
    }

    fn select_none(&self) {
        self.set_selection(&[]);
    }

    /// Opens the first unread row the list has loaded.
    pub fn open_first_unread(&self) {
        if let Some(key) = self.inner.state.read(|s| s.first_unread().map(MessageItemViewModel::key)) {
            self.select_message(Some(&key));
        }
    }

    /// The reading pane's message, with remote pictures allowed when Settings says always.
    fn detail_view(&self, detail: MailDetail, thread: Option<Vec<ThreadMessage>>) -> MessageDetailViewModel {
        let mut view = MessageDetailViewModel::new(detail, thread);
        view.allow_remote_content = self.inner.session.preferences.read(|p| p.always_show_remote_images);
        view
    }

    /// "Resimleri göster": the open message's remote pictures load.
    pub fn show_remote_content(&self) {
        self.inner.state.update(|s| {
            if let Some(current) = s.current.as_mut() {
                current.allow_remote_content = true;
            }
        });
    }

    /// "Tümünü aç": every message of the open conversation shows.
    pub fn expand_thread(&self) {
        self.inner.state.update(|s| {
            if let Some(current) = s.current.as_mut() {
                current.expand_thread();
            }
        });
    }

    fn is_detail(&self, generation: u64) -> bool {
        self.work().detail_gen == generation
    }

    /// Shows a row in the reading pane: at once when it was read before (or ahead), else once the server answers.
    fn start_detail(&self, key: Option<String>) {
        let generation = {
            let mut w = self.work();
            for task in [w.detail_task.take(), w.mark_delay.take()].into_iter().flatten() {
                task.abort();
            }
            w.detail_gen += 1;
            w.detail_gen
        };
        let row = key.and_then(|k| self.inner.state.read(|s| s.row(&k).cloned()));
        let Some(row) = row else {
            self.inner.state.update(|s| {
                s.current = None;
                s.invitation = None;
                s.is_loading_message = false;
            });
            return;
        };
        let reading = reading_key(&row, self.folder_id().as_deref());
        let kept = reading.as_ref().and_then(|k| self.work().reading.get(k));
        self.inner.state.update(|s| match &kept {
            Some(entry) => {
                s.invitation = None; // meeting messages are never kept
                s.current = Some(self.detail_view(entry.detail.clone(), entry.thread.clone()));
                s.is_loading_message = false;
                s.is_offline = false;
            }
            None => s.is_loading_message = true,
        });
        let me = self.clone();
        let task = tokio::spawn(async move { me.load_detail(row, kept.is_some(), generation).await });
        self.work().detail_task = Some(task.abort_handle());
    }

    async fn load_detail(&self, row: MessageItemViewModel, shown: bool, generation: u64) {
        let key = row.key();
        let folder = self.folder_id();
        let mut needs_mark = true;
        if !shown {
            // Being read ahead right now: that answer rather than a second request.
            let reading = reading_key(&row, folder.as_deref());
            let coming = reading.as_ref().and_then(|k| self.work().reading_coming.get(k).map(|(_, rx)| rx.clone()));
            wait_done(coming).await;
            let kept = reading.as_ref().and_then(|k| self.work().reading.get(k));
            let loaded = match kept {
                Some(entry) => Ok((entry.detail, entry.thread, None)),
                None => {
                    needs_mark = false; // marked alongside
                    self.read_from_server(&row, folder.as_deref()).await
                }
            };
            if !self.is_detail(generation) {
                return;
            }
            match loaded {
                // The band first, so it shows complete with the message rather than filling in.
                Ok((detail, thread, meeting)) => self.inner.state.update(|s| {
                    s.invitation = meeting;
                    s.current = Some(self.detail_view(detail, thread));
                    s.is_loading_message = false;
                    s.is_offline = false;
                }),
                Err(e) => {
                    self.inner.state.update(|s| {
                        s.current = None;
                        s.invitation = None;
                        s.is_loading_message = false;
                    });
                    self.show_load_error(&e, Some(fmt(S::Mail_OpenFailed, &[&describe(&e)])));
                    return;
                }
            }
        }
        self.read_ahead(&key);
        if needs_mark {
            self.mark_when_selected(&key).await;
        }
        if !self.is_detail(generation) {
            return;
        }
        let (mode, delay) = self.inner.session.preferences.read(|p| (p.mark_as_read, p.mark_as_read_delay_seconds));
        let unread = self.inner.state.read(|s| s.row(&key).is_some_and(|r| !r.is_read));
        if unread && mode == MarkAsReadMode::AfterDelay {
            let me = self.clone();
            let task = tokio::spawn(async move {
                tokio::time::sleep(Duration::from_secs(u64::from(delay.max(1)))).await;
                let still = me.inner.state.read(|s| s.selected_message.as_deref() == Some(key.as_str()) && s.row(&key).is_some_and(|r| !r.is_read));
                if still {
                    me.try_mark_read(&key).await;
                }
            });
            self.work().mark_delay = Some(task.abort_handle());
        }
    }

    /// Reads a row's message, marking it read alongside when that is the setting, and keeps it. A meeting message's
    /// meeting comes with it (none when it is no meeting message, or its meeting could not be read).
    async fn read_from_server(
        &self,
        row: &MessageItemViewModel,
        folder: Option<&str>,
    ) -> Result<(MailDetail, Option<Vec<ThreadMessage>>, Option<MeetingBand>), EwsError> {
        // A conversation's messages are read first, so the reply target is known.
        let (id, thread) = self.resolve_conversation(row, folder).await?;
        let key = row.key();
        // The meeting is read alongside the message when the row already says it is one.
        let early = async {
            match is_meeting_message(&row.summary.item_class) {
                true => Some(self.meeting_band(&id, &row.summary.item_class, row.summary.from.as_ref()).await),
                false => None,
            }
        };
        let ((), detail, early) = tokio::join!(self.mark_when_selected(&key), self.client().get_item(&id), early);
        let detail = detail?;
        let meeting = detail.item_class.as_deref().is_some_and(is_meeting_message);
        let band = match (early, detail.item_class.as_deref().filter(|_| meeting)) {
            (Some(band), _) => band,
            (None, Some(class)) => self.meeting_band(&id, class, detail.from.as_ref()).await,
            (None, None) => None,
        };
        // Kept under the key it has now: marking it read may have changed it meanwhile.
        if !meeting && let Some(now) = self.inner.state.read(|s| s.row(&key).and_then(|r| reading_key(r, folder))) {
            self.work().reading.put(&now, Entry { detail: detail.clone(), thread: thread.clone(), inline_images: Vec::new() });
        }
        Ok((detail, thread, band))
    }

    /// A meeting message's meeting and the calendar in its time; `from` sent it (for an answer, who answered).
    async fn meeting_band(&self, id: &ItemId, class: &str, from: Option<&postaci_ews::model::MailboxAddress>) -> Option<MeetingBand> {
        let read = async {
            let Some(meeting) = self.client().get_meeting_invitation(id).await? else { return Ok(None) };
            let calendar = self.client().find_appointments(meeting.start, meeting.end).await?;
            let now = self.inner.session.clock.now().fixed_offset();
            let reply = band::reply_response_of(class).map(|response| MeetingReply { responder: from.map(|f| f.display().to_owned()).unwrap_or_default(), response });
            Ok::<_, EwsError>(Some(MeetingBand::new(meeting, &calendar, band::is_cancellation(class), reply, now)))
        };
        match read.await {
            Ok(band) => band,
            Err(e) => {
                diagnostics::log("Reading a meeting invitation's meeting", &kind(&e));
                None
            }
        }
    }

    /// For a conversation: all its messages for the reading pane, and the message replies go to — the newest one
    /// from someone else, or simply the newest when every message is ours.
    async fn resolve_conversation(&self, row: &MessageItemViewModel, folder: Option<&str>) -> Result<(ItemId, Option<Vec<ThreadMessage>>), EwsError> {
        let Some(c) = row.conversation.as_ref().filter(|_| row.message_count > 1) else { return Ok((row.id.clone(), None)) };
        let thread = self.client().get_conversation_items(&c.conversation_id, folder, true).await?;
        self.remember(folder, c, thread.clone());
        if thread.len() <= 1 {
            return Ok((row.id.clone(), None));
        }
        let me = &self.inner.session.account.email;
        let target = thread.iter().find(|m| !m.from.as_ref().is_some_and(|f| f.address.eq_ignore_ascii_case(me))).unwrap_or(&thread[0]);
        Ok((target.item_id.clone(), Some(thread)))
    }

    /// The messages under and above the one just shown are read in the background, without marking them read:
    /// moving to either then shows it at once. Another message shown stops them.
    fn read_ahead(&self, shown: &str) {
        for task in std::mem::take(&mut self.work().read_ahead) {
            task.abort();
        }
        let neighbours = self.inner.state.read(|s| {
            let Some(at) = s.row_index(shown) else { return Vec::new() };
            // The one below first: reading usually goes down the list.
            [Some(at + 1), at.checked_sub(1)].into_iter().flatten().filter_map(|i| s.messages.get(i).cloned()).collect()
        });
        for row in neighbours {
            self.read_ahead_row(row);
        }
    }

    fn read_ahead_row(&self, row: MessageItemViewModel) {
        let folder = self.folder_id();
        let Some(key) = reading_key(&row, folder.as_deref()) else { return };
        let (done, rx) = watch::channel(false);
        let id = {
            let mut w = self.work();
            w.reading_coming.retain(|_, (_, rx)| rx.has_changed().is_ok());
            if w.reading.contains(&key) || w.reading_coming.contains_key(&key) {
                return;
            }
            w.coming_id += 1;
            let id = w.coming_id;
            w.reading_coming.insert(key.clone(), (id, rx));
            id
        };
        let me = self.clone();
        let task = tokio::spawn(async move {
            let read = async {
                let (item, thread) = me.resolve_conversation(&row, folder.as_deref()).await?;
                Ok::<_, EwsError>((me.client().get_item(&item).await?, thread))
            };
            match read.await {
                // A meeting message's meeting is read when it is opened.
                Ok((detail, thread)) if !detail.item_class.as_deref().is_some_and(is_meeting_message) => {
                    me.work().reading.put(&key, Entry { detail, thread, inline_images: Vec::new() });
                }
                Ok(_) => {}
                // Only a head start: opening the message asks for itself and shows what goes wrong.
                Err(e) => diagnostics::log("Reading the next message ahead", &kind(&e)),
            }
            let mut w = me.work();
            if w.reading_coming.get(&key).is_some_and(|(i, _)| *i == id) {
                w.reading_coming.remove(&key);
            }
            drop(w);
            let _ = done.send(true);
        });
        self.work().read_ahead.push(task.abort_handle());
    }

    /// Marks the row read as it is shown, when that is the setting. Its failure shows by itself.
    async fn mark_when_selected(&self, key: &str) {
        let unread = self.inner.state.read(|s| s.row(key).is_some_and(|r| !r.is_read));
        if unread && self.inner.session.preferences.read(|p| p.mark_as_read) == MarkAsReadMode::WhenSelected {
            self.try_mark_read(key).await;
        }
    }

    async fn try_mark_read(&self, key: &str) {
        if let Err(e) = self.set_read(&[key.to_owned()], true).await {
            // The message is still shown.
            self.report_action_error(&e, fmt(S::Mail_MarkReadFailed, &[&describe(&e)]));
        }
    }

    /// Marks rows read or unread with one request; conversations cover all their items in this folder.
    pub(crate) async fn set_read(&self, keys: &[String], is_read: bool) -> Result<(), EwsError> {
        let rows: Vec<MessageItemViewModel> = self.inner.state.read(|s| keys.iter().filter_map(|k| s.row(k).cloned()).collect());
        let ids: Vec<ItemId> = rows.iter().flat_map(MessageItemViewModel::item_ids).collect();
        if ids.is_empty() {
            return Ok(());
        }
        let fresh = self.client().set_read_state(&ids, is_read).await?;
        let id_set: HashSet<String> = ids.iter().map(|i| i.id.clone()).collect();
        self.set_known_threads_read(&id_set, is_read);
        let folder = self.folder_id();
        let rekeys = self.inner.state.update(|s| {
            let mut rekeys = Vec::new();
            let mut index = 0;
            for row in &rows {
                let key = row.key();
                let counted = row.result_folder.as_ref().map(|f| f.id.clone()).or_else(|| s.selected_folder.clone());
                let mut change = 0;
                if let Some(r) = s.row_mut(&key) {
                    // New change keys come back in request order; only single messages keep theirs.
                    if r.conversation.is_none() && index < fresh.len() {
                        let before = reading_key(r, folder.as_deref());
                        r.id = fresh[index].clone();
                        // The read state is no change to what the reading pane shows: the kept copy stays usable.
                        if let (Some(a), Some(b)) = (before, reading_key(r, folder.as_deref())) {
                            rekeys.push((a, b));
                        }
                    }
                    let before = r.unread_items();
                    r.set_read(is_read);
                    change = r.unread_items() - before;
                }
                index += row.item_ids().len();
                if let Some(f) = counted.and_then(|id| s.folder_mut(&id)) {
                    f.unread_count = (f.unread_count + change).max(0);
                }
            }
            rekeys
        });
        {
            let mut w = self.work();
            for (from, to) in rekeys {
                w.reading.rekey(&from, &to);
            }
        }
        if is_read {
            let _ = self.inner.events.send(MailEvent::MessagesRead(ids.into_iter().map(|i| i.id).collect()));
        }
        Ok(())
    }

    /// The folders and the open list, again.
    pub async fn refresh(&self) {
        self.load_folders().await;
        let _ = self.spawn_list(true).await;
    }

    /// The next page under the list.
    pub async fn load_more(&self) {
        if self.inner.state.read(MailState::can_load_more) {
            let _ = self.spawn_list(false).await;
        }
    }

    /// The list shows conversations or messages (kept in the preferences).
    pub fn set_conversation_view(&self, on: bool) {
        if self.inner.state.update(|s| std::mem::replace(&mut s.is_conversation_view, on)) == on {
            return;
        }
        self.inner.session.preferences.update(|p| p.conversation_view = on);
        self.reload_list();
    }


    /// Turns a filter on or off; the list loads again.
    pub fn set_filter(&self, filter: MailFilter, on: bool) {
        let changed = self.inner.state.update(|s| {
            let filters = s.filters.with(filter, on);
            let changed = std::mem::replace(&mut s.filters, filters) != filters;
            if changed {
                s.search_changed();
            }
            changed
        });
        if changed {
            self.reload_list();
        }
    }

    /// "Süzgeci kaldır": every filter off; the list loads again.
    pub fn clear_filters(&self) {
        let had = self.inner.state.update(|s| {
            let had = std::mem::take(&mut s.filters) != MailFilters::NONE;
            s.search_changed();
            had
        });
        if had {
            self.reload_list();
        }
    }

    /// The words in the search box, as typed. Clearing the box (its ✕, or deleting the words) ends the search for
    /// words; the filters stay. A new search needs Enter ([`search`](Self::search)).
    pub fn set_search_text(&self, text: &str) {
        let ended = self.inner.state.update(|s| {
            s.search_text = text.to_owned();
            let ended = text.is_empty() && s.active_query.is_some();
            if ended {
                s.active_query = None;
                s.search_all_folders = s.search_all_folders_chosen;
                s.search_changed();
            }
            ended
        });
        if ended {
            self.reload_list();
        }
    }

    /// Searches for the words (Enter in the search box), in the open folder or all folders.
    pub async fn search(&self, words: &str) {
        self.inner.state.update(|s| {
            s.search_text = words.to_owned();
            let words = words.trim();
            s.active_query = (!words.is_empty()).then(|| words.to_owned());
            if s.active_query.is_none() {
                s.search_all_folders = s.search_all_folders_chosen;
            }
            s.search_changed();
        });
        let _ = self.spawn_list(true).await;
    }

    /// Ends the search (Esc, going to the inbox): the words and the filters.
    pub async fn clear_search(&self) {
        let was_active = self.inner.state.update(|s| {
            let was_active = s.is_search_active();
            s.reset_search();
            was_active
        });
        if was_active {
            let _ = self.spawn_list(true).await;
        }
    }

    /// Where a search looks: the open folder or all folders. Kept for the next search.
    pub fn set_search_scope(&self, scope: SearchScope) {
        let all = scope == SearchScope::AllFolders;
        let (chosen, changed, active) = self.inner.state.update(|s| {
            let chosen = std::mem::replace(&mut s.search_all_folders_chosen, all) != all;
            (chosen, std::mem::replace(&mut s.search_all_folders, all) != all, s.is_search_active())
        });
        // Chosen while a card's search already looks there: kept, with nothing to load again.
        if chosen {
            self.inner.session.preferences.update(|p| p.search_all_folders = all);
        }
        if changed && active {
            self.inner.state.update(|s| s.result_count = None);
            self.reload_list();
        }
    }

    /// A page of the search in all folders: the first one (`reset`) or the next.
    async fn load_merged(&self, reset: bool, generation: u64) -> Result<(), EwsError> {
        let Some(query) = self.server_query() else { return Ok(()) };
        let kept = if reset { None } else { self.work().merged.take() };
        let mut merged = kept.unwrap_or_else(|| {
            let folders = self.inner.state.read(|s| search::searched_folders(&s.folders));
            let client = self.client().clone();
            MergedSearch::new(folders, move |folder, offset, size| {
                let (client, query) = (client.clone(), query.clone());
                Box::pin(async move { client.find_items(&folder, offset, size, Some(&query)).await })
            })
        });
        let page = merged.next(PAGE_SIZE as usize).await?;
        if !self.is_list(generation) {
            return Ok(());
        }
        let rows: Vec<MessageItemViewModel> = page
            .into_iter()
            .map(|(item, folder)| {
                let mut row = MessageItemViewModel::for_message(item, folder.shows_recipients());
                row.result_folder = Some(ResultFolder { id: folder.id.clone(), display_name: folder.display_name() });
                row
            })
            .collect();
        let (has_more, total) = (merged.has_more(), merged.total_count());
        self.work().merged = Some(merged);
        if reset {
            self.select_none();
        }
        self.inner.state.update(|s| {
            if reset {
                s.messages.clear();
            }
            s.messages.extend(rows);
            s.has_more = has_more;
            s.status_text.clear();
            s.result_count = Some(total);
            s.is_offline = false;
        });
        Ok(())
    }

    /// Opens the inbox; in the inbox already, ends the search.
    pub fn go_to_inbox(&self) {
        let Some((inbox, open, searching)) =
            self.inner.state.read(|s| s.inbox().map(|i| (i.id.clone(), s.selected_folder.as_deref() == Some(i.id.as_str()), s.is_search_active())))
        else {
            return;
        };
        if !open {
            self.select_folder(&inbox);
        } else if searching {
            self.inner.state.update(MailState::reset_search);
            self.reload_list();
        }
    }

    /// An attachment's content, as the server sends it.
    /// The attachment's content; a refused password also takes the app back to signing in.
    pub async fn download_attachment(&self, attachment: &AttachmentViewModel) -> Result<AttachmentContent, EwsError> {
        let content = self.client().get_attachment(&attachment.info).await;
        if let Err(EwsError::PasswordRefused) = content {
            self.password_refused();
        }
        content
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mail::fixtures::*;
    use crate::mail::list::MailFilter;
    use crate::preferences::{MarkAsReadMode, UserPreferences};
    use crate::strings::{text, S};
    use postaci_ews::fake::{envelope, ok_body, FakeEwsServer, FakeReply};
    use std::time::Duration;

    fn later(seconds: u64, body: &str) -> FakeReply {
        FakeReply::After(Duration::from_secs(seconds), Box::new(FakeReply::Status(200, envelope(body))))
    }

    fn never_marks() -> UserPreferences {
        UserPreferences { mark_as_read: MarkAsReadMode::Never, conversation_view: false, ..UserPreferences::default() }
    }

    /// The inbox with B (unread) over A (read), in the given mode, messages not conversations.
    async fn open_inbox(mode: MarkAsReadMode) -> (MainViewModel, FakeEwsServer) {
        let server = FakeEwsServer::new();
        server.on("GetFolder", &well_known()).on("FindFolder", &inbox_only()).on("FindItem", &items(&[("B", false), ("A", true)]));
        let prefs =
            UserPreferences { mark_as_read: mode, mark_as_read_delay_seconds: 1, conversation_view: false, ..UserPreferences::default() };
        let vm = page(&server, prefs);
        vm.initialize().await;
        until(&vm, |s| s.messages.len() == 2 && !s.is_loading_list).await;
        (vm, server)
    }

    fn current_id(vm: &MainViewModel) -> Option<String> {
        vm.state().read(|s| s.current.as_ref().map(|c| c.detail.item_id.id.clone()))
    }

    /// The last request of `op`.
    fn last_request(server: &FakeEwsServer, op: &str) -> postaci_ews::xml::El {
        server.requests().into_iter().rfind(|r| r.name == op).unwrap()
    }

    #[tokio::test]
    async fn a_new_message_to_a_person_with_files() {
        let server = FakeEwsServer::new();
        let vm = page(&server, never_marks());
        let person = postaci_ews::model::MailboxAddress { name: Some("Elif Kaya".into()), address: "elif@sirket.com".into() };
        let compose = vm.new_mail_to(&person, vec![("teklif.pdf".to_owned(), vec![1, 2, 3])]);
        compose.state().read(|s| {
            assert!(s.to.contains("elif@sirket.com"), "{}", s.to);
            assert_eq!(s.attachments.iter().map(|a| a.name.as_str()).collect::<Vec<_>>(), ["teklif.pdf"]);
        });
    }

    /// The `n`th request of `op`, from 0.
    fn nth_request(server: &FakeEwsServer, op: &str, n: usize) -> postaci_ews::xml::El {
        server.requests().into_iter().filter(|r| r.name == op).nth(n).unwrap()
    }

    #[tokio::test(start_paused = true)]
    async fn the_inbox_opens_first_with_its_messages() {
        let (vm, server) = open_inbox(MarkAsReadMode::Never).await;
        vm.state().read(|s| {
            assert_eq!(s.selected_folder.as_deref(), Some("INBOX"));
            assert_eq!(s.status_text, "2 öğe");
            assert!(!s.has_more);
            assert!(s.show_placeholder());
        });
        assert_eq!(ids(&vm), ["B", "A"]);
        assert!(server.anchor_mailboxes().iter().all(|a| a.as_deref() == Some(ME)));
    }

    #[tokio::test(start_paused = true)]
    async fn selecting_marks_read_when_mode_is_when_selected() {
        let (vm, server) = open_inbox(MarkAsReadMode::WhenSelected).await;
        server.on("UpdateItem", &marked(&["B"])).on("GetItem", &detail("B")).on("GetItem", &detail("A"));
        let mut events = vm.events();
        let before = server.operations().len();

        vm.set_selection(&[key(&vm, 0)]);
        until(&vm, |s| s.current.is_some()).await;
        settle().await;

        vm.state().read(|s| {
            assert!(s.messages[0].is_read);
            assert_eq!(s.selected().unwrap().unread_count, 0);
            assert_eq!(s.error_message, None);
        });
        assert!(matches!(events.try_recv(), Ok(MailEvent::MessagesRead(ids)) if ids == ["B"]));
        // The second GetItem reads the message under it ahead (A), without marking it read.
        let after: Vec<String> = server.operations()[before..].iter().filter(|o| *o != "ResolveNames").cloned().collect();
        assert_eq!(after, ["UpdateItem", "GetItem", "GetItem"]);
        assert_eq!(requested_ids(&last_request(&server, "GetItem"), "ItemId"), ["A"]);
    }

    #[tokio::test(start_paused = true)]
    async fn a_read_receipt_request_is_not_answered_silently() {
        let (vm, server) = open_inbox(MarkAsReadMode::WhenSelected).await;
        server.on("UpdateItem", &marked(&["B"])).on("GetItem", &detail("B"));
        vm.set_selection(&[key(&vm, 0)]);
        until(&vm, |s| s.messages[0].is_read).await;
        assert_eq!(server.request("UpdateItem").attr_value("SuppressReadReceipts"), Some("true"));
    }

    #[tokio::test(start_paused = true)]
    async fn never_mode_does_not_mark_read() {
        let (vm, server) = open_inbox(MarkAsReadMode::Never).await;
        server.on("GetItem", &detail("B"));
        vm.set_selection(&[key(&vm, 0)]);
        until(&vm, |s| s.current.is_some()).await;
        settle().await;
        assert!(!vm.state().read(|s| s.messages[0].is_read));
        assert_eq!(sent(&server, "UpdateItem"), 0);
    }

    #[tokio::test(start_paused = true)]
    async fn after_delay_marks_read_only_if_still_selected() {
        let (vm, server) = open_inbox(MarkAsReadMode::AfterDelay).await;
        server.on("GetItem", &detail("B")).on("UpdateItem", &marked(&["B"]));
        vm.set_selection(&[key(&vm, 0)]);
        until(&vm, |s| s.current.is_some()).await;
        assert!(!vm.state().read(|s| s.messages[0].is_read));
        until(&vm, |s| s.messages[0].is_read).await;
        assert_eq!(server.operations().last().map(String::as_str), Some("UpdateItem"));

        // Another message chosen before the delay: the first stays unread.
        let (vm, server) = open_inbox(MarkAsReadMode::AfterDelay).await;
        answer_details(&server, 3);
        vm.set_selection(&[key(&vm, 0)]);
        until(&vm, |s| s.current.is_some()).await;
        vm.set_selection(&[key(&vm, 1)]);
        until(&vm, |s| s.current.as_ref().is_some_and(|c| c.detail.item_id.id == "A")).await;
        tokio::time::sleep(Duration::from_secs(5)).await;
        assert!(!vm.state().read(|s| s.messages[0].is_read));
        assert_eq!(sent(&server, "UpdateItem"), 0);
    }

    #[tokio::test(start_paused = true)]
    async fn a_late_answer_for_the_previous_folder_does_not_replace_the_list() {
        let server = FakeEwsServer::new();
        server
            .on("GetFolder", &well_known())
            .on("FindFolder", &some_folders())
            .on_reply("FindItem", later(5, &items(&[("OLD", false)])))
            .on("FindItem", &items(&[("NEW", true)]));
        let vm = page(&server, never_marks());
        vm.initialize().await;
        settle().await; // the inbox's list is on its way
        vm.select_folder("SENT");
        until(&vm, |s| !s.is_loading_list && s.messages.len() == 1).await;
        tokio::time::sleep(Duration::from_secs(10)).await;
        settle().await;
        assert_eq!(ids(&vm), ["NEW"]);
        assert_eq!(vm.state().read(|s| s.selected_folder.clone()).as_deref(), Some("SENT"));
    }

    #[tokio::test(start_paused = true)]
    async fn a_late_body_for_the_previous_message_is_not_shown() {
        let (vm, server) = open_inbox(MarkAsReadMode::Never).await;
        server.on_reply("GetItem", later(5, &detail("B"))).on("GetItem", &detail("A"));
        vm.set_selection(&[key(&vm, 0)]);
        settle().await;
        vm.set_selection(&[key(&vm, 1)]);
        until(&vm, |s| s.current.as_ref().is_some_and(|c| c.detail.item_id.id == "A") && !s.is_loading_message).await;
        tokio::time::sleep(Duration::from_secs(10)).await;
        settle().await;
        assert_eq!(current_id(&vm).as_deref(), Some("A"));
    }

    #[tokio::test(start_paused = true)]
    async fn a_message_that_cannot_be_read_says_so() {
        let (vm, server) = open_inbox(MarkAsReadMode::Never).await;
        server.on_reply("GetItem", FakeReply::Status(500, "boom".into()));
        vm.set_selection(&[key(&vm, 0)]);
        until(&vm, |s| s.error_message.is_some() && !s.is_loading_message).await;
        assert!(vm.state().read(|s| s.current.is_none()));
    }

    #[tokio::test(start_paused = true)]
    async fn more_messages_load_under_the_first_page() {
        let server = FakeEwsServer::new();
        server
            .on("GetFolder", &well_known())
            .on("FindFolder", &inbox_only())
            .on("FindItem", &items_page(&[("C", true), ("B", true)], false))
            .on("FindItem", &items(&[("A", true)]));
        let vm = page(&server, never_marks());
        vm.initialize().await;
        until(&vm, |s| s.messages.len() == 2 && !s.is_loading_list).await;
        assert!(vm.state().read(|s| s.can_load_more()));

        vm.load_more().await;

        assert_eq!(ids(&vm), ["C", "B", "A"]);
        assert!(!vm.state().read(|s| s.can_load_more()));
        let second = nth_request(&server, "FindItem", 1);
        let view = second.descendants().into_iter().find(|d| d.local() == "IndexedPageItemView").unwrap();
        assert_eq!(view.attr_value("Offset"), Some("2"));
    }

    #[tokio::test(start_paused = true)]
    async fn an_empty_folder_says_nothing_under_the_list() {
        let server = FakeEwsServer::new();
        server
            .on("GetFolder", &well_known())
            .on("FindFolder", &some_folders())
            .on("FindItem", &items(&[("A", true)]))
            .on("FindItem", &items(&[]));
        let vm = page(&server, never_marks());
        vm.initialize().await;
        until(&vm, |s| s.messages.len() == 1 && !s.is_loading_list).await;
        vm.select_folder("DELETED");
        until(&vm, |s| !s.is_loading_list && s.is_list_empty()).await;
        vm.state().read(|s| {
            assert_eq!(s.status_text, ""); // no "0 öğe" under the empty state
            assert_eq!(s.empty_list_detail(), text(S::Mail_EmptyDeletedItems));
            assert!(!s.show_placeholder());
        });
    }

    #[tokio::test(start_paused = true)]
    async fn the_list_without_a_connection_says_so_quietly() {
        let server = FakeEwsServer::new();
        server.on("GetFolder", &well_known()).on("FindFolder", &inbox_only());
        for _ in 0..4 {
            server.on_reply("FindItem", FakeReply::Error(postaci_ews::transport::TransportError::Lost("reset".into())));
        }
        let vm = page(&server, never_marks());
        vm.initialize().await;
        until(&vm, |s| s.is_offline && !s.is_loading_list).await;
        assert_eq!(vm.state().read(|s| s.error_message.clone()), None);
    }

    fn shown(vm: &MainViewModel) -> Vec<String> {
        vm.state().read(|s| s.visible_folders().into_iter().map(|i| s.folders[i].id.clone()).collect())
    }

    #[tokio::test(start_paused = true)]
    async fn subfolders_hide_and_show_and_the_choice_is_kept() {
        let server = FakeEwsServer::new();
        server.on("GetFolder", &well_known()).on("FindFolder", &some_folders()).on("FindItem", &items(&[("A", true)]));
        let vm = page(&server, never_marks());
        vm.initialize().await;
        assert!(shown(&vm).contains(&"routes".to_owned()));

        vm.toggle_folder("projects");
        assert!(!shown(&vm).contains(&"routes".to_owned()));
        assert!(vm.state().read(|s| s.folder("routes").is_some())); // still a place to move mail to
        assert_eq!(vm.session().preferences.read(|p| p.collapsed_folders.clone()), ["projects"]);

        // Loaded again with the same preferences: still closed.
        let again = FakeEwsServer::new();
        again.on("GetFolder", &well_known()).on("FindFolder", &some_folders()).on("FindItem", &items(&[("A", true)]));
        let vm2 = page(&again, vm.session().preferences.snapshot());
        vm2.initialize().await;
        assert!(!shown(&vm2).contains(&"routes".to_owned()));
        vm2.toggle_folder("projects");
        let list = shown(&vm2);
        assert_eq!(list.iter().position(|f| f == "projects").unwrap() + 1, list.iter().position(|f| f == "routes").unwrap());
        assert!(vm2.session().preferences.read(|p| p.collapsed_folders.is_empty()));
    }

    #[tokio::test(start_paused = true)]
    async fn closing_the_folder_around_the_open_one_opens_it_and_opening_a_hidden_one_shows_it() {
        let server = FakeEwsServer::new();
        server.on("GetFolder", &well_known()).on("FindFolder", &some_folders());
        for _ in 0..4 {
            server.on("FindItem", &items(&[("A", true)]));
        }
        let vm = page(&server, never_marks());
        vm.initialize().await;
        vm.select_folder("routes");
        vm.toggle_folder("projects");
        assert_eq!(vm.state().read(|s| s.selected_folder.clone()).as_deref(), Some("projects"));

        vm.select_folder("routes");
        assert!(vm.state().read(|s| s.folder("projects").unwrap().is_expanded));
        assert!(shown(&vm).contains(&"routes".to_owned()));
    }

    #[tokio::test(start_paused = true)]
    async fn open_first_unread_opens_the_first_unread_row() {
        let (vm, server) = open_inbox(MarkAsReadMode::Never).await;
        server.on("GetItem", &detail("B"));
        assert!(vm.state().read(|s| s.can_open_first_unread()));
        vm.open_first_unread();
        assert_eq!(vm.state().read(|s| s.selected_message.clone()).as_deref(), Some("B"));
        vm.select_message(None);
        assert!(vm.state().read(|s| s.current.is_none() && s.selection.is_empty()));
    }

    #[tokio::test(start_paused = true)]
    async fn filters_and_the_conversation_view_reload_the_list() {
        let (vm, server) = open_inbox(MarkAsReadMode::Never).await;
        server.on("FindItem", &items(&[("B", false)])).on("FindItem", &items(&[("B", false), ("A", true)]));
        vm.set_filter(MailFilter::Unread, true);
        until(&vm, |s| !s.is_loading_list && s.messages.len() == 1).await;
        assert!(vm.state().read(|s| s.is_search_active()));
        vm.clear_filters();
        until(&vm, |s| !s.is_loading_list && s.messages.len() == 2).await;
        assert!(!vm.state().read(|s| s.can_clear_filters()));

        server
            .on("FindConversation", CONVERSATIONS)
            .on("GetItem", &summaries())
            .on("GetConversationItems", THREAD)
            .on("GetConversationItems", THREAD);
        vm.set_conversation_view(true);
        until(&vm, |s| !s.is_loading_list && s.messages.iter().any(|m| m.conversation.is_some())).await;
        assert!(vm.session().preferences.read(|p| p.conversation_view));
        assert_eq!(vm.state().read(|s| s.status_text.clone()), "2 konuşma");
    }

    #[tokio::test(start_paused = true)]
    async fn the_account_name_is_the_address_when_the_directory_knows_no_one() {
        let server = FakeEwsServer::new();
        server.on("GetFolder", &well_known()).on("FindFolder", &inbox_only()).on("FindItem", &items(&[]));
        let vm = page(&server, never_marks());
        vm.initialize().await;
        settle().await;
        assert_eq!(vm.state().read(|s| s.account_title().to_owned()), ME);
    }

    #[tokio::test(start_paused = true)]
    async fn an_attachment_is_downloaded_as_the_server_sends_it() {
        let (vm, server) = open_inbox(MarkAsReadMode::Never).await;
        server.on(
            "GetAttachment",
            &ok_body(
                "GetAttachment",
                r#"<m:Attachments><t:FileAttachment><t:AttachmentId Id="att1" /><t:Name>a.txt</t:Name><t:ContentType>text/plain</t:ContentType><t:Content>bWVyaGFiYQ==</t:Content></t:FileAttachment></m:Attachments>"#,
            ),
        );
        let info = postaci_ews::model::AttachmentInfo {
            id: "att1".into(),
            name: "a.txt".into(),
            content_type: Some("text/plain".into()),
            content_id: None,
            size: 7,
            is_inline: false,
            is_item_attachment: false,
        };
        let content = vm.download_attachment(&crate::mail::items::AttachmentViewModel { info }).await.unwrap();
        assert_eq!(content.content, b"merhaba");
    }

    #[tokio::test(start_paused = true)]
    async fn a_refused_password_met_while_downloading_an_attachment_asks_for_it_again() {
        let (vm, server) = open_inbox(MarkAsReadMode::Never).await;
        let mut events = vm.events();
        server.on_reply("GetAttachment", FakeReply::Status(401, String::new()));
        let info = postaci_ews::model::AttachmentInfo {
            id: "att1".into(),
            name: "a.txt".into(),
            content_type: None,
            content_id: None,
            size: 7,
            is_inline: false,
            is_item_attachment: false,
        };

        assert!(vm.download_attachment(&crate::mail::items::AttachmentViewModel { info }).await.is_err());

        assert!(std::iter::from_fn(|| events.try_recv().ok()).any(|e| e == MailEvent::PasswordRefused));
    }

    // ---- Reading ahead and the reading cache ----

    async fn three(server: &FakeEwsServer) -> MainViewModel {
        server
            .on("GetFolder", &well_known())
            .on("FindFolder", &inbox_only())
            .on("FindItem", &items(&[("C", true), ("B", true), ("A", true)]));
        let vm = page(server, never_marks());
        vm.initialize().await;
        until(&vm, |s| s.messages.len() == 3 && !s.is_loading_list).await;
        vm
    }

    async fn show(vm: &MainViewModel, index: usize) {
        let id = vm.state().read(|s| s.messages[index].id.id.clone());
        vm.set_selection(&[key(vm, index)]);
        until(vm, |s| !s.is_loading_message && s.current.as_ref().is_some_and(|c| c.detail.item_id.id == id)).await;
        settle().await; // reading ahead settles
    }

    #[tokio::test(start_paused = true)]
    async fn a_message_read_before_shows_again_without_asking_the_server() {
        let server = FakeEwsServer::new();
        let vm = three(&server).await;
        answer_details(&server, 10);
        show(&vm, 0).await;
        show(&vm, 2).await;
        let asked = sent(&server, "GetItem");
        show(&vm, 0).await;
        assert_eq!(sent(&server, "GetItem"), asked);
    }

    #[tokio::test(start_paused = true)]
    async fn the_message_below_is_read_ahead_and_opens_without_a_wait() {
        let server = FakeEwsServer::new();
        let vm = three(&server).await;
        answer_details(&server, 10);
        show(&vm, 0).await;
        assert_eq!(sent(&server, "GetItem"), 2); // itself, then the one under it

        vm.set_selection(&[key(&vm, 1)]);

        assert!(!vm.state().read(|s| s.is_loading_message)); // shown at once, no loading ring
        assert_eq!(current_id(&vm).as_deref(), Some("B"));
        settle().await;
        assert_eq!(sent(&server, "GetItem"), 3); // only the one under it, ahead
    }

    #[tokio::test(start_paused = true)]
    async fn the_message_above_is_read_ahead_too() {
        let server = FakeEwsServer::new();
        let vm = three(&server).await;
        answer_details(&server, 10);
        show(&vm, 2).await;
        let asked = sent(&server, "GetItem");
        vm.set_selection(&[key(&vm, 1)]);
        assert!(!vm.state().read(|s| s.is_loading_message));
        assert_eq!(current_id(&vm).as_deref(), Some("B"));
        assert_eq!(sent(&server, "GetItem"), asked);
    }

    #[tokio::test(start_paused = true)]
    async fn reading_ahead_does_not_mark_the_message_read() {
        let server = FakeEwsServer::new();
        server.on("GetFolder", &well_known()).on("FindFolder", &inbox_only()).on("FindItem", &items(&[("B", true), ("A", false)]));
        let prefs = UserPreferences { mark_as_read: MarkAsReadMode::WhenSelected, conversation_view: false, ..UserPreferences::default() };
        let vm = page(&server, prefs);
        vm.initialize().await;
        until(&vm, |s| s.messages.len() == 2 && !s.is_loading_list).await;
        answer_details(&server, 4);
        show(&vm, 0).await;
        assert_eq!(sent(&server, "GetItem"), 2);
        assert!(!vm.state().read(|s| s.messages[1].is_read));
        assert_eq!(sent(&server, "UpdateItem"), 0);
    }

    #[tokio::test(start_paused = true)]
    async fn a_message_opened_again_takes_the_read_state_it_has_now() {
        let (vm, server) = open_inbox(MarkAsReadMode::WhenSelected).await;
        server.on("UpdateItem", &marked(&["B"]));
        answer_details(&server, 4);
        show(&vm, 0).await;
        until(&vm, |s| s.messages[0].is_read).await;
        show(&vm, 1).await;
        show(&vm, 0).await;
        assert!(vm.state().read(|s| s.messages[0].is_read));
        assert_eq!(sent(&server, "UpdateItem"), 1);
    }

    // ---- Conversations ----

    const NOT_LISTED: &str = r#"<m:GetConversationItemsResponse><m:ResponseMessages><m:GetConversationItemsResponseMessage ResponseClass="Error"><m:MessageText>yok</m:MessageText><m:ResponseCode>ErrorItemNotFound</m:ResponseCode></m:GetConversationItemsResponseMessage></m:ResponseMessages></m:GetConversationItemsResponse>"#;

    const OPENED: &str = r#"<m:Items><t:Message><t:ItemId Id="I2" ChangeKey="k2" /><t:Subject>YNT: Bütçe</t:Subject><t:Body BodyType="HTML">&lt;p&gt;tam metin&lt;/p&gt;</t:Body><t:IsRead>true</t:IsRead></t:Message></m:Items>"#;

    /// The conversation inbox; `listed`: the page's multi-message conversation gets its messages after the page.
    async fn conversation_inbox(server: &FakeEwsServer, listed: bool) -> MainViewModel {
        server
            .on("GetFolder", &well_known())
            .on("FindFolder", &inbox_only())
            .on("FindConversation", CONVERSATIONS)
            .on("GetItem", &summaries())
            .on("GetConversationItems", THREAD) // message counts of the page
            .on("GetConversationItems", if listed { THREAD } else { NOT_LISTED }); // then their messages
        let prefs = UserPreferences { conversation_view: true, mark_as_read: MarkAsReadMode::WhenSelected, ..UserPreferences::default() };
        let vm = page(server, prefs);
        vm.initialize().await;
        until(&vm, |s| s.messages.len() == 2 && !s.is_loading_list).await;
        settle().await;
        vm
    }

    fn open_later(vm: &MainViewModel, conversation: &str) -> tokio::task::JoinHandle<()> {
        let (vm, conversation) = (vm.clone(), conversation.to_owned());
        tokio::spawn(async move { vm.toggle_conversation(&conversation).await })
    }

    #[tokio::test(start_paused = true)]
    async fn conversation_view_lists_threads_and_opens_the_whole_conversation() {
        let server = FakeEwsServer::new();
        let vm = conversation_inbox(&server, true).await;
        vm.state().read(|s| {
            let (first, second) = (&s.messages[0], &s.messages[1]);
            assert_eq!(first.sender(), "Ali Veli, Ayşe Kaya");
            assert_eq!(first.count_text(), "3");
            assert!(!second.has_count());
            assert_eq!(first.preview(), "Rakamlar uygun.");
            assert_eq!(first.id.id, "I2");
            assert_eq!((second.sender(), second.preview()), ("Mehmet".to_owned(), "Tek iletinin önizlemesi".to_owned()));
            assert!(first.can_expand() && !second.can_expand());
            assert_eq!(first.unread_items(), 1);
        });
        assert_eq!(requested_ids(&server.request("GetItem"), "ItemId").len(), 3); // one batch for the page
        assert_eq!(requested_ids(&nth_request(&server, "GetConversationItems", 0), "ConversationId"), ["C1"]);

        server.on("UpdateItem", &marked(&["I1"])).on("GetConversationItems", THREAD).on("GetItem", &ok_body("GetItem", OPENED));
        vm.set_selection(&[key(&vm, 0)]);
        until(&vm, |s| s.current.is_some()).await;
        settle().await;

        // Marking read covers the conversation's items in this folder.
        assert_eq!(requested_ids(&server.request("UpdateItem"), "ItemId"), ["I1", "I2"]);
        assert!(vm.state().read(|s| s.messages[0].is_read));
        // Replies go to the newest message from someone else, not to our own reply.
        assert_eq!(requested_ids(&nth_request(&server, "GetItem", 1), "ItemId"), ["I2"]);
        vm.state().read(|s| {
            let current = s.current.as_ref().unwrap();
            assert!(current.is_thread());
            assert_eq!(current.thread_text(), "Konuşmada 3 ileti");
        });
    }

    #[tokio::test(start_paused = true)]
    async fn opening_a_conversation_lists_its_messages_under_it() {
        let server = FakeEwsServer::new();
        let vm = conversation_inbox(&server, true).await;

        vm.toggle_conversation(&key(&vm, 0)).await;

        assert_eq!(ids(&vm), ["I2", "S1", "I2", "I1", "I3"]);
        vm.state().read(|s| {
            assert!(s.messages[0].is_expanded);
            let children = &s.messages[1..4];
            assert!(children.iter().all(|c| c.parent_id() == Some("C1") && c.indent_width() == 48.0));
            assert_eq!(children.iter().map(|c| c.sender()).collect::<Vec<_>>(), ["Ben", "Ayşe Kaya", "Ali Veli"]);
            assert!(!children[0].show_subject());
        });

        // Toggling a one-message conversation does nothing.
        vm.toggle_conversation(&key(&vm, 4)).await;
        assert_eq!(ids(&vm).len(), 5);
    }

    #[tokio::test(start_paused = true)]
    async fn a_conversation_listed_with_its_messages_opens_without_asking() {
        let server = FakeEwsServer::new();
        let vm = conversation_inbox(&server, true).await;
        let asked = sent(&server, "GetConversationItems");

        vm.toggle_conversation(&key(&vm, 0)).await;

        assert_eq!(ids(&vm), ["I2", "S1", "I2", "I1", "I3"]);
        assert!(vm.state().read(|s| s.messages.iter().all(|m| !m.is_placeholder))); // nothing to wait for
        assert_eq!(sent(&server, "GetConversationItems"), asked);
        // The list waited only for the counts (ids); what a row shows, without bodies, came after.
        assert!(fields(&nth_request(&server, "GetConversationItems", 0)).is_empty());
        let listed = fields(&nth_request(&server, "GetConversationItems", 1));
        assert!(listed.contains(&"item:Preview".to_owned()));
        assert!(!listed.contains(&"item:UniqueBody".to_owned()));
    }

    #[tokio::test(start_paused = true)]
    async fn opening_a_conversation_lists_its_messages_without_their_text() {
        let server = FakeEwsServer::new();
        let vm = conversation_inbox(&server, false).await;
        server.on("GetConversationItems", THREAD);
        vm.toggle_conversation(&key(&vm, 0)).await;
        assert!(vm.state().read(|s| s.messages[0].is_expanded));
        let asked = fields(&last_request(&server, "GetConversationItems"));
        assert!(!asked.contains(&"item:UniqueBody".to_owned()));
        assert!(asked.contains(&"item:Preview".to_owned()));
    }

    #[tokio::test(start_paused = true)]
    async fn a_conversation_opens_at_once_with_stand_ins_until_its_messages_arrive() {
        let server = FakeEwsServer::new();
        let vm = conversation_inbox(&server, false).await;
        server.on_reply("GetConversationItems", later(5, THREAD));

        let opening = open_later(&vm, &key(&vm, 0));
        settle().await;

        vm.state().read(|s| {
            assert!(s.messages[0].is_expanded);
            let stand_ins: Vec<_> = s.messages[1..].iter().take_while(|m| m.parent_id() == Some("C1")).collect();
            assert_eq!(stand_ins.len(), 3); // as many as the conversation has messages
            assert!(stand_ins.iter().all(|m| m.is_placeholder));
            assert_eq!(stand_ins[0].accessible_name(&s.messages[0].summary.received), "İleti yükleniyor");
        });
        vm.set_selection(&[key(&vm, 1)]);
        assert!(vm.state().read(|s| s.selection.is_empty())); // a stand-in can't be chosen

        opening.await.unwrap();
        assert_eq!(ids(&vm), ["I2", "S1", "I2", "I1", "I3"]);
        assert!(vm.state().read(|s| s.messages.iter().all(|m| !m.is_placeholder)));
    }

    #[tokio::test(start_paused = true)]
    async fn a_conversation_opened_while_its_messages_are_coming_waits_for_them_without_asking_again() {
        let server = FakeEwsServer::new();
        server
            .on("GetFolder", &well_known())
            .on("FindFolder", &inbox_only())
            .on("FindConversation", CONVERSATIONS)
            .on("GetItem", &summaries())
            .on("GetConversationItems", THREAD) // the page's counts: the list waits for these only
            .on_reply("GetConversationItems", later(5, THREAD)); // its messages, still on their way
        let vm = page(&server, UserPreferences { conversation_view: true, ..UserPreferences::default() });
        vm.initialize().await;
        until(&vm, |s| s.messages.len() == 2 && !s.is_loading_list).await;

        let opening = open_later(&vm, &key(&vm, 0));
        settle().await;
        assert!(vm.state().read(|s| s.messages[1].is_placeholder));
        opening.await.unwrap();

        assert_eq!(ids(&vm), ["I2", "S1", "I2", "I1", "I3"]);
        assert_eq!(sent(&server, "GetConversationItems"), 2);
    }

    #[tokio::test(start_paused = true)]
    async fn a_conversation_closed_while_loading_stays_closed() {
        let server = FakeEwsServer::new();
        let vm = conversation_inbox(&server, false).await;
        server.on_reply("GetConversationItems", later(5, THREAD));
        let conversation = key(&vm, 0);
        let opening = open_later(&vm, &conversation);
        settle().await;
        vm.toggle_conversation(&conversation).await; // closed again before the messages came
        opening.await.unwrap();

        assert!(!vm.state().read(|s| s.messages[0].is_expanded));
        assert_eq!(ids(&vm), ["I2", "I3"]);
    }

    #[tokio::test(start_paused = true)]
    async fn a_conversation_closed_and_opened_again_is_not_asked_for_again() {
        let server = FakeEwsServer::new();
        let vm = conversation_inbox(&server, false).await;
        server.on("GetConversationItems", THREAD);
        let conversation = key(&vm, 0);
        vm.toggle_conversation(&conversation).await;
        let asked = sent(&server, "GetConversationItems");

        vm.toggle_conversation(&conversation).await; // closed
        assert_eq!(ids(&vm).len(), 2);
        vm.toggle_conversation(&conversation).await; // opened again

        assert!(vm.state().read(|s| s.messages[0].is_expanded));
        assert_eq!(ids(&vm), ["I2", "S1", "I2", "I1", "I3"]);
        assert_eq!(sent(&server, "GetConversationItems"), asked);
    }

    #[tokio::test(start_paused = true)]
    async fn a_conversation_just_read_opens_without_asking_again() {
        let server = FakeEwsServer::new();
        let vm = conversation_inbox(&server, true).await;
        server.on("UpdateItem", &marked(&["I1"])).on("GetConversationItems", THREAD).on("GetItem", &ok_body("GetItem", OPENED));
        vm.set_selection(&[key(&vm, 0)]);
        until(&vm, |s| s.current.is_some()).await;
        let asked = sent(&server, "GetConversationItems");

        vm.toggle_conversation(&key(&vm, 0)).await;

        assert!(vm.state().read(|s| s.messages[0].is_expanded));
        assert_eq!(ids(&vm), ["I2", "S1", "I2", "I1", "I3"]);
        assert_eq!(sent(&server, "GetConversationItems"), asked); // nothing asked again
    }

    async fn open_one(prefs: UserPreferences) -> (FakeEwsServer, MainViewModel) {
        let server = FakeEwsServer::new();
        server.on("GetFolder", &well_known()).on("FindFolder", &inbox_only()).on("FindItem", &items(&[("A", true)]));
        let vm = page(&server, UserPreferences { conversation_view: false, mark_as_read: MarkAsReadMode::Never, ..prefs });
        vm.initialize().await;
        until(&vm, |s| s.messages.len() == 1 && !s.is_loading_list).await;
        answer_details(&server, 5);
        vm.set_selection(&[key(&vm, 0)]);
        until(&vm, |s| s.current.is_some() && !s.is_loading_message).await;
        (server, vm)
    }

    #[tokio::test(start_paused = true)]
    async fn show_pictures_allows_them_for_the_open_message() {
        let (_server, vm) = open_one(UserPreferences::default()).await;
        assert!(!vm.state().read(|s| s.current.as_ref().unwrap().allow_remote_content));
        vm.show_remote_content();
        vm.expand_thread(); // a single message: nothing to open
        vm.state().read(|s| {
            let current = s.current.as_ref().unwrap();
            assert!(current.allow_remote_content);
            assert!(!current.can_expand_thread());
        });
    }

    #[tokio::test(start_paused = true)]
    async fn always_showing_pictures_allows_them_at_once() {
        let (_server, vm) = open_one(UserPreferences { always_show_remote_images: true, ..UserPreferences::default() }).await;
        assert!(vm.state().read(|s| s.current.as_ref().unwrap().allow_remote_content));
    }
}

/// Writing from the mail page: new mail, replies, forwards and drafts (C# `MainViewModel`'s compose commands).
#[cfg(test)]
mod compose_tests {
    use super::*;
    use crate::compose::view_model::ComposeEvent;
    use crate::mail::fixtures::*;
    use crate::preferences::UserPreferences;
    use postaci_ews::fake::{ok_body, FakeEwsServer, FakeReply};

    /// A message with a sender, as the reading pane opens it.
    fn letter(id: &str) -> String {
        ok_body(
            "GetItem",
            &format!(
                r#"<m:Items><t:Message><t:ItemId Id="{id}" ChangeKey="ck2" /><t:Subject>Bütçe</t:Subject><t:From><t:Mailbox><t:Name>Ali Veli</t:Name><t:EmailAddress>ali@sirket.com</t:EmailAddress></t:Mailbox></t:From><t:Body BodyType="HTML">&lt;p&gt;x&lt;/p&gt;</t:Body><t:IsRead>true</t:IsRead></t:Message></m:Items>"#
            ),
        )
    }

    /// The page with the inbox and Drafts, showing `folder` with one message (not opened).
    async fn mailbox(folder: &str) -> (MainViewModel, FakeEwsServer) {
        let server = FakeEwsServer::new();
        server
            .on("GetFolder", &well_known())
            .on("FindFolder", &folders(&[("INBOX", "ROOT", "Gelen Kutusu", 0), ("DRAFTS", "ROOT", "Taslaklar", 0)]))
            .on("FindItem", &items(&[("M", true)]));
        let prefs = UserPreferences { conversation_view: false, ..UserPreferences::default() };
        let vm = page(&server, prefs);
        vm.initialize().await;
        until(&vm, |s| s.messages.len() == 1 && !s.is_loading_list).await;
        if folder != "INBOX" {
            server.on("FindItem", &items(&[("M", true)]));
            vm.select_folder(folder);
            until(&vm, |s| s.selected_folder.as_deref() == Some(folder) && !s.is_loading_list && s.messages.len() == 1).await;
        }
        (vm, server)
    }

    async fn open(vm: &MainViewModel, server: &FakeEwsServer) {
        server.on("GetItem", &letter("M"));
        vm.set_selection(&[key(vm, 0)]);
        until(vm, |s| s.current.is_some()).await;
    }

    #[tokio::test(start_paused = true)]
    async fn replying_starts_from_the_open_message() {
        let (vm, server) = mailbox("INBOX").await;
        open(&vm, &server).await;
        assert!(vm.state().read(MailState::can_respond));
        assert!(!vm.state().read(MailState::can_edit_draft), "only in Drafts");

        let reply = vm.reply().unwrap();
        let s = reply.state().snapshot();
        assert_eq!(s.to, "Ali Veli <ali@sirket.com>; ");
        assert_eq!(s.subject, "YNT: Bütçe");
        assert!(vm.reply_all().is_some() && vm.forward().is_some());
        assert!(vm.edit_draft().is_none());

        // The reply's draft answers the open message.
        server.on("GetItem", &ok_body("GetItem", r#"<m:Items><t:Message><t:ItemId Id="M" ChangeKey="ck3" /></t:Message></m:Items>"#));
        server.on("CreateItem", &ok_body("CreateItem", r#"<m:Items><t:Message><t:ItemId Id="D1" ChangeKey="k1" /></t:Message></m:Items>"#));
        reply.prepare().await;
        assert_eq!(requested_ids(&server.request("CreateItem"), "ReferenceItemId"), ["M"]);
    }

    #[tokio::test(start_paused = true)]
    async fn nothing_to_reply_to_without_an_open_message() {
        let (vm, _server) = mailbox("INBOX").await;
        assert!(!vm.state().read(MailState::can_respond));
        assert!(vm.reply().is_none() && vm.reply_all().is_none() && vm.forward().is_none());
        assert_eq!(vm.new_mail().state().read(|s| s.mode), postaci_ews::model::ComposeMode::New);
    }

    #[tokio::test(start_paused = true)]
    async fn edit_draft_only_in_drafts() {
        let (vm, server) = mailbox("DRAFTS").await;
        open(&vm, &server).await;
        assert!(vm.state().read(MailState::can_edit_draft));
        let draft = vm.edit_draft().unwrap();
        let s = draft.state().snapshot();
        assert!(s.is_editing_draft);
        assert_eq!(s.subject, "Bütçe");
    }

    async fn save_from(folder: &str) -> usize {
        let (vm, server) = mailbox(folder).await;
        let compose = vm.new_mail();
        server
            .on("CreateItem", &ok_body("CreateItem", r#"<m:Items><t:Message><t:ItemId Id="D1" ChangeKey="k1" /></t:Message></m:Items>"#))
            .on("GetItem", &letter("D1"))
            .on("FindItem", &items(&[("M", true), ("D1", true)]));
        let before = sent(&server, "FindItem");
        assert!(compose.save_draft().await);
        settle().await;
        until(&vm, |s| !s.is_loading_list).await;
        sent(&server, "FindItem") - before
    }

    #[tokio::test(start_paused = true)]
    async fn saving_a_draft_refreshes_the_drafts_folder_when_shown() {
        assert_eq!(save_from("DRAFTS").await, 1);
        assert_eq!(save_from("INBOX").await, 0);
    }

    #[tokio::test(start_paused = true)]
    async fn a_refused_password_while_sending_signs_out_once() {
        let (vm, server) = mailbox("INBOX").await;
        let mut events = vm.events();
        let compose = vm.new_mail();
        let mut compose_events = compose.events();
        compose.set_to("ayse@sirket.com");
        compose.set_subject("Merhaba");
        server.on_reply("CreateItem", FakeReply::Status(401, String::new()));
        let before = server.operations().len();

        compose.send().await;
        compose.send().await;
        settle().await;

        assert_eq!(compose_events.try_recv(), Ok(ComposeEvent::PasswordRefused));
        assert!(compose.state().read(|s| s.error_message.is_some()));
        assert_eq!(events.try_recv(), Ok(MailEvent::PasswordRefused));
        assert!(events.try_recv().is_err(), "once");
        assert_eq!(server.operations().len() - before, 1, "nothing more goes to the server");
        assert_eq!(vm.state().read(|s| s.error_message.clone()).as_deref(), Some(text(S::Mail_PasswordRefused)));
    }
}
