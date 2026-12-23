//! What is done to the selected mail (C# `MainViewModel.Move.cs`, the read and folder commands): read and unread,
//! delete, move and drop on a folder, undo, and a folder's own menu (mark all read, empty).

use super::*;
use crate::mail::folders::emptying;
use crate::mail::move_targets;
use crate::mail::undo::{UndoOffer, UNDO_LASTS};
use postaci_ews::model::{DeleteMode, MeetingResponse, WellKnownFolder};
use std::future::Future;

/// Items moved out of one folder, by the ids they got in the target folder.
pub(super) struct MovedItems {
    from: String,
    ids: Vec<ItemId>,
    unread: i32,
}

/// The last move or delete, for Undo.
pub(super) struct LastMove {
    target: String,
    moves: Vec<MovedItems>,
}

/// Where a row's message is: the folder of a result in all folders, else the open folder.
fn folder_of(s: &MailState, row: &MessageItemViewModel) -> Option<String> {
    row.result_folder.as_ref().map(|f| f.id.clone()).or_else(|| s.selected_folder.clone())
}

impl MainViewModel {
    /// Asks the user before what cannot be undone (deleting for good); nothing is done without an answer.
    pub fn set_confirm<F>(&self, confirm: F)
    where
        F: Fn(Confirmation) -> Pin<Box<dyn Future<Output = bool> + Send>> + Send + Sync + 'static,
    {
        *self.inner.confirm.lock().unwrap_or_else(|e| e.into_inner()) = Some(Arc::new(confirm));
    }

    /// Something can be done to the selection (Delete, Move, Read/Unread).
    pub fn can_act_on_selection(&self) -> bool {
        self.inner.state.read(MailState::has_selection)
    }

    /// Marks the selection read, or unread when all of it is read already.
    pub async fn toggle_read(&self) {
        let mark = self.inner.state.read(MailState::can_mark_read);
        self.set_selection_read(mark, false).await;
    }

    /// Marks the selection read (the unread ones in it).
    pub async fn mark_read(&self) {
        self.set_selection_read(true, true).await;
    }

    /// Marks the selection unread (the read ones in it).
    pub async fn mark_unread(&self) {
        self.set_selection_read(false, true).await;
    }

    async fn set_selection_read(&self, is_read: bool, only_changed: bool) {
        let keys: Vec<String> = self.inner.state.read(|s| {
            s.selected_items().into_iter().filter(|r| !only_changed || r.is_read != is_read).map(MessageItemViewModel::key).collect()
        });
        if keys.is_empty() {
            return;
        }
        if let Err(e) = self.set_read(&keys, is_read).await {
            self.report_action_error(&e, describe(&e));
        }
    }

    /// Deletes the selection: to Deleted Items with Undo, or for good (after asking) when it is in Deleted Items.
    pub async fn delete(&self) {
        let (keys, permanent, deleted) = self.inner.state.read(|s| {
            let rows = s.selected_items();
            let permanent = !rows.is_empty()
                && rows.iter().all(|r| folder_of(s, r).and_then(|f| s.folder(&f)).is_some_and(|f| f.well_known == WellKnownFolder::DeletedItems));
            let deleted = s.folders.iter().find(|f| f.well_known == WellKnownFolder::DeletedItems).map(|f| f.id.clone());
            (rows.into_iter().map(MessageItemViewModel::key).collect::<Vec<_>>(), permanent, deleted)
        });
        if keys.is_empty() {
            return;
        }
        if permanent {
            let title = text(S::Mail_PermanentDeleteTitle).to_owned();
            let question = if keys.len() == 1 {
                text(S::Mail_PermanentDeleteQuestion).to_owned()
            } else {
                fmt(S::Mail_PermanentDeleteManyQuestion, &[&keys.len()])
            };
            let confirm = self.inner.confirm.lock().unwrap_or_else(|e| e.into_inner()).clone();
            let Some(confirm) = confirm else { return };
            if !confirm(Confirmation { title: title.clone(), question, confirm: title }).await {
                return;
            }
            let ids = self.ids_of(&keys);
            let client = self.client().clone();
            self.remove_from_list(&keys, async move { client.delete_items(&ids, DeleteMode::SoftDelete).await }, true).await;
            return;
        }
        // To Deleted Items as a move (what Delete does there anyway): the move gives the items' new ids, for Undo.
        match deleted {
            Some(deleted) => self.move_rows(&keys, &deleted).await,
            None => {
                let ids = self.ids_of(&keys);
                let client = self.client().clone();
                self.remove_from_list(&keys, async move { client.delete_items(&ids, DeleteMode::MoveToDeletedItems).await }, true).await;
            }
        }
    }

    /// Moves the selection to a folder (the Move menu).
    pub async fn move_to(&self, folder_id: &str) {
        let keys: Vec<String> = self.inner.state.read(|s| s.selection.clone());
        self.move_rows(&keys, folder_id).await;
    }

    /// Rows dragged from the list and dropped on a folder move there.
    pub async fn drop_on_folder(&self, keys: &[String], folder_id: &str) {
        self.move_rows(keys, folder_id).await;
    }

