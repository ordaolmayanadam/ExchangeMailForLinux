//! A lost connection and new mail (C# `MainViewModel.Connection.cs`, `BackgroundRefreshAsync`, `SendReceiveAsync`,
//! `PollAsync`): a calm line instead of an error while the server cannot be reached, the check for new mail that
//! brings the open list up to date in place, and what a refused password stops.

use super::*;
use postaci_ews::model::{ConversationPage, MailPage, MailboxEvent, MailboxEventKind};

/// Rows the check for new mail looks at, from the top of the list.
const POLL_SIZE: i32 = 25;

/// Same conversation with no new activity.
fn unchanged(a: &ConversationSummary, b: &ConversationSummary) -> bool {
    a.conversation_id == b.conversation_id
        && a.last_delivery == b.last_delivery
        && a.unread_count == b.unread_count
        && a.message_count == b.message_count
        && a.global_message_count == b.global_message_count
}

/// The list narrowed by filters alone, as a check found it.
struct FilteredList {
    filters: MailFilters,
    all_folders: bool,
    open: Option<String>,
    /// Where new mail may be: the open folder; in all folders the inbox and those whose counts changed.
    folders: Vec<FolderViewModel>,
}

impl FilteredList {
    fn shown(s: &MailState, changed: &HashSet<String>) -> Option<FilteredList> {
        if !s.only_filters() || s.is_loading_list {
            return None;
        }
        let folders = if s.search_all_folders {
            let looked_in = |f: &FolderViewModel| f.well_known == WellKnownFolder::Inbox || changed.contains(&f.id);
            search::searched_folders(&s.folders).into_iter().filter(looked_in).collect()
        } else {
            s.selected().cloned().into_iter().collect()
        };
        Some(FilteredList { filters: s.filters, all_folders: s.search_all_folders, open: s.selected_folder.clone(), folders })
    }

    /// Still the list on screen, once the server answered.
    fn is_shown(&self, s: &MailState) -> bool {
        s.only_filters() && !s.is_loading_list && s.filters == self.filters && s.search_all_folders == self.all_folders && s.selected_folder == self.open
    }
}

impl MainViewModel {
    /// Whether streamed changes concern mail folders (and are worth a check). Calendar and contact changes don't; an
    /// empty batch (reported after a reconnect) always does.
    pub fn concerns_mail(&self, events: &[MailboxEvent]) -> bool {
        if events.is_empty() {
            return true;
        }
        self.inner.state.read(|s| {
            let known = |id: &Option<String>| id.as_ref().is_some_and(|id| s.folder(id).is_some());
            events.iter().any(|e| {
                e.kind == MailboxEventKind::NewMail || known(&e.parent_folder_id) || known(&e.old_parent_folder_id) || known(&e.folder_id)
            })
        })
    }

    /// The error bar's ✕ (C# `OnErrorClosed`).
    pub fn dismiss_error(&self) {
        self.inner.state.update(|s| s.error_message = None);
    }

    /// What the page did (C# `ViewModel.StatusText = …`: an attachment saved, where).
    pub fn show_status(&self, text: String) {
        self.inner.state.update(|s| s.status_text = text);
    }

    /// What the page could not do, in the error bar (C# `ViewModel.ErrorMessage = …`).
    pub fn show_error(&self, message: String) {
        self.inner.state.update(|s| s.error_message = Some(message));
    }

    /// Whether the server answers, as the client last saw (the app passes network changes on).
    pub fn set_reachable(&self, reachable: bool) {
        if reachable {
            self.inner.state.update(|s| s.is_offline = false);
        } else {
            self.went_offline();
        }
    }

    /// The server cannot be reached: the page says so quietly, with when it last answered.
    pub(super) fn went_offline(&self) {
        let since = self.client().last_contact().map(|at| {
            let now = self.inner.session.clock.now();
            let local = at.with_timezone(&now.timezone()).naive_local();
            let time = short_time(culture(), local);
            let when = if local.date() == now.naive_local().date() { time } else { format!("{} {time}", day_month(local.date())) };
            fmt(S::Mail_OfflineSince, &[&when])
        });
        self.inner.state.update(|s| {
            s.is_offline = true;
            s.offline_since = since;
        });
    }

    /// The password was refused: said once on the page and to the app (which asks for it again); nothing more is
    /// sent until then.
    pub(super) fn password_refused(&self) {
        self.inner.state.update(|s| s.error_message = Some(text(S::Mail_PasswordRefused).to_owned()));
        let first = !std::mem::replace(&mut self.work().password_told, true);
        if first {
            let _ = self.inner.events.send(MailEvent::PasswordRefused);
        }
    }

    /// An action failed: a refused password is handled as everywhere else (back to signing in), anything else shows
    /// `message` (a lost connection too: that action still did not happen).
    pub(super) fn report_action_error(&self, e: &EwsError, message: String) {
        match e {
            EwsError::PasswordRefused => self.password_refused(),
            _ => self.show_error(message),
        }
    }

    /// The error a failed check left on screen; a check that gets through takes it away again. An action's error
    /// stays: that action still did not happen.
    fn show_check_error(&self, e: &EwsError) {
        // The bar goes with the next check that gets through (after waking, often seconds later): the log keeps it.
        crate::diagnostics::log("Check for new mail", &crate::error_text::kind(e));
        self.show_load_error(e, Some(fmt(S::Mail_SendReceiveFailed, &[&describe(e)])));
        let shown = match e {
            EwsError::Unreachable(_) | EwsError::PasswordRefused => None,
            _ => self.inner.state.read(|s| s.error_message.clone()),
        };
        self.work().check_error = shown;
    }

    fn clear_check_error(&self) {
        let Some(left) = self.work().check_error.take() else { return };
        self.inner.state.update(|s| {
            if s.error_message.as_deref() == Some(left.as_str()) {
                s.error_message = None;
            }
        });
    }