    /// The folders the Move menu offers for the open folder, as its lines.
    pub fn move_entries(&self, filter: &str) -> Vec<move_targets::MoveEntry> {
        let recent = self.inner.session.preferences.read(|p| p.recent_move_folders.clone());
        self.inner.state.read(|s| move_targets::entries(&move_targets::all(&s.folders, s.selected_folder.as_deref()), &recent, filter))
    }

    fn ids_of(&self, keys: &[String]) -> Vec<ItemId> {
        self.inner.state.read(|s| keys.iter().filter_map(|k| s.row(k)).flat_map(MessageItemViewModel::item_ids).collect())
    }

    /// Moves rows to a folder and offers to undo it. Rows already there stay.
    async fn move_rows(&self, keys: &[String], target: &str) {
        let plan = self.inner.state.read(|s| {
            let target = s.folder(target)?.clone();
            let rows: Vec<MessageItemViewModel> = keys
                .iter()
                .filter_map(|k| s.row(k))
                .filter(|r| !r.is_placeholder && folder_of(s, r).as_deref() != Some(target.id.as_str()))
                .cloned()
                .collect();
            let from: Vec<(Option<String>, usize, i32)> = rows.iter().map(|r| (folder_of(s, r), r.item_ids().len(), r.unread_items())).collect();
            Some((target, rows, from))
        });
        let Some((target, rows, from)) = plan else { return };
        if rows.is_empty() {
            return;
        }
        let keys: Vec<String> = rows.iter().map(MessageItemViewModel::key).collect();
        let ids: Vec<ItemId> = rows.iter().flat_map(MessageItemViewModel::item_ids).collect();
        let unread: i32 = rows.iter().map(MessageItemViewModel::unread_items).sum();
        let client = self.client().clone();
        let (move_ids, to) = (ids.clone(), target.id.clone());
        let Some(moved) = self.remove_from_list(&keys, async move { client.move_items(&move_ids, &to).await }, true).await else { return };

        self.inner.state.update(|s| {
            if let Some(f) = s.folder_mut(&target.id) {
                f.unread_count += unread;
                f.total_count += ids.len() as i32;
            }
        });
        self.remember_in_inbox(&target.id, &moved.iter().flatten().map(|i| i.id.clone()).collect::<Vec<_>>());
        let is_delete = target.well_known == WellKnownFolder::DeletedItems;
        if !is_delete {
            self.inner.session.preferences.update(|p| p.recent_move_folders = move_targets::remember(&p.recent_move_folders, &target.id));
        }

        // The new ids (in request order, a row's items together), by the folder they came from, for Undo.
        let mut moves: Vec<MovedItems> = Vec::new();
        let mut offset = 0;
        for (folder, count, row_unread) in from {
            let row_ids: Vec<ItemId> = moved.iter().skip(offset).take(count).flatten().cloned().collect();
            offset += count;
            let Some(folder) = folder else { continue };
            match moves.iter_mut().find(|m| m.from == folder) {
                Some(m) => {
                    m.ids.extend(row_ids);
                    m.unread += row_unread;
                }
                None => moves.push(MovedItems { from: folder, ids: row_ids, unread: row_unread }),
            }
        }
        moves.retain(|m| !m.ids.is_empty());
        if moves.is_empty() {
            return;
        }
        let name = target.display_name();
        let text = match (rows.len() == 1, is_delete) {
            (true, true) => fmt(S::Mail_UndoDeleted, &[&rows[0].subject()]),
            (false, true) => fmt(S::Mail_UndoDeletedMany, &[&ids.len()]),
            (true, false) => fmt(S::Mail_UndoMoved, &[&rows[0].subject(), &name]),
            (false, false) => fmt(S::Mail_UndoMovedMany, &[&ids.len(), &name]),
        };
        self.offer_undo(text, LastMove { target: target.id.clone(), moves });
    }

    /// Mail moved into the inbox here is not new mail there.
    fn remember_in_inbox(&self, folder_id: &str, ids: &[String]) {
        if self.inner.state.read(|s| s.folder(folder_id).is_some_and(|f| f.well_known == WellKnownFolder::Inbox))
            && let Some(known) = self.work().known_inbox_ids.as_mut()
        {
            known.extend(ids.iter().cloned());
        }
    }

    /// Takes rows out of the list once `action` (a move or delete on the server) is done; their folders' counts
    /// follow, and what moved into the first row's place is selected, to keep working down the list. None when it
    /// failed (the rows stay and the error shows).
    pub(super) async fn remove_from_list<T>(&self, keys: &[String], action: impl Future<Output = Result<T, EwsError>>, reselect: bool) -> Option<T> {
        let done = match action.await {
            Ok(done) => done,
            Err(e) => {
                self.report_action_error(&e, describe(&e));
                return None;
            }
        };
        let (removed, next) = self.inner.state.update(|s| {
            let first = keys.iter().filter_map(|k| s.row_index(k)).min();
            let mut removed = 0;
            for key in keys {
                let Some(at) = s.row_index(key) else { continue };
                let row = s.messages.remove(at);
                if let Some(c) = row.conversation.as_ref().filter(|_| row.is_expanded) {
                    s.messages.retain(|m| m.parent_id() != Some(c.conversation_id.as_str())); // its messages leave with it
                }
                if let Some(f) = folder_of(s, &row).and_then(|id| s.folder_mut(&id)) {
                    f.unread_count = (f.unread_count - row.unread_items()).max(0);
                }
                removed += 1;
            }
            let next = first.filter(|_| reselect).map(|i| s.messages.get(i.min(s.messages.len().saturating_sub(1))).map(MessageItemViewModel::key));
            (removed, next)
        });
        {
            let mut w = self.work();
            w.next_offset = (w.next_offset - removed).max(0);
        }
        if let Some(next) = next {
            self.select_message(next.as_deref());
        }
        Some(done)
    }