    /// The regular check (and what streamed changes start): counts, new mail in the open list, new inbox mail. Its
    /// failures are quiet; returns the rows added to the open list.
    pub async fn background_refresh(&self) -> usize {
        match self.poll().await {
            Ok(added) => added,
            Err(e) => {
                diagnostics::log("Background refresh", &kind(&e));
                match e {
                    EwsError::Unreachable(_) => self.went_offline(),
                    // Not passing: nothing more is sent until the user signs in again, so they have to know.
                    EwsError::PasswordRefused => self.password_refused(),
                    _ => {}
                }
                0
            }
        }
    }

    /// "Gönder/Al": the same check, but failures show. Mail is sent the moment it is written, so nothing waits to
    /// go; if the folders never loaded, everything loads.
    pub async fn send_receive(&self) {
        if self.inner.state.read(|s| s.folders.is_empty()) {
            self.load_everything().await;
            return;
        }
        if let Err(e) = self.poll().await {
            self.show_check_error(&e);
        }
    }

    /// "Yeniden dene", and what happens when the network comes back or the computer wakes: loads what is missing (the
    /// folders, the open list) or checks for changes.
    pub async fn reconnect(&self) {
        let (no_folders, no_rows) = self.inner.state.read(|s| (s.folders.is_empty(), s.messages.is_empty() && !s.is_loading_list));
        if no_folders {
            self.load_everything().await;
        } else if no_rows {
            let _ = self.spawn_list(true).await;
        } else {
            match self.poll().await {
                Ok(_) => self.inner.state.update(|s| s.is_offline = false),
                Err(e) => self.show_check_error(&e),
            }
        }
    }

    /// The folders never loaded (no connection at start-up): they load, and the inbox opens as at start-up.
    async fn load_everything(&self) {
        self.load_folders().await;
        let first = self.inner.state.read(|s| match s.selected() {
            Some(_) => None,
            None => s.inbox().or(s.folders.first()).map(|f| f.id.clone()),
        });
        match first {
            Some(id) => self.select_folder(&id),
            None if self.folder_id().is_some() => {
                let _ = self.spawn_list(true).await;
            }
            None => {}
        }
    }

    /// One check at a time: a change reported while one runs makes it run once more after.
    async fn poll(&self) -> Result<usize, EwsError> {
        if self.inner.state.read(|s| s.folders.is_empty()) {
            return Ok(0);
        }
        {
            let mut w = self.work();
            if w.polling {
                w.poll_again = true;
                return Ok(0);
            }
            w.polling = true;
        }
        let result = self.poll_once().await;
        let again = {
            let mut w = self.work();
            w.polling = false;
            std::mem::take(&mut w.poll_again)
        };
        if again {
            tokio::spawn(self.refresh_later());
        }
        result
    }

    /// The check once more, as its own task (boxed: the check starts it).
    pub(super) fn refresh_later(&self) -> Pin<Box<dyn std::future::Future<Output = usize> + Send>> {
        let me = self.clone();
        Box::pin(async move { me.background_refresh().await })
    }

    async fn poll_once(&self) -> Result<usize, EwsError> {
        let ids: Vec<String> = self.inner.state.read(|s| s.folders.iter().map(|f| f.id.clone()).collect());
        let counts = self.client().get_folder_counts(&ids).await?;
        let changed_folders: HashSet<String> = self.inner.state.update(|s| {
            let mut changed = HashSet::new();
            for f in &mut s.folders {
                if let Some(c) = counts.get(&f.id) {
                    if (f.unread_count, f.total_count) != (c.unread, c.total) {
                        changed.insert(f.id.clone());
                    }
                    f.unread_count = c.unread;
                    f.total_count = c.total;
                }
            }
            changed
        });
        if self.inner.state.read(|s| s.selected().is_some() && s.is_loading_list) {
            self.work().poll_after_load = true;
        }
        let (open, inbox) = self.inner.state.read(|s| {
            let open = s.selected().filter(|_| !s.is_search_active() && !s.is_loading_list).cloned().map(|f| (f, s.uses_conversations()));
            (open, s.inbox().map(|f| f.id.clone()))
        });
        let still_open = |me: &MainViewModel, folder: &str, conversations: bool| {
            me.inner.state.read(|s| s.selected_folder.as_deref() == Some(folder) && !s.is_loading_list && s.uses_conversations() == conversations)
        };
        let mut added = 0;
        let mut inbox_page: Option<MailPage> = None;
        if let Some((folder, conversations)) = open {
            if conversations {
                let page = self.client().find_conversations(&folder.id, 0, POLL_SIZE).await?;
                let changed: Vec<ConversationSummary> = self.inner.state.read(|s| {
                    page.items
                        .iter()
                        .filter(|c| !s.messages.iter().any(|m| m.parent_id().is_none() && m.conversation.as_ref().is_some_and(|k| unchanged(k, c))))
                        .cloned()
                        .collect()
                });
                let (newest, message_counts) = tokio::join!(self.newest_messages(&changed), self.message_counts(&changed));
                if still_open(self, &folder.id, true) {
                    added = self.merge_conversations(&folder, &page, &newest, &message_counts).await;
                }
            } else {
                let page = self.client().find_items(&folder.id, 0, POLL_SIZE, None).await?;
                if still_open(self, &folder.id, false) {
                    added = self.merge_new_items(&folder, &page);
                }
                if folder.well_known == WellKnownFolder::Inbox {
                    inbox_page = Some(page);
                }
            }
        }
        if let Some(list) = self.inner.state.read(|s| FilteredList::shown(s, &changed_folders)) {
            for folder in &list.folders {
                let page = self.client().find_items(&folder.id, 0, POLL_SIZE, None).await?;
                if self.inner.state.read(|s| list.is_shown(s)) {
                    added += self.merge_filtered(&list, folder, &page);
                }
                if folder.well_known == WellKnownFolder::Inbox {
                    inbox_page = Some(page);
                }
            }
        }
        if let Some(inbox) = inbox {
            let page = match inbox_page {
                Some(page) => page,
                None => self.client().find_items(&inbox, 0, POLL_SIZE, None).await?,
            };
            self.detect_new_inbox_mail(&page);
        }
        self.inner.state.update(|s| s.is_offline = false);
        self.clear_check_error();
        Ok(added)
    }

    /// Rows gone from the server's first page go, if the page covers them (the whole folder, or newer than its
    /// oldest row; older rows may just be on the next page). The open and selected rows stay, so nothing disappears
    /// under the user. In a list of several folders only `folder`'s rows are looked at. Returns how many went.
    fn remove_vanished_rows(&self, folder: &str, listed: &HashSet<String>, whole_folder: bool, oldest: Option<Time>, conversations: bool) -> i32 {
        let gone = self.inner.state.update(|s| {
            let keep: HashSet<String> = s.selection.iter().cloned().chain(s.selected_message.clone()).collect();
            let gone: Vec<String> = s
                .messages
                .iter()
                .filter(|m| m.parent_id().is_none() && !m.is_placeholder && !keep.contains(&m.key()))
                .filter(|m| m.result_folder.as_ref().is_none_or(|f| f.id == folder))
                .filter(|m| {
                    let (id, when) = match (&m.conversation, conversations) {
                        (Some(c), true) => (c.conversation_id.clone(), c.last_delivery),
                        (None, false) => (m.id.id.clone(), m.summary.received),
                        _ => return false,
                    };
                    !listed.contains(&id) && (whole_folder || oldest.is_none_or(|o| when > o))
                })
                .map(MessageItemViewModel::key)
                .collect();
            for key in &gone {
                if let Some(at) = s.row_index(key) {
                    let row = s.messages.remove(at);
                    if let Some(c) = row.conversation.as_ref().filter(|_| row.is_expanded) {
                        s.messages.retain(|m| m.parent_id() != Some(c.conversation_id.as_str())); // its messages leave with it
                    }
                }
            }
            gone.len() as i32
        });
        let mut w = self.work();
        w.next_offset = (w.next_offset - gone).max(0);
        gone
    }

    /// New mail in `folder` that passes the filters goes into the filtered list at its time; read state set elsewhere
    /// follows. Mail that stops passing stays (as when it is read here) until the list loads again. The folder's plain
    /// first page is held against the filters here: the server's search finds mail only once it is indexed, a while
    /// after it arrives.
    fn merge_filtered(&self, list: &FilteredList, folder: &FolderViewModel, page: &MailPage) -> usize {
        let listed: HashSet<String> = page.items.iter().map(|i| i.item_id.id.clone()).collect();
        let gone = self.remove_vanished_rows(&folder.id, &listed, page.is_last_page, page.items.last().map(|i| i.received), false);
        let added = self.inner.state.update(|s| {
            let mut added = 0;
            // Older than the last row while there is more: it comes with its page.
            let reaches = if s.has_more { s.messages.last().map(|m| m.summary.received) } else { None };
            for summary in page.items.iter().rev() {
                if let Some(row) = s.messages.iter_mut().find(|m| m.id.id == summary.item_id.id) {
                    if row.is_read != summary.is_read {
                        row.set_read(summary.is_read);
                        row.id = summary.item_id.clone();
                    }
                    continue;
                }
                if !list.filters.pass(summary) || reaches.is_some_and(|oldest| summary.received < oldest) {
                    continue;
                }
                let mut row = MessageItemViewModel::for_message(summary.clone(), folder.shows_recipients());
                if list.all_folders {
                    row.result_folder = Some(ResultFolder { id: folder.id.clone(), display_name: folder.display_name() });
                }
                let at = s.messages.iter().position(|m| m.summary.received <= summary.received).unwrap_or(s.messages.len());
                s.messages.insert(at, row);
                added += 1;
            }
            s.result_count = s.result_count.map(|n| (n + added - gone).max(0));
            added
        });
        let mut w = self.work();
        w.next_offset += added;
        if let Some(merged) = w.merged.as_mut() {
            merged.shift(&folder.id, added - gone);
        }
        added as usize
    }

    /// New messages go in where the server lists them (on top when they just arrived), read state set elsewhere
    /// follows; rows are updated in place, so the selection and the reading pane stay.
    fn merge_new_items(&self, folder: &FolderViewModel, page: &MailPage) -> usize {
        let listed: HashSet<String> = page.items.iter().map(|i| i.item_id.id.clone()).collect();
        self.remove_vanished_rows(&folder.id, &listed, page.is_last_page, page.items.last().map(|i| i.received), false);
        let added = self.inner.state.update(|s| {
            let mut added = 0;
            let mut index = 0;
            for summary in &page.items {
                match s.messages.iter().position(|m| m.conversation.is_none() && m.id.id == summary.item_id.id) {
                    Some(at) => {
                        index = index.max(at + 1);
                        let row = &mut s.messages[at];
                        // Read or unread in another client (Outlook, OWA, a phone).
                        if row.is_read != summary.is_read {
                            row.set_read(summary.is_read);
                            row.id = summary.item_id.clone();
                        }
                    }
                    None => {
                        s.messages.insert(index, MessageItemViewModel::for_message(summary.clone(), folder.shows_recipients()));
                        index += 1;
                        added += 1;
                    }
                }
            }
            added
        });
        self.work().next_offset += added as i32;
        added
    }