    /// Shows "… taşındı · Geri al" in place of an earlier offer; it goes by itself after a while.
    fn offer_undo(&self, text: String, last: LastMove) {
        let id = {
            let mut w = self.work();
            if let Some(close) = w.undo_close.take() {
                close.abort();
            }
            w.coming_id += 1;
            let id = w.coming_id;
            w.undo = Some((id, last));
            id
        };
        self.inner.state.update(|s| s.undo = Some(UndoOffer { text }));
        let me = self.clone();
        let close = tokio::spawn(async move {
            tokio::time::sleep(UNDO_LASTS).await;
            let ours = {
                let mut w = me.work();
                let ours = w.undo.as_ref().is_some_and(|(i, _)| *i == id);
                if ours {
                    w.undo = None;
                }
                ours
            };
            if ours {
                me.inner.state.update(|s| s.undo = None);
            }
        });
        self.work().undo_close = Some(close.abort_handle());
    }

    /// The undo offer goes (closed, or what it would bring back may be gone).
    pub fn dismiss_undo(&self) {
        {
            let mut w = self.work();
            w.undo = None;
            if let Some(close) = w.undo_close.take() {
                close.abort();
            }
        }
        self.inner.state.update(|s| s.undo = None);
    }

    /// Moves the last moved or deleted mail back where it was, and shows it there again.
    pub async fn undo(&self) {
        let last = self.work().undo.take().map(|(_, last)| last);
        self.dismiss_undo();
        let Some(last) = last else { return };
        let mut restored: HashSet<String> = HashSet::new();
        for m in &last.moves {
            match self.client().move_items(&m.ids, &m.from).await {
                Ok(back) => {
                    let back: Vec<String> = back.into_iter().flatten().map(|i| i.id).collect();
                    self.remember_in_inbox(&m.from, &back);
                    restored.extend(back);
                    let n = m.ids.len() as i32;
                    self.inner.state.update(|s| {
                        if let Some(f) = s.folder_mut(&m.from) {
                            f.total_count += n;
                            f.unread_count += m.unread;
                        }
                        if let Some(f) = s.folder_mut(&last.target) {
                            f.total_count = (f.total_count - n).max(0);
                            f.unread_count = (f.unread_count - m.unread).max(0);
                        }
                    });
                }
                Err(e) => {
                    self.report_action_error(&e, describe(&e));
                    break;
                }
            }
        }
        let _ = self.spawn_list(true).await;
        let row = self.inner.state.read(|s| {
            s.messages.iter().find(|m| m.item_ids().iter().any(|i| restored.contains(&i.id))).map(MessageItemViewModel::key)
        });
        if let Some(row) = row {
            self.select_message(Some(&row));
        }
    }

    /// Marks everything in a folder read on the server; its rows and count follow.
    pub async fn mark_folder_read(&self, folder_id: &str) {
        if let Err(e) = self.client().mark_all_read(folder_id).await {
            self.report_action_error(&e, fmt(S::Mail_MarkAllReadFailed, &[&describe(&e)]));
            return;
        }
        let ids: HashSet<String> = self.inner.state.update(|s| {
            if let Some(f) = s.folder_mut(folder_id) {
                f.unread_count = 0;
            }
            let mut ids = HashSet::new();
            let in_folder: Vec<usize> = (0..s.messages.len())
                .filter(|&i| {
                    let m = &s.messages[i];
                    !m.is_placeholder && !m.is_read && folder_of(s, m).as_deref() == Some(folder_id)
                })
                .collect();
            for i in in_folder {
                ids.extend(s.messages[i].item_ids().into_iter().map(|id| id.id));
                s.messages[i].set_read(true);
            }
            ids
        });
        self.set_known_threads_read(&ids, true);
        if !ids.is_empty() {
            let mut list: Vec<String> = ids.into_iter().collect();
            list.sort();
            let _ = self.inner.events.send(MailEvent::MessagesRead(list));
        }
    }