    /// Brings the first conversations up to date: new ones are inserted, ones with new activity get fresh counts and
    /// preview and move up to their place, with the messages opened under them. Rows are updated in place, so the
    /// selected row stays selected.
    async fn merge_conversations(
        &self,
        folder: &FolderViewModel,
        page: &ConversationPage,
        newest: &HashMap<String, MailSummary>,
        counts: &HashMap<String, i32>,
    ) -> usize {
        let listed: HashSet<String> = page.items.iter().map(|c| c.conversation_id.clone()).collect();
        self.remove_vanished_rows(&folder.id, &listed, page.is_last_page, page.items.last().map(|c| c.last_delivery), true);
        let (added, opened, changed_rows) = self.inner.state.update(|s| {
            let (mut added, mut opened, mut changed_rows) = (0, Vec::new(), Vec::new());
            let mut index = 0;
            for fresh in &page.items {
                let id = &fresh.conversation_id;
                let row = MessageItemViewModel::for_conversation(fresh.clone(), folder.shows_recipients(), newest.get(id), counts.get(id).copied());
                let at = s.messages.iter().position(|m| m.parent_id().is_none() && m.conversation.as_ref().is_some_and(|c| &c.conversation_id == id));
                let Some(at) = at else {
                    s.messages.insert(index.min(s.messages.len()), row.clone());
                    changed_rows.push(row);
                    index += 1;
                    added += 1;
                    continue;
                };
                if !s.messages[at].conversation.as_ref().is_some_and(|c| unchanged(c, fresh)) {
                    s.messages[at].update_conversation(&row);
                    changed_rows.push(s.messages[at].clone());
                    if s.messages[at].is_expanded {
                        opened.push((s.messages[at].key(), fresh.clone()));
                    }
                }
                // Moves the row and the messages opened under it to `index`.
                let length = 1 + s.messages[at + 1..].iter().take_while(|m| m.parent_id() == Some(id.as_str())).count();
                if at >= index {
                    if at != index {
                        let moved: Vec<MessageItemViewModel> = s.messages.drain(at..at + length).collect();
                        s.messages.splice(index..index, moved);
                    }
                    index += length;
                }
            }
            (added, opened, changed_rows)
        });
        self.work().next_offset += added as i32;

        // Opened conversations with new activity list their messages again.
        for (key, conversation) in opened {
            if let Ok(thread) = self.client().get_conversation_items(&conversation.conversation_id, Some(&folder.id), false).await {
                self.remember(Some(&folder.id), &conversation, thread.clone());
                let id = conversation.conversation_id.as_str();
                self.inner.state.update(|s| s.messages.retain(|m| m.parent_id() != Some(id)));
                self.show_thread(&key, &thread);
            }
        }
        // New messages in the conversation being read appear in the reading pane too.
        let selected = self.inner.state.read(|s| s.selected_message.clone());
        if let Some(selected) = selected.filter(|k| changed_rows.iter().any(|r| &r.key() == k)) {
            self.start_detail(Some(selected));
        }
        // The other changed conversations are ready to open again without a wait.
        let ready: Vec<MessageItemViewModel> = changed_rows.into_iter().filter(|r| !r.is_expanded).collect();
        self.prefetch_threads(&ready, Some(&folder.id));
        added
    }