    /// Empties a folder (the view asks first): into Deleted Items, or for good with its subfolders, as
    /// `folders::emptying` says. Undo is no longer offered, as what it would bring back may be gone or moved on.
    pub async fn empty_folder(&self, folder_id: &str) {
        let Some((mode, had_subfolders, reload)) = self.inner.state.read(|s| {
            let at = s.folders.iter().position(|f| f.id == folder_id)?;
            let folder = &s.folders[at];
            let mode = emptying(&s.folders, folder_id)?;
            let had = mode != DeleteMode::MoveToDeletedItems && s.folders.get(at + 1).is_some_and(|next| next.depth > folder.depth);
            // The open list may have its mail: in a search, in a conversation, or moved to the open Deleted Items.
            let open = s.selected().is_some_and(|f| f.id == folder_id || f.well_known == WellKnownFolder::DeletedItems);
            Some((mode, had, open || s.is_search_active() || s.is_conversation_view))
        }) else {
            return;
        };
        if let Err(e) = self.client().empty_folder(folder_id, mode).await {
            self.report_action_error(&e, fmt(S::Mail_EmptyFolderFailed, &[&describe(&e)]));
            return;
        }
        self.dismiss_undo();
        self.inner.state.update(|s| {
            let Some(f) = s.folder_mut(folder_id) else { return };
            let (unread, total) = (std::mem::take(&mut f.unread_count), std::mem::take(&mut f.total_count));
            if mode == DeleteMode::MoveToDeletedItems
                && let Some(deleted) = s.folders.iter_mut().find(|f| f.well_known == WellKnownFolder::DeletedItems)
            {
                deleted.unread_count += unread;
                deleted.total_count += total;
            }
        });
        if had_subfolders {
            // Reloading keeps the open folder; one that was emptied away opens the folder that held it.
            self.load_folders().await;
            if self.folder_id().is_none() {
                self.select_folder(folder_id);
            }
        } else if reload {
            let _ = self.spawn_list(true).await;
        }
    }
}

/// Holds the meeting band's one command while it runs; dropping it lets the next one start.
struct Answering(MainViewModel);

impl Drop for Answering {
    fn drop(&mut self) {
        self.0.work().answering_meeting = false;
        self.0.inner.state.update(|s| s.is_answering_meeting = false);
    }
}

/// The meeting band's commands (C# `MainViewModel.RespondToMeetingAsync`, `RemoveFromCalendarAsync`).
impl MainViewModel {
    /// Starts a band command unless one is under way: a double click sends one answer.
    fn begin_answering(&self) -> Option<Answering> {
        {
            let mut work = self.work();
            if work.answering_meeting {
                return None;
            }
            work.answering_meeting = true;
        }
        self.inner.state.update(|s| s.is_answering_meeting = true);
        Some(Answering(self.clone()))
    }

    /// Answers the open invitation. Exchange moves an answered invitation to Deleted Items: a plain message row
    /// leaves the list; a conversation row (the invitation was one of its messages) is read again instead.
    pub async fn respond_to_meeting(&self, response: MeetingResponse) {
        let open = self.inner.state.read(|s| {
            let row = s.selected_message.as_deref().and_then(|k| s.row(k)).cloned();
            s.is_meeting_request().then_some(()).and(row).zip(s.current.as_ref().map(|c| c.detail.item_id.clone()))
        });
        let Some((row, current)) = open else { return };
        let Some(_answering) = self.begin_answering() else { return };
        if row.conversation.is_none() {
            let key = row.key();
            let reselect = self.inner.state.read(|s| s.selection.contains(&key));
            let answered = self.remove_from_list(&[key], self.client().respond_to_meeting(&row.id, response, true), reselect).await;
            if answered.is_none() {
                return;
            }
        } else {
            if let Err(e) = self.client().respond_to_meeting(&current, response, true).await {
                self.report_action_error(&e, describe(&e));
                return;
            }
            let _ = self.spawn_list(true).await;
        }
        let sent = match response {
            MeetingResponse::Accept => S::Meeting_Accepted,
            MeetingResponse::Tentative => S::Meeting_TentativeSent,
            MeetingResponse::Decline => S::Meeting_Declined,
        };
        self.inner.state.update(|s| s.status_text = text(sent).to_owned());
    }

    /// Takes the open cancellation's meeting off the calendar (nothing is sent to the organizer). The band then says
    /// it is removed; if Exchange also moves the cancellation away, the next refresh takes its row off the list.
    pub async fn remove_from_calendar(&self) {
        let open = self.inner.state.read(|s| s.can_remove_from_calendar().then(|| s.current.as_ref().map(|c| c.detail.item_id.clone())).flatten());
        let Some(current) = open else { return };
        let Some(_answering) = self.begin_answering() else { return };
        if let Err(e) = self.client().remove_meeting_from_calendar(&current).await {
            self.report_action_error(&e, describe(&e));
            return;
        }
        self.inner.state.update(|s| {
            // Still the same message open: its band says so.
            if s.current.as_ref().is_some_and(|c| c.detail.item_id.id == current.id)
                && let Some(band) = s.invitation.as_mut()
            {
                band.mark_removed_from_calendar();
            }
            s.status_text = text(S::Meeting_RemovedFromCalendar).to_owned();
        });
    }

    /// "Yanıtı değiştir": the answer buttons are back.
    pub fn change_response(&self) {
        self.inner.state.update(|s| {
            if let Some(band) = s.invitation.as_mut() {
                band.change_response();
            }
        });
    }

    /// "Takvimde göster": the app opens the calendar on the meeting.
    pub fn show_in_calendar(&self) {
        let Some((item_id, start)) = self.inner.state.read(|s| s.invitation.as_ref().map(|b| (b.calendar_item_id(), b.calendar_start()))) else { return };
        let _ = self.inner.events.send(MailEvent::ShowInCalendar { item_id, start });
    }
}

#[cfg(test)]
mod tests {
    use crate::mail::fixtures::*;
    use crate::mail::main::{Confirmation, MainViewModel};
    use crate::preferences::{MarkAsReadMode, UserPreferences};
    use postaci_ews::fake::{ok_body, FakeEwsServer};
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    fn moved(ids: &[&str]) -> String {
        let messages: String = ids
            .iter()
            .map(|id| {
                format!(
                    r#"<m:MoveItemResponseMessage ResponseClass="Success"><m:ResponseCode>NoError</m:ResponseCode><m:Items><t:Message><t:ItemId Id="{id}" ChangeKey="mv" /></t:Message></m:Items></m:MoveItemResponseMessage>"#
                )
            })
            .collect();
        format!("<m:MoveItemResponse><m:ResponseMessages>{messages}</m:ResponseMessages></m:MoveItemResponse>")
    }

    fn mail_folders() -> String {
        folders(&[
            ("INBOX", "ROOT", "Gelen Kutusu", 1),
            ("SENT", "ROOT", "Gönderilmiş Öğeler", 0),
            ("DELETED", "ROOT", "Silinmiş Öğeler", 2),
            ("invoices", "ROOT", "Faturalar", 0),
        ])
    }

    /// The inbox with B (unread) over A (read) and C (read), messages not conversations, never marked read by itself.
    async fn open(server: &FakeEwsServer) -> MainViewModel {
        server.on("GetFolder", &well_known()).on("FindFolder", &mail_folders()).on("FindItem", &items(&[("B", false), ("A", true), ("C", true)]));
        let prefs = UserPreferences { mark_as_read: MarkAsReadMode::Never, conversation_view: false, ..UserPreferences::default() };
        let vm = page(server, prefs);
        vm.initialize().await;
        until(&vm, |s| s.messages.len() == 3 && !s.is_loading_list).await;
        answer_details(server, 20);
        vm
    }

    fn select(vm: &MainViewModel, indexes: &[usize]) {
        vm.set_selection(&indexes.iter().map(|i| key(vm, *i)).collect::<Vec<_>>());
    }

    fn target_of(request: &postaci_ews::xml::El) -> String {
        let to = request.descendants().into_iter().find(|d| d.local() == "ToFolderId").unwrap();
        to.descendants().into_iter().find_map(|d| d.attr_value("Id").map(str::to_owned)).unwrap()
    }

    fn unread(vm: &MainViewModel, folder: &str) -> i32 {
        vm.state().read(|s| s.folder(folder).unwrap().unread_count)
    }

    #[tokio::test(start_paused = true)]
    async fn toggle_read_marks_the_selection_read_or_all_read_unread() {
        let server = FakeEwsServer::new();
        let vm = open(&server).await;
        server.on("UpdateItem", &marked(&["B", "A"])).on("UpdateItem", &marked(&["B", "A"]));
        select(&vm, &[0, 1]);
        assert!(vm.state().read(|s| s.can_mark_read() && s.can_mark_unread()));

        vm.toggle_read().await; // one is unread: all read
        assert!(vm.state().read(|s| s.messages[0].is_read && s.messages[1].is_read));
        assert_eq!(requested_ids(&server.request("UpdateItem"), "ItemId"), ["B", "A"]);
        assert_eq!(unread(&vm, "INBOX"), 0);

        vm.toggle_read().await; // all read: all unread
        assert!(vm.state().read(|s| !s.messages[0].is_read && !s.messages[1].is_read));
        assert_eq!(unread(&vm, "INBOX"), 2);
    }

    #[tokio::test(start_paused = true)]
    async fn mark_read_and_unread_send_only_the_rows_that_change() {
        let server = FakeEwsServer::new();
        let vm = open(&server).await;
        server.on("UpdateItem", &marked(&["A", "C"]));
        select(&vm, &[0, 1, 2]);
        vm.mark_unread().await;
        assert_eq!(requested_ids(&server.request("UpdateItem"), "ItemId"), ["A", "C"]);
        assert!(vm.state().read(|s| s.messages.iter().all(|m| !m.is_read)));
        assert!(!vm.state().read(|s| s.can_mark_unread()));
    }

    #[tokio::test(start_paused = true)]
    async fn a_move_can_be_undone() {
        let server = FakeEwsServer::new();
        let vm = open(&server).await;
        server.on("MoveItem", &moved(&["A2"]));
        select(&vm, &[1]);

        vm.move_to("invoices").await;

        assert_eq!(ids(&vm), ["B", "C"]);
        assert_eq!(target_of(&server.request("MoveItem")), "invoices");
        assert_eq!(vm.state().read(|s| s.undo.as_ref().map(|u| u.text.clone())).as_deref(), Some("“A”, Faturalar klasörüne taşındı"));
        assert_eq!(vm.session().preferences.read(|p| p.recent_move_folders.clone()), ["invoices"]);
        // The row in A's place is selected, to keep working down the list.
        assert_eq!(vm.state().read(|s| s.selected_message.clone()).as_deref(), Some("C"));

        server.on("MoveItem", &moved(&["A3"])).on("FindItem", &items(&[("B", false), ("A3", true), ("C", true)]));
        vm.undo().await;

        let back = server.requests().into_iter().filter(|r| r.name == "MoveItem").nth(1).unwrap();
        assert_eq!(target_of(&back), "INBOX");
        assert_eq!(requested_ids(&back, "ItemId"), ["A2"]);
        assert_eq!(ids(&vm), ["B", "A3", "C"]);
        vm.state().read(|s| {
            assert_eq!(s.selected_message.as_deref(), Some("A3"));
            assert!(s.undo.is_none());
        });
    }