    /// Unread mail new in the inbox since the last look goes to the app (for a notification); mail read elsewhere
    /// takes its notification away. The first look only records what is there.
    fn detect_new_inbox_mail(&self, page: &MailPage) {
        let (fresh, read) = {
            let mut w = self.work();
            let Some(known) = w.known_inbox_ids.as_mut() else {
                w.known_inbox_ids = Some(page.items.iter().map(|i| i.item_id.id.clone()).collect());
                return;
            };
            let fresh: Vec<MailSummary> = page.items.iter().filter(|i| known.insert(i.item_id.id.clone()) && !i.is_read).cloned().collect();
            let read: Vec<String> = page.items.iter().filter(|i| i.is_read).map(|i| i.item_id.id.clone()).collect();
            (fresh, read)
        };
        if !fresh.is_empty() {
            let _ = self.inner.events.send(MailEvent::NewMailArrived(fresh));
        }
        if !read.is_empty() {
            let _ = self.inner.events.send(MailEvent::MessagesRead(read));
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::mail::fixtures::*;
    use crate::mail::list::MailFilter;
    use crate::mail::main::{MailEvent, MainViewModel};
    use crate::preferences::{MarkAsReadMode, UserPreferences};
    use postaci_ews::fake::{FakeEwsServer, FakeReply};
    use postaci_ews::model::{MailboxEvent, MailboxEventKind};
    use postaci_ews::transport::TransportError;

    /// `GetFolder` with counts (id, unread, total), as the check for new mail asks for them.
    fn counts(list: &[(&str, i32, i32)]) -> String {
        let messages: String = list
            .iter()
            .map(|(id, unread, total)| {
                format!(
                    r#"<m:GetFolderResponseMessage ResponseClass="Success"><m:ResponseCode>NoError</m:ResponseCode><m:Folders><t:Folder><t:FolderId Id="{id}" /><t:DisplayName>{id}</t:DisplayName><t:TotalCount>{total}</t:TotalCount><t:UnreadCount>{unread}</t:UnreadCount></t:Folder></m:Folders></m:GetFolderResponseMessage>"#
                )
            })
            .collect();
        format!("<m:GetFolderResponse><m:ResponseMessages>{messages}</m:ResponseMessages></m:GetFolderResponse>")
    }

    async fn open(server: &FakeEwsServer) -> MainViewModel {
        server.on("GetFolder", &well_known()).on("FindFolder", &inbox_only()).on("FindItem", &items(&[("B", false), ("A", true)]));
        let prefs = UserPreferences { mark_as_read: MarkAsReadMode::Never, conversation_view: false, ..UserPreferences::default() };
        let vm = page(server, prefs);
        vm.initialize().await;
        until(&vm, |s| s.messages.len() == 2 && !s.is_loading_list).await;
        answer_details(server, 20);
        vm
    }

    async fn show(vm: &MainViewModel, index: usize) {
        vm.set_selection(&[key(vm, index)]);
        until(vm, |s| s.current.is_some() && !s.is_loading_message).await;
    }

    #[tokio::test(start_paused = true)]
    async fn new_mail_arriving_keeps_the_selected_message() {
        let server = FakeEwsServer::new();
        let vm = open(&server).await;
        show(&vm, 1).await; // A
        let mut events = vm.events();
        server.on("GetFolder", &counts(&[("INBOX", 2, 3)])).on("FindItem", &items(&[("N", false), ("B", false), ("A", true)]));

        let added = vm.background_refresh().await;

        assert_eq!(added, 1);
        assert_eq!(ids(&vm), ["N", "B", "A"]);
        vm.state().read(|s| {
            assert_eq!(s.selected_message.as_deref(), Some("A"));
            assert_eq!(s.selection, ["A"]);
            assert_eq!(s.current.as_ref().map(|c| c.detail.item_id.id.as_str()), Some("A"));
            assert_eq!(s.folder("INBOX").unwrap().unread_count, 2);
            assert_eq!(s.status_text, "2 öğe"); // as the list said; the next full load counts again
        });
        let mut arrived = Vec::new();
        while let Ok(e) = events.try_recv() {
            if let MailEvent::NewMailArrived(mail) = e {
                arrived.extend(mail.into_iter().map(|m| m.item_id.id));
            }
        }
        assert_eq!(arrived, ["N"]); // B was there at start: not new
    }

    #[tokio::test(start_paused = true)]
    async fn load_more_keeps_the_selected_message() {
        let server = FakeEwsServer::new();
        server.on("GetFolder", &well_known()).on("FindFolder", &inbox_only()).on("FindItem", &items_page(&[("C", true), ("B", true)], false));
        let vm = page(&server, UserPreferences { mark_as_read: MarkAsReadMode::Never, conversation_view: false, ..UserPreferences::default() });
        vm.initialize().await;
        until(&vm, |s| s.messages.len() == 2 && !s.is_loading_list).await;
        answer_details(&server, 20);
        show(&vm, 1).await;
        server.on("FindItem", &items(&[("A", true)]));

        vm.load_more().await;

        assert_eq!(ids(&vm), ["C", "B", "A"]);
        vm.state().read(|s| {
            assert_eq!(s.selected_message.as_deref(), Some("B"));
            assert_eq!(s.current.as_ref().map(|c| c.detail.item_id.id.as_str()), Some("B"));
        });
    }

    #[tokio::test(start_paused = true)]
    async fn mail_read_or_gone_elsewhere_follows_in_the_list() {
        let server = FakeEwsServer::new();
        let vm = open(&server).await;
        let mut events = vm.events();
        // B read on the phone, A deleted in Outlook.
        server.on("GetFolder", &counts(&[("INBOX", 0, 1)])).on("FindItem", &items(&[("B", true)]));
        vm.background_refresh().await;

        assert_eq!(ids(&vm), ["B"]);
        assert!(vm.state().read(|s| s.messages[0].is_read));
        assert!(matches!(events.try_recv(), Ok(MailEvent::MessagesRead(ids)) if ids == ["B"]));
    }

    #[tokio::test(start_paused = true)]
    async fn a_refused_password_while_connected_stops_everything_and_asks_again() {
        let server = FakeEwsServer::new();
        let vm = open(&server).await;
        let mut events = vm.events();
        server.on_reply("GetFolder", FakeReply::Status(401, String::new()));

        vm.background_refresh().await;
        let sent_after_refusal = server.operations().len();
        vm.background_refresh().await;
        vm.send_receive().await;
        vm.refresh().await;

        assert_eq!(server.operations().len(), sent_after_refusal); // nothing more is sent: the account is not locked
        assert_eq!(vm.state().read(|s| s.error_message.clone()).as_deref(), Some(crate::strings::text(crate::strings::S::Mail_PasswordRefused)));
        let mut refused = 0;
        while let Ok(e) = events.try_recv() {
            if e == MailEvent::PasswordRefused {
                refused += 1;
            }
        }
        assert_eq!(refused, 1);
    }

    #[tokio::test(start_paused = true)]
    async fn the_offline_strip_clears_when_the_server_answers_again() {
        let server = FakeEwsServer::new();
        let vm = open(&server).await;
        for _ in 0..3 {
            server.on_reply("GetFolder", FakeReply::Error(TransportError::Lost("reset".into())));
        }
        vm.background_refresh().await;
        vm.state().read(|s| {
            assert!(s.is_offline);
            assert_eq!(s.error_message, None); // quietly
            assert!(s.offline_detail().starts_with("Son güncelleme "));
        });
        assert_eq!(ids(&vm), ["B", "A"]); // what is on screen stays

        server.on("GetFolder", &counts(&[("INBOX", 1, 2)])).on("FindItem", &items(&[("B", false), ("A", true)]));
        vm.reconnect().await;
        vm.state().read(|s| {
            assert!(!s.is_offline);
            assert_eq!(s.offline_detail(), "");
        });
    }

    #[tokio::test(start_paused = true)]
    async fn send_receive_says_what_went_wrong_and_the_next_check_takes_it_away() {
        let server = FakeEwsServer::new();
        let vm = open(&server).await;
        server.on_reply("GetFolder", FakeReply::Status(500, "boom".into()));
        vm.send_receive().await;
        assert!(vm.state().read(|s| s.error_message.as_deref().is_some_and(|e| e.starts_with("Yeni postalar denetlenemedi: "))));

        server.on("GetFolder", &counts(&[("INBOX", 1, 2)])).on("FindItem", &items(&[("B", false), ("A", true)]));
        vm.background_refresh().await;
        assert_eq!(vm.state().read(|s| s.error_message.clone()), None);
    }

    #[tokio::test]
    async fn a_check_that_fails_is_written_to_the_log() {
        // The bar goes again with the next check that gets through (after waking, often seconds later), so the log is
        // where it can still be read (C# b5bcf5c).
        let server = FakeEwsServer::new();
        let vm = open(&server).await;
        crate::diagnostics::take_test_lines();
        server.on_reply("GetFolder", FakeReply::Status(500, "boom".into()));
        vm.send_receive().await;
        let lines = crate::diagnostics::take_test_lines();
        assert!(lines.iter().any(|l| l.starts_with("Check for new mail: ")), "{lines:?}");
    }

    #[tokio::test(start_paused = true)]
    async fn reconnect_loads_the_folders_that_never_loaded() {
        let server = FakeEwsServer::new();
        server.on("GetFolder", &well_known());
        for _ in 0..3 {
            server.on_reply("FindFolder", FakeReply::Error(TransportError::Lost("reset".into())));
        }
        let vm = page(&server, UserPreferences { conversation_view: false, ..UserPreferences::default() });
        vm.initialize().await;
        assert!(vm.state().read(|s| s.is_offline && s.folders.is_empty()));

        server.on("GetFolder", &well_known()).on("FindFolder", &inbox_only()).on("FindItem", &items(&[("A", true)]));
        vm.reconnect().await;
        until(&vm, |s| s.messages.len() == 1 && !s.is_loading_list).await;
        vm.state().read(|s| {
            assert_eq!(s.selected_folder.as_deref(), Some("INBOX"));
            assert!(!s.is_offline);
        });
    }

    #[tokio::test(start_paused = true)]
    async fn only_mail_changes_call_for_a_check() {
        let server = FakeEwsServer::new();
        let vm = open(&server).await;
        let event = |kind, parent: Option<&str>| MailboxEvent { kind, folder_id: None, parent_folder_id: parent.map(str::to_owned), old_parent_folder_id: None };
        assert!(vm.concerns_mail(&[])); // after a reconnect: something may have been missed
        assert!(vm.concerns_mail(&[event(MailboxEventKind::NewMail, None)]));
        assert!(vm.concerns_mail(&[event(MailboxEventKind::Modified, Some("INBOX"))]));
        assert!(!vm.concerns_mail(&[event(MailboxEventKind::Created, Some("CALENDAR"))]));
    }

    #[tokio::test(start_paused = true)]
    async fn a_new_conversation_comes_in_on_top_and_the_selection_stays() {
        let server = FakeEwsServer::new();
        server
            .on("GetFolder", &well_known())
            .on("FindFolder", &inbox_only())
            .on("FindConversation", CONVERSATIONS)
            .on("GetItem", &summaries())
            .on("GetConversationItems", THREAD)
            .on("GetConversationItems", THREAD);
        let vm = page(&server, UserPreferences { conversation_view: true, mark_as_read: MarkAsReadMode::Never, ..UserPreferences::default() });
        vm.initialize().await;
        until(&vm, |s| s.messages.len() == 2 && !s.is_loading_list).await;
        settle().await;
        vm.select_message(Some(&key(&vm, 1)));
        let selected = key(&vm, 1);

        let fresh = CONVERSATIONS.replacen(
            "<m:Conversations>",
            r#"<m:Conversations><t:Conversation><t:ConversationId Id="C9" /><t:ConversationTopic>Yeni</t:ConversationTopic><t:UniqueSenders><t:String>Zeki</t:String></t:UniqueSenders><t:LastDeliveryTime>2026-10-20T10:30:00Z</t:LastDeliveryTime><t:MessageCount>1</t:MessageCount><t:GlobalMessageCount>1</t:GlobalMessageCount><t:UnreadCount>1</t:UnreadCount><t:ItemIds><t:ItemId Id="I9" /></t:ItemIds></t:Conversation>"#,
            1,
        );
        server.on("GetFolder", &counts(&[("INBOX", 2, 3)])).on("FindConversation", &fresh).on("GetItem", &summaries()).on("FindItem", &items(&[]));
        let added = vm.background_refresh().await;

        assert_eq!(added, 1);
        vm.state().read(|s| {
            assert_eq!(s.messages[0].conversation.as_ref().map(|c| c.conversation_id.as_str()), Some("C9"));
            assert_eq!(s.messages.len(), 3);
            assert_eq!(s.selected_message.as_deref(), Some(selected.as_str()));
        });
    }

    #[tokio::test(start_paused = true)]
    async fn closing_the_error_bar_clears_it() {
        let server = FakeEwsServer::new();
        let vm = open(&server).await;
        vm.state().update(|s| s.error_message = Some("Sunucu meşgul".into()));
        vm.dismiss_error();
        assert_eq!(vm.state().read(|s| s.error_message.clone()), None);
    }

    #[tokio::test]
    async fn the_page_reports_what_it_did_with_an_attachment() {
        let server = FakeEwsServer::new();
        let vm = open(&server).await;
        vm.show_status("Kaydedildi: /tmp/a.pdf".into());
        assert_eq!(vm.state().read(|s| s.status_text.clone()), "Kaydedildi: /tmp/a.pdf");
        vm.show_error("Ek açılamadı".into());
        assert_eq!(vm.state().read(|s| s.error_message.clone()), Some("Ek açılamadı".into()));
    }

    /// `FindItem` with read messages received on 2026-10-20 at these hours (UTC), newest first.
    fn dated(list: &[(&str, u32)], is_last: bool) -> String {
        let rows: String = list
            .iter()
            .map(|(id, hour)| {
                format!(
                    r#"<t:Message><t:ItemId Id="{id}" ChangeKey="ck" /><t:Subject>{id}</t:Subject><t:DateTimeReceived>2026-10-20T{hour:02}:00:00Z</t:DateTimeReceived><t:IsRead>true</t:IsRead></t:Message>"#
                )
            })
            .collect();
        let n = list.len();
        postaci_ews::fake::ok_body(
            "FindItem",
            &format!(r#"<m:RootFolder IndexedPagingOffset="{n}" TotalItemsInView="{}" IncludesLastItemInRange="{is_last}"><t:Items>{rows}</t:Items></m:RootFolder>"#, n + 10),
        )
    }

    #[tokio::test(start_paused = true)]
    async fn a_poll_keeps_older_rows_that_its_first_page_does_not_reach() {
        let server = FakeEwsServer::new();
        server.on("GetFolder", &well_known()).on("FindFolder", &inbox_only()).on("FindItem", &dated(&[("X", 10), ("Y", 9), ("Z", 8)], true));
        let vm = page(&server, UserPreferences { mark_as_read: MarkAsReadMode::Never, conversation_view: false, ..UserPreferences::default() });
        vm.initialize().await;
        until(&vm, |s| s.messages.len() == 3 && !s.is_loading_list).await;
        // The first page now ends at Y: X is gone; Z is older than the page and may simply be on the next one.
        server.on("GetFolder", &counts(&[("INBOX", 0, 3)])).on("FindItem", &dated(&[("W", 11), ("Y", 9)], false));

        vm.background_refresh().await;

        assert_eq!(ids(&vm), ["W", "Y", "Z"]);
    }

    #[tokio::test(start_paused = true)]
    async fn the_open_message_stays_on_screen_when_it_left_the_folder_elsewhere() {
        let server = FakeEwsServer::new();
        let vm = open(&server).await;
        show(&vm, 0).await; // B
        server.on("GetFolder", &counts(&[("INBOX", 0, 1)])).on("FindItem", &items(&[("A", true)]));

        vm.background_refresh().await;

        assert_eq!(ids(&vm), ["B", "A"]);
        vm.state().read(|s| {
            assert_eq!(s.selected_message.as_deref(), Some("B"));
            assert_eq!(s.current.as_ref().map(|c| c.detail.item_id.id.as_str()), Some("B"));
        });
    }

    #[tokio::test(start_paused = true)]
    async fn a_poll_that_finds_the_list_loading_runs_again_once_it_has_loaded() {
        let server = FakeEwsServer::new();
        server
            .on("GetFolder", &well_known())
            .on("FindFolder", &inbox_only())
            .on_reply("FindItem", FakeReply::After(std::time::Duration::from_secs(5), Box::new(FakeReply::Status(200, postaci_ews::fake::envelope(&items(&[("A", true)]))))))
            .on("GetFolder", &counts(&[("INBOX", 0, 1)]))
            .on("FindItem", &items(&[("A", true)])) // the poll's inbox check
            .on("GetFolder", &counts(&[("INBOX", 1, 2)]))
            .on("FindItem", &items(&[("C", false), ("A", true)]));
        let vm = page(&server, UserPreferences { mark_as_read: MarkAsReadMode::Never, conversation_view: false, ..UserPreferences::default() });
        vm.initialize().await;
        settle().await;
        assert!(vm.state().read(|s| s.is_loading_list));

        assert_eq!(vm.background_refresh().await, 0);
        until(&vm, |s| s.messages.len() == 2).await;

        assert_eq!(ids(&vm), ["C", "A"]);
    }

    #[tokio::test(start_paused = true)]
    async fn a_check_cut_off_during_the_secure_handshake_goes_quietly_offline() {
        let server = FakeEwsServer::new();
        let vm = open(&server).await;
        for _ in 0..3 {
            server.on_reply("GetFolder", FakeReply::Error(TransportError::Lost("cut off during the TLS handshake".into())));
        }

        vm.send_receive().await;

        vm.state().read(|s| {
            assert!(s.is_offline);
            assert_eq!(s.error_message, None);
        });
    }

    /// The inbox in conversation view, its two conversations listed (C1 "Bütçe" over C2 "Tek ileti").
    async fn open_conversations(server: &FakeEwsServer) -> MainViewModel {
        server
            .on("GetFolder", &well_known())
            .on("FindFolder", &inbox_only())
            .on("FindConversation", CONVERSATIONS)
            .on("GetItem", &summaries())
            .on("GetConversationItems", THREAD)
            .on("GetConversationItems", THREAD);
        let vm = page(server, UserPreferences { conversation_view: true, mark_as_read: MarkAsReadMode::Never, ..UserPreferences::default() });
        vm.initialize().await;
        until(&vm, |s| s.messages.len() == 2 && !s.is_loading_list).await;
        settle().await;
        vm
    }

    #[tokio::test(start_paused = true)]
    async fn new_mail_is_reported_in_conversation_view_from_the_first_check() {
        let server = FakeEwsServer::new();
        let vm = open_conversations(&server).await;
        let mut events = vm.events();
        // The inbox as the check sees it: a message delivered since the conversations were listed, and older ones.
        server
            .on("GetFolder", &counts(&[("INBOX", 2, 4)]))
            .on("FindConversation", CONVERSATIONS)
            .on("FindItem", &items(&[("N1", false), ("I2", false), ("I1", true)]));

        vm.background_refresh().await;

        let mut arrived = Vec::new();
        while let Ok(e) = events.try_recv() {
            if let MailEvent::NewMailArrived(mail) = e {
                arrived.extend(mail.into_iter().map(|m| m.item_id.id));
            }
        }
        assert_eq!(arrived, ["N1"]); // I2 is unread too, but was already in a listed conversation
    }

    #[tokio::test(start_paused = true)]
    async fn a_poll_takes_out_conversations_deleted_elsewhere() {
        let server = FakeEwsServer::new();
        let vm = open_conversations(&server).await;
        // "Bütçe" was deleted on another device.
        let start = CONVERSATIONS.find("<t:Conversation>").unwrap();
        let end = CONVERSATIONS.find("</t:Conversation>").unwrap() + "</t:Conversation>".len();
        let without_c1 = format!("{}{}", &CONVERSATIONS[..start], &CONVERSATIONS[end..]).replace("<m:TotalConversationsInView>2", "<m:TotalConversationsInView>1");
        server.on("GetFolder", &counts(&[("INBOX", 0, 1)])).on("FindConversation", &without_c1).on("FindItem", &items(&[]));

        vm.background_refresh().await;

        let left: Vec<String> = vm.state().read(|s| s.messages.iter().filter_map(|m| m.conversation.as_ref().map(|c| c.conversation_id.clone())).collect());
        assert_eq!(left, ["C2"]);
    }

    /// `FindItem` with these messages (id, hour received on 2026-10-20 in UTC, read), newest first.
    fn at_hours(list: &[(&str, u32, bool)], is_last: bool) -> String {
        let rows: String = list
            .iter()
            .map(|(id, hour, read)| {
                format!(
                    r#"<t:Message><t:ItemId Id="{id}" ChangeKey="ck" /><t:Subject>{id}</t:Subject><t:DateTimeReceived>2026-10-20T{hour:02}:00:00Z</t:DateTimeReceived><t:IsRead>{read}</t:IsRead></t:Message>"#
                )
            })
            .collect();
        let n = list.len();
        postaci_ews::fake::ok_body(
            "FindItem",
            &format!(
                r#"<m:RootFolder IndexedPagingOffset="{n}" TotalItemsInView="{}" IncludesLastItemInRange="{is_last}"><t:Items>{rows}</t:Items></m:RootFolder>"#,
                if is_last { n } else { n + 10 }
            ),
        )
    }

    /// The folder a `FindItem` looks in.
    fn looked_in(request: &postaci_ews::xml::El) -> String {
        request.descendants().into_iter().find(|d| d.local() == "FolderId").and_then(|d| d.attr_value("Id").map(str::to_owned)).unwrap_or_default()
    }

    /// The inbox with only its unread mail listed: B (10:00) and A (8:00); R (9:00) is read.
    async fn open_unread(server: &FakeEwsServer) -> MainViewModel {
        let vm = open(server).await;
        server.on("FindItem", &at_hours(&[("B", 10, false), ("A", 8, false)], true));
        vm.set_filter(MailFilter::Unread, true);
        until(&vm, |s| !s.is_loading_list && s.result_count == Some(2)).await;
        vm
    }

    #[tokio::test(start_paused = true)]
    async fn new_mail_that_passes_the_filter_comes_into_the_filtered_list() {
        let server = FakeEwsServer::new();
        let vm = open_unread(&server).await;
        show(&vm, 1).await; // A
        // N arrived; M arrived too, but was read elsewhere already.
        server
            .on("GetFolder", &counts(&[("INBOX", 3, 5)]))
            .on("FindItem", &at_hours(&[("N", 12, false), ("M", 11, true), ("B", 10, false), ("R", 9, true), ("A", 8, false)], true));

        assert_eq!(vm.background_refresh().await, 1);

        assert_eq!(ids(&vm), ["N", "B", "A"]);
        vm.state().read(|s| {
            assert_eq!(s.selected_message.as_deref(), Some("A"));
            assert_eq!(s.list_title_detail(), "· Okunmamış · 3 sonuç");
        });
    }

    #[tokio::test(start_paused = true)]
    async fn a_filtered_list_follows_what_happens_elsewhere() {
        let server = FakeEwsServer::new();
        let vm = open_unread(&server).await;
        // B read on the phone: it stays, shown read, as when it is read here. A deleted in Outlook: it goes.
        server.on("GetFolder", &counts(&[("INBOX", 0, 2)])).on("FindItem", &at_hours(&[("B", 10, true), ("R", 9, true)], true));

        assert_eq!(vm.background_refresh().await, 0);

        assert_eq!(ids(&vm), ["B"]);
        vm.state().read(|s| {
            assert!(s.messages[0].is_read);
            assert_eq!(s.result_count, Some(1));
        });
    }

    #[tokio::test(start_paused = true)]
    async fn mail_that_only_the_next_page_shows_waits_for_it() {
        let server = FakeEwsServer::new();
        let vm = open(&server).await;
        server.on("FindItem", &at_hours(&[("B", 10, false)], false));
        vm.set_filter(MailFilter::Unread, true);
        until(&vm, |s| !s.is_loading_list && s.messages.len() == 1).await;
        server.on("GetFolder", &counts(&[("INBOX", 2, 2)])).on("FindItem", &at_hours(&[("B", 10, false), ("A", 8, false)], true));

        assert_eq!(vm.background_refresh().await, 0);
        assert_eq!(ids(&vm), ["B"]); // "Daha fazla" brings A, once
    }

    #[tokio::test(start_paused = true)]
    async fn a_filter_in_all_folders_takes_in_new_mail_from_any_of_them() {
        let server = FakeEwsServer::new();
        server.on("GetFolder", &well_known()).on("FindFolder", &some_folders()).on("FindItem", &items(&[("B", false)]));
        let prefs = UserPreferences { mark_as_read: MarkAsReadMode::Never, conversation_view: false, search_all_folders: true, ..UserPreferences::default() };
        let vm = page(&server, prefs);
        vm.initialize().await;
        until(&vm, |s| s.messages.len() == 1 && !s.is_loading_list).await;
        for _ in 0..4 {
            server.on_fn("FindItem", |request| match looked_in(request).as_str() {
                "INBOX" => at_hours(&[("B", 10, false)], true),
                "routes" => at_hours(&[("K", 8, false)], true),
                _ => at_hours(&[], true),
            });
        }
        vm.set_filter(MailFilter::Unread, true);
        until(&vm, |s| !s.is_loading_list && s.messages.len() == 2).await;
        let before = sent(&server, "FindItem");
        // A rule put P into Projeler; something changed in Deleted Items too, which is not looked in.
        server.on("GetFolder", &counts(&[("INBOX", 1, 10), ("SENT", 0, 10), ("DELETED", 1, 11), ("projects", 1, 11), ("routes", 0, 10)]));
        for _ in 0..2 {
            server.on_fn("FindItem", |request| match looked_in(request).as_str() {
                "INBOX" => at_hours(&[("B", 10, false)], true),
                "projects" => at_hours(&[("P", 9, false), ("Q", 7, true)], true),
                other => panic!("not asked for: {other}"),
            });
        }

        assert_eq!(vm.background_refresh().await, 1);

        assert_eq!(sent(&server, "FindItem") - before, 2); // the inbox, and the folder whose counts changed
        assert_eq!(ids(&vm), ["B", "P", "K"]);
        vm.state().read(|s| {
            assert_eq!(s.messages[1].result_folder.as_ref().map(|f| f.display_name.as_str()), Some("Projeler"));
            assert_eq!(s.result_count, Some(3));
        });
    }
}