    #[tokio::test(start_paused = true)]
    async fn a_delete_can_be_undone() {
        let server = FakeEwsServer::new();
        let vm = open(&server).await;
        server.on("MoveItem", &moved(&["B2", "A2"]));
        select(&vm, &[0, 1]);

        vm.delete().await;

        assert_eq!(target_of(&server.request("MoveItem")), "DELETED");
        assert_eq!(ids(&vm), ["C"]);
        assert_eq!(vm.state().read(|s| s.undo.as_ref().map(|u| u.text.clone())).as_deref(), Some("2 ileti silindi"));
        assert!(vm.session().preferences.read(|p| p.recent_move_folders.is_empty())); // Deleted Items is not offered by Move
        assert_eq!(unread(&vm, "INBOX"), 0);
        assert_eq!(unread(&vm, "DELETED"), 3);

        server.on("MoveItem", &moved(&["B3", "A3"])).on("FindItem", &items(&[("B3", false), ("A3", true), ("C", true)]));
        vm.undo().await;
        let back = server.requests().into_iter().filter(|r| r.name == "MoveItem").nth(1).unwrap();
        assert_eq!(target_of(&back), "INBOX");
        assert_eq!(requested_ids(&back, "ItemId"), ["B2", "A2"]);
        assert_eq!(unread(&vm, "INBOX"), 1);
        assert_eq!(unread(&vm, "DELETED"), 2);
    }

    #[tokio::test(start_paused = true)]
    async fn deleting_in_deleted_items_asks_before_hard_delete() {
        let server = FakeEwsServer::new();
        let vm = open(&server).await;
        server.on("FindItem", &items(&[("X", true), ("Y", true)]));
        vm.select_folder("DELETED");
        until(&vm, |s| !s.is_loading_list && s.messages.len() == 2).await;
        select(&vm, &[0]);

        // Nobody to ask: nothing is deleted.
        vm.delete().await;
        assert_eq!(sent(&server, "DeleteItem"), 0);

        let asked: Arc<Mutex<Vec<Confirmation>>> = Arc::default();
        let answer = Arc::new(Mutex::new(false));
        let (log, reply) = (asked.clone(), answer.clone());
        vm.set_confirm(move |c| {
            log.lock().unwrap().push(c);
            let yes = *reply.lock().unwrap();
            Box::pin(async move { yes })
        });
        vm.delete().await; // "Vazgeç"
        assert_eq!(sent(&server, "DeleteItem"), 0);
        assert_eq!(ids(&vm), ["X", "Y"]);

        *answer.lock().unwrap() = true;
        server.on("DeleteItem", &ok_body("DeleteItem", ""));
        vm.delete().await;
        assert_eq!(server.request("DeleteItem").attr_value("DeleteType"), Some("SoftDelete"));
        assert_eq!(ids(&vm), ["Y"]);
        assert!(vm.state().read(|s| s.undo.is_none())); // gone for good: nothing to undo

        let asked = asked.lock().unwrap();
        assert_eq!(asked.len(), 2);
        assert_eq!(asked[0].title, "Kalıcı olarak sil");
        assert_eq!(asked[0].question, "Bu ileti kalıcı olarak silinecek. Devam edilsin mi?");
        assert_eq!(asked[0].confirm, "Kalıcı olarak sil");
    }

    #[tokio::test(start_paused = true)]
    async fn undo_after_switching_folder_still_restores() {
        let server = FakeEwsServer::new();
        let vm = open(&server).await;
        server.on("MoveItem", &moved(&["A2"])).on("FindItem", &items(&[("S", true)]));
        select(&vm, &[1]);
        vm.move_to("invoices").await;
        vm.select_folder("SENT");
        until(&vm, |s| !s.is_loading_list && s.messages.len() == 1).await;

        server.on("MoveItem", &moved(&["A3"])).on("FindItem", &items(&[("S", true)]));
        vm.undo().await;

        let back = server.requests().into_iter().filter(|r| r.name == "MoveItem").nth(1).unwrap();
        assert_eq!(target_of(&back), "INBOX");
        assert_eq!(requested_ids(&back, "ItemId"), ["A2"]);
        assert_eq!(vm.state().read(|s| s.selected_folder.clone()).as_deref(), Some("SENT"));
        assert_eq!(vm.state().read(|s| s.error_message.clone()), None);
    }

    #[tokio::test(start_paused = true)]
    async fn the_undo_offer_closes_by_itself() {
        let server = FakeEwsServer::new();
        let vm = open(&server).await;
        server.on("MoveItem", &moved(&["A2"]));
        select(&vm, &[1]);
        vm.move_to("invoices").await;
        tokio::time::sleep(Duration::from_secs(9)).await;
        assert!(vm.state().read(|s| s.undo.is_some()));
        tokio::time::sleep(Duration::from_secs(2)).await;
        assert!(vm.state().read(|s| s.undo.is_none()));
        vm.undo().await; // too late: nothing is moved back
        assert_eq!(sent(&server, "MoveItem"), 1);
    }

    #[tokio::test(start_paused = true)]
    async fn rows_dropped_on_a_folder_move_there() {
        let server = FakeEwsServer::new();
        let vm = open(&server).await;
        server.on("MoveItem", &moved(&["C2"]));

        vm.drop_on_folder(&[key(&vm, 2)], "INBOX").await; // its own folder: nothing happens
        assert_eq!(sent(&server, "MoveItem"), 0);

        vm.drop_on_folder(&[key(&vm, 2)], "invoices").await;
        assert_eq!(target_of(&server.request("MoveItem")), "invoices");
        assert_eq!(ids(&vm), ["B", "A"]);
        assert!(vm.state().read(|s| s.undo.is_some()));
    }

    #[tokio::test(start_paused = true)]
    async fn a_failed_move_keeps_the_rows_and_says_so() {
        let server = FakeEwsServer::new();
        let vm = open(&server).await;
        server.on_reply("MoveItem", postaci_ews::fake::FakeReply::Status(500, "boom".into()));
        select(&vm, &[1]);
        vm.move_to("invoices").await;
        assert_eq!(ids(&vm).len(), 3);
        vm.state().read(|s| {
            assert!(s.error_message.is_some());
            assert!(s.undo.is_none());
        });
    }

    #[tokio::test(start_paused = true)]
    async fn marking_a_folder_read_marks_its_rows_and_count() {
        let server = FakeEwsServer::new();
        let vm = open(&server).await;
        server.on("MarkAllItemsAsRead", &ok_body("MarkAllItemsAsRead", ""));
        let mut events = vm.events();
        vm.mark_folder_read("INBOX").await;
        assert_eq!(unread(&vm, "INBOX"), 0);
        assert!(vm.state().read(|s| s.messages.iter().all(|m| m.is_read)));
        assert!(matches!(events.try_recv(), Ok(crate::mail::main::MailEvent::MessagesRead(ids)) if ids == ["B"]));
    }

    #[tokio::test(start_paused = true)]
    async fn emptying_deleted_items_clears_it_and_ends_undo() {
        let server = FakeEwsServer::new();
        let vm = open(&server).await;
        server.on("MoveItem", &moved(&["A2"]));
        select(&vm, &[1]);
        vm.delete().await;
        assert!(vm.state().read(|s| s.undo.is_some()));

        server.on("EmptyFolder", &ok_body("EmptyFolder", ""));
        vm.empty_folder("DELETED").await;
        vm.state().read(|s| {
            assert!(s.undo.is_none());
            assert_eq!(s.folder("DELETED").unwrap().unread_count, 0);
            assert_eq!(s.folder("DELETED").unwrap().total_count, 0);
        });

        assert_eq!(server.request("EmptyFolder").attr_value("DeleteType"), Some("SoftDelete"));

        vm.empty_folder("INBOX").await; // never the inbox
        assert_eq!(sent(&server, "EmptyFolder"), 1);
    }

    #[tokio::test(start_paused = true)]
    async fn emptying_another_folder_moves_its_mail_to_deleted_items() {
        let server = FakeEwsServer::new();
        let vm = open(&server).await;
        vm.state().update(|s| {
            let f = s.folder_mut("invoices").unwrap();
            (f.unread_count, f.total_count) = (3, 7);
        });
        let deleted = |vm: &MainViewModel| vm.state().read(|s| s.folder("DELETED").map(|f| (f.unread_count, f.total_count)).unwrap());
        let before = deleted(&vm);

        server.on("EmptyFolder", &ok_body("EmptyFolder", ""));
        vm.empty_folder("invoices").await;

        let request = server.request("EmptyFolder");
        assert_eq!((request.attr_value("DeleteType"), request.attr_value("DeleteSubFolders")), (Some("MoveToDeletedItems"), Some("false")));
        assert_eq!(vm.state().read(|s| s.folder("invoices").map(|f| (f.unread_count, f.total_count)).unwrap()), (0, 0));
        assert_eq!(deleted(&vm), (before.0 + 3, before.1 + 7));
    }

    #[tokio::test(start_paused = true)]
    async fn a_folder_that_could_not_be_emptied_keeps_its_counts() {
        let server = FakeEwsServer::new();
        let vm = open(&server).await;
        vm.state().update(|s| s.folder_mut("SENT").unwrap().total_count = 4);
        server.on_reply("EmptyFolder", postaci_ews::fake::FakeReply::Status(500, "boom".into()));
        vm.empty_folder("SENT").await;
        vm.state().read(|s| {
            assert!(s.error_message.is_some());
            assert_eq!(s.folder("SENT").unwrap().total_count, 4);
        });
    }

    const GONE: &str = r#"<m:ResponseCode>ErrorItemNotFound</m:ResponseCode><m:MessageText>The specified object was not found in the store.</m:MessageText>"#;

    #[tokio::test(start_paused = true)]
    async fn deleting_a_message_already_gone_elsewhere_just_takes_its_row_out() {
        let server = FakeEwsServer::new();
        let vm = open(&server).await;
        server.on(
            "MoveItem",
            &format!(
                r#"<m:MoveItemResponse><m:ResponseMessages><m:MoveItemResponseMessage ResponseClass="Error">{GONE}</m:MoveItemResponseMessage><m:MoveItemResponseMessage ResponseClass="Success"><m:ResponseCode>NoError</m:ResponseCode><m:Items><t:Message><t:ItemId Id="A2" ChangeKey="mv" /></t:Message></m:Items></m:MoveItemResponseMessage></m:ResponseMessages></m:MoveItemResponse>"#
            ),
        );
        select(&vm, &[0, 1]);

        vm.delete().await;

        assert_eq!(ids(&vm), ["C"]);
        assert_eq!(vm.state().read(|s| s.error_message.clone()), None);
    }

    #[tokio::test(start_paused = true)]
    async fn marking_a_message_already_gone_elsewhere_is_not_an_error() {
        let server = FakeEwsServer::new();
        let vm = open(&server).await;
        server.on(
            "UpdateItem",
            &format!(
                r#"<m:UpdateItemResponse><m:ResponseMessages><m:UpdateItemResponseMessage ResponseClass="Error">{GONE}</m:UpdateItemResponseMessage><m:UpdateItemResponseMessage ResponseClass="Success"><m:ResponseCode>NoError</m:ResponseCode><m:Items><t:Message><t:ItemId Id="C" ChangeKey="c2" /></t:Message></m:Items></m:UpdateItemResponseMessage></m:ResponseMessages></m:UpdateItemResponse>"#
            ),
        );
        select(&vm, &[1, 2]); // A and C, both read

        vm.mark_unread().await;

        vm.state().read(|s| {
            assert_eq!(s.error_message, None);
            assert_eq!(s.messages[2].id.change_key.as_deref(), Some("c2")); // the change keys still match their rows
            assert!(!s.messages[2].is_read);
        });
    }

    #[tokio::test(start_paused = true)]
    async fn an_action_that_fails_without_a_connection_still_says_so() {
        let server = FakeEwsServer::new();
        let vm = open(&server).await;
        server.on_reply("MarkAllItemsAsRead", postaci_ews::fake::FakeReply::Error(postaci_ews::transport::TransportError::Lost("reset".into())));

        vm.mark_folder_read("INBOX").await;

        assert!(vm.state().read(|s| s.error_message.is_some())); // it did not happen
        assert_eq!(unread(&vm, "INBOX"), 1);
    }

    #[tokio::test(start_paused = true)]
    async fn a_refused_password_met_by_an_action_asks_for_it_again() {
        let server = FakeEwsServer::new();
        let vm = open(&server).await;
        let mut events = vm.events();
        server.on_reply("MarkAllItemsAsRead", postaci_ews::fake::FakeReply::Status(401, String::new()));
        server.on_reply("UpdateItem", postaci_ews::fake::FakeReply::Status(401, String::new()));

        vm.mark_folder_read("INBOX").await;
        select(&vm, &[0]);
        vm.mark_unread().await;

        let refused = std::iter::from_fn(|| events.try_recv().ok()).filter(|e| *e == crate::mail::main::MailEvent::PasswordRefused).count();
        assert_eq!(refused, 1);
        assert_eq!(vm.state().read(|s| s.error_message.clone()).as_deref(), Some(crate::strings::text(crate::strings::S::Mail_PasswordRefused)));
    }

    #[tokio::test(start_paused = true)]
    async fn mail_brought_back_to_the_inbox_is_not_new_mail() {
        let server = FakeEwsServer::new();
        let vm = open(&server).await;
        server.on("MoveItem", &moved(&["B2"]));
        select(&vm, &[0]); // B, unread
        vm.delete().await;
        server.on("MoveItem", &moved(&["B3"])).on("FindItem", &items(&[("B3", false), ("A", true), ("C", true)]));
        vm.undo().await;
        settle().await;
        let mut events = vm.events();
        let counts = r#"<m:GetFolderResponse><m:ResponseMessages><m:GetFolderResponseMessage ResponseClass="Success"><m:ResponseCode>NoError</m:ResponseCode><m:Folders><t:Folder><t:FolderId Id="INBOX" /><t:DisplayName>INBOX</t:DisplayName><t:TotalCount>3</t:TotalCount><t:UnreadCount>1</t:UnreadCount></t:Folder></m:Folders></m:GetFolderResponseMessage></m:ResponseMessages></m:GetFolderResponse>"#;
        server.on("GetFolder", counts).on("FindItem", &items(&[("B3", false), ("A", true), ("C", true)]));

        vm.background_refresh().await;

        while let Ok(e) = events.try_recv() {
            assert!(!matches!(e, crate::mail::main::MailEvent::NewMailArrived(_)), "{e:?}"); // it was there before
        }
    }
}
