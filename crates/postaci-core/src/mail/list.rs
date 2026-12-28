//! What the mail page shows (C# `MainViewModel`'s observable properties and the ones computed from them).

use crate::format::groups::{runs, GroupKey};
use crate::mail::folders::{visible, FolderViewModel};
use crate::mail::items::{MessageDetailViewModel, MessageItemViewModel};
use crate::mail::search::{self, SearchScope};
use crate::calendar::band::{self, MeetingBand};
use crate::mail::undo::UndoOffer;
use crate::strings::{count, fmt, text, S};
use chrono::{DateTime, TimeZone};
use postaci_ews::model::{Importance, MailSummary, WellKnownFolder};
use std::ops::Range;

/// What the list can be narrowed to (C# `MailFilter`); the words of a search come with Task 7.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MailFilter {
    Unread,
    Attachments,
    Important,
}

impl MailFilter {
    fn bit(self) -> u8 {
        match self {
            MailFilter::Unread => 1,
            MailFilter::Attachments => 2,
            MailFilter::Important => 4,
        }
    }
}

/// The filters that are on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub struct MailFilters(u8);

impl MailFilters {
    pub const NONE: MailFilters = MailFilters(0);

    pub fn contains(self, filter: MailFilter) -> bool {
        self.0 & filter.bit() != 0
    }

    pub fn with(self, filter: MailFilter, on: bool) -> MailFilters {
        if on { MailFilters(self.0 | filter.bit()) } else { MailFilters(self.0 & !filter.bit()) }
    }

    pub fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// The message passes every filter that is on.
    pub fn pass(self, mail: &MailSummary) -> bool {
        (!self.contains(MailFilter::Unread) || !mail.is_read)
            && (!self.contains(MailFilter::Attachments) || mail.has_attachments)
            && (!self.contains(MailFilter::Important) || mail.importance == Importance::High)
    }

    /// The one filter that is on, when only one is.
    pub fn only(self) -> Option<MailFilter> {
        [MailFilter::Unread, MailFilter::Attachments, MailFilter::Important].into_iter().find(|f| MailFilters::NONE.with(*f, true) == self)
    }
}

/// Why the list is empty, which picks its words and its icon.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListEmptiness {
    /// The folder has nothing ("Silinmiş Öğeler boş").
    Folder,
    /// The server cannot be reached.
    Offline,
    /// Nothing found for the words searched for.
    NoResults,
    /// Nothing left by the filters ("Okunmamış ileti yok").
    Filtered,
}

/// The mail page as it is now: what C# keeps in `MainViewModel`'s observable properties.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MailState {
    pub account_email: String,
    /// The account's name in the company directory; none until known (or when the directory has none).
    pub account_name: Option<String>,
    /// Every folder, each followed by its subfolders (also those inside a closed one: moving, counts).
    pub folders: Vec<FolderViewModel>,
    pub selected_folder: Option<String>,
    /// The list's rows, flat: a conversation's opened messages follow its row.
    pub messages: Vec<MessageItemViewModel>,
    /// The keys of the selected rows (Ctrl/Shift-click).
    pub selection: Vec<String>,
    /// The selected row's key when exactly one is selected: the one the reading pane shows.
    pub selected_message: Option<String>,
    /// The message in the reading pane.
    pub current: Option<MessageDetailViewModel>,
    /// The open meeting message's meeting (when, where, whether the time is free, the answer given), or none: none
    /// open, or its meeting could not be read (an invitation's band then offers the answers alone).
    pub invitation: Option<MeetingBand>,
    /// A meeting band command is under way: its buttons wait (C# `AsyncRelayCommand` runs one at a time).
    pub is_answering_meeting: bool,
    pub is_loading_list: bool,
    pub is_loading_message: bool,
    pub has_more: bool,
    /// "12 ileti" under the list.
    pub status_text: String,
    pub error_message: Option<String>,
    /// The list shows conversations instead of messages (kept in the preferences).
    pub is_conversation_view: bool,
    pub filters: MailFilters,
    /// The words searched for; none when not searching for words.
    pub active_query: Option<String>,
    pub search_text: String,
    /// The server cannot be reached: the page says so quietly and what is on screen stays.
    pub is_offline: bool,
    /// The words to mark in the results' rows (none when not searching).
    pub highlight_terms: Vec<String>,
    /// A search looks in all folders, else in the open one.
    pub search_all_folders: bool,
    /// Where you chose to search (kept in the preferences): a search that looked in all folders just this once goes
    /// back to it when it ends.
    pub search_all_folders_chosen: bool,
    /// The row of a message selected from outside the list, until the list has brought it into view.
    pub reveal: Option<String>,
    /// Results of the search shown; none while it loads or when not searching.
    pub result_count: Option<i32>,
    /// "… taşındı · Geri al" after a move or delete, while it can be undone.
    pub undo: Option<UndoOffer>,
    /// "Son güncelleme 14:32": when the server last answered, while it cannot be reached.
    pub offline_since: Option<String>,
}

impl MailState {
    pub fn folder(&self, id: &str) -> Option<&FolderViewModel> {
        self.folders.iter().find(|f| f.id == id)
    }

    pub(crate) fn folder_mut(&mut self, id: &str) -> Option<&mut FolderViewModel> {
        self.folders.iter_mut().find(|f| f.id == id)
    }

    /// The open folder.
    pub fn selected(&self) -> Option<&FolderViewModel> {
        self.selected_folder.as_deref().and_then(|id| self.folder(id))
    }

    pub fn inbox(&self) -> Option<&FolderViewModel> {
        self.folders.iter().find(|f| f.well_known == WellKnownFolder::Inbox)
    }

    pub fn row(&self, key: &str) -> Option<&MessageItemViewModel> {
        self.messages.iter().find(|m| m.key() == key)
    }

    pub(crate) fn row_mut(&mut self, key: &str) -> Option<&mut MessageItemViewModel> {
        self.messages.iter_mut().find(|m| m.key() == key)
    }

    pub fn row_index(&self, key: &str) -> Option<usize> {
        self.messages.iter().position(|m| m.key() == key)
    }

    pub fn selected_items(&self) -> Vec<&MessageItemViewModel> {
        self.selection.iter().filter_map(|k| self.row(k)).collect()
    }

    pub fn account_title(&self) -> &str {
        self.account_name.as_deref().unwrap_or(&self.account_email)
    }

    pub fn has_account_name(&self) -> bool {
        self.account_name.is_some()
    }

    /// Unread mail in the inbox, for the badge.
    pub fn inbox_unread_count(&self) -> i32 {
        self.inbox().map_or(0, |f| f.unread_count)
    }

    /// The rows of the folder list: every folder but those inside a closed one (indexes into `folders`).
    pub fn visible_folders(&self) -> Vec<usize> {
        visible(&self.folders)
    }

    pub fn is_drafts_folder(&self) -> bool {
        self.selected().is_some_and(|f| f.well_known == WellKnownFolder::Drafts)
    }

    /// A message is open to reply to or forward.
    pub fn can_respond(&self) -> bool {
        self.current.is_some()
    }

    /// The open message is in Drafts and can be edited.
    pub fn can_edit_draft(&self) -> bool {
        self.is_drafts_folder() && self.current.is_some()
    }

    pub fn has_selection(&self) -> bool {
        !self.selection.is_empty()
    }

    pub fn is_multi_select(&self) -> bool {
        self.selection.len() > 1
    }

    /// Text of the empty reading pane.
    pub fn placeholder_text(&self) -> String {
        if self.is_multi_select() { fmt(S::Mail_ItemsSelected, &[&self.selection.len()]) } else { text(S::Mail_SelectItem).to_owned() }
    }

    /// The read button marks the selection read (some of it is unread), else unread.
    pub fn toggle_marks_read(&self) -> bool {
        self.selected_items().iter().any(|i| !i.is_read)
    }

    pub fn toggle_read_label(&self) -> &'static str {
        text(if self.toggle_marks_read() { S::Mail_MarkRead } else { S::Mail_MarkUnread })
    }

    /// The read button's shortcut: the one that does the same as the button now.
    pub fn toggle_read_shortcut(&self) -> &'static str {
        if self.toggle_marks_read() { "Ctrl+Q" } else { "Ctrl+U" }
    }

    pub fn toggle_read_tooltip(&self) -> String {
        format!("{} ({})", self.toggle_read_label(), self.toggle_read_shortcut())
    }

    pub fn can_mark_read(&self) -> bool {
        self.selected_items().iter().any(|i| !i.is_read)
    }

    pub fn can_mark_unread(&self) -> bool {
        self.selected_items().iter().any(|i| i.is_read)
    }

    pub fn has_current(&self) -> bool {
        self.current.is_some()
    }

    /// The open message's class: its own, or its row's while it says none.
    fn open_class(&self) -> Option<&str> {
        let current = self.current.as_ref()?;
        current.detail.item_class.as_deref().or_else(|| self.selected_message.as_deref().and_then(|k| self.row(k)).map(|r| r.summary.item_class.as_str()))
    }

    /// The open message is a meeting invitation that can be accepted or declined.
    pub fn is_meeting_request(&self) -> bool {
        self.open_class().is_some_and(band::is_invitation)
    }

    /// The open message cancels a meeting: its band says so and offers to take it off the calendar.
    pub fn is_meeting_cancellation(&self) -> bool {
        self.open_class().is_some_and(band::is_cancellation)
    }

    /// The open message is an attendee's answer to a meeting you organize: its band says who answered what.
    pub fn is_meeting_reply(&self) -> bool {
        self.open_class().and_then(band::reply_response_of).is_some()
    }

    /// The meeting band shows: for an invitation (with the answers alone if its meeting could not be read), or for a
    /// cancellation or an answer whose meeting was read (without it, it reads as a message).
    pub fn shows_meeting_band(&self) -> bool {
        self.is_meeting_request() || ((self.is_meeting_cancellation() || self.is_meeting_reply()) && self.invitation.is_some())
    }

    pub fn meeting_band_name(&self) -> &'static str {
        text(if self.is_meeting_cancellation() {
            S::Mail_MeetingCancelled
        } else if self.is_meeting_reply() {
            S::Mail_MeetingResponse
        } else {
            S::Mail_MeetingInvitation
        })
    }

    /// "Takvimden kaldır" can be done: the open cancellation's meeting is still in the calendar.
    pub fn can_remove_from_calendar(&self) -> bool {
        self.invitation.as_ref().is_some_and(MeetingBand::can_remove_from_calendar)
    }

    /// "Okumak için bir ileti seçin": nothing open, and something in the list to open.
    pub fn show_placeholder(&self) -> bool {
        self.current.is_none() && !self.is_loading_message && !self.is_list_empty()
    }

    pub fn is_list_empty(&self) -> bool {
        self.messages.is_empty() && !self.is_loading_list
    }

    /// Stand-in rows while a list loads with nothing to show yet (later loads keep the rows on screen).
    pub fn show_list_skeleton(&self) -> bool {
        self.messages.is_empty() && self.is_loading_list
    }

    pub fn can_load_more(&self) -> bool {
        self.has_more && !self.is_loading_list
    }

    /// Searching: words or filters narrow the list (C# `ServerQuery is not null`).
    pub fn is_search_active(&self) -> bool {
        self.active_query.as_deref().is_some_and(|q| !q.trim().is_empty()) || !self.filters.is_empty()
    }

    /// What is sent to Exchange: the words searched for and the filters; none when the folder is simply listed.
    /// Under the offline line: when the server last answered; empty while it answers.
    pub fn offline_detail(&self) -> String {
        if self.is_offline { self.offline_since.clone().unwrap_or_default() } else { String::new() }
    }

    pub fn server_query(&self) -> Option<String> {
        search::build(self.active_query.as_deref(), self.filters)
    }

    /// The conversation button does nothing while searching (results are single messages): hidden then.
    pub fn show_conversation_toggle(&self) -> bool {
        !self.is_search_active()
    }

    pub fn search_scope(&self) -> SearchScope {
        if self.search_all_folders { SearchScope::AllFolders } else { SearchScope::CurrentFolder }
    }

    /// The search in all folders is the one shown.
    pub fn searches_all_folders(&self) -> bool {
        self.is_search_active() && self.search_all_folders
    }

    /// The filters alone narrow the list, without words: new mail can be held against them here. (Words are the
    /// server's to look for.)
    pub fn only_filters(&self) -> bool {
        self.is_search_active() && self.active_query.as_deref().is_none_or(|q| q.trim().is_empty())
    }

    /// The words searched for, in quotes; else the folder's name ("Tüm klasörler" for filters in all folders).
    pub fn list_title(&self) -> String {
        match self.active_query.as_deref().map(str::trim).filter(|q| !q.is_empty()) {
            Some(q) => format!("“{q}”"),
            None if self.searches_all_folders() => text(S::Mail_AllFolders).to_owned(),
            None => self.selected().map(FolderViewModel::display_name).unwrap_or_default(),
        }
    }

    /// After the title while searching: the filters on and the number of results ("· Ekli · 3 sonuç"). No
    /// "0 sonuç": the empty list says so in its middle.
    pub fn list_title_detail(&self) -> String {
        if !self.is_search_active() {
            return String::new();
        }
        let mut parts: Vec<String> = search::filter_names(self.filters).into_iter().map(str::to_owned).collect();
        if let Some(n) = self.result_count.filter(|n| *n > 0) {
            parts.push(count(i64::from(n), S::Common_ResultCount_One, S::Common_ResultCount));
        }
        if parts.is_empty() { String::new() } else { format!("· {}", parts.join(" · ")) }
    }

    /// The words or filters changed: the words to mark follow, the count waits for the new results.
    pub(crate) fn search_changed(&mut self) {
        self.highlight_terms = search::highlight_terms(self.active_query.as_deref());
        self.result_count = None;
    }

    /// Another folder, or the search ends: the words and filters go.
    pub(crate) fn reset_search(&mut self) {
        self.search_text.clear();
        self.active_query = None;
        self.filters = MailFilters::NONE;
        self.search_all_folders = self.search_all_folders_chosen;
        self.reveal = None;
        self.search_changed();
    }

    /// Conversations are listed unless searching (results are messages) or in Drafts and the Outbox, whose items
    /// are edited one by one.
    pub fn uses_conversations(&self) -> bool {
        self.is_conversation_view
            && !self.is_search_active()
            && !self.selected().is_some_and(|f| matches!(f.well_known, WellKnownFolder::Drafts | WellKnownFolder::Outbox))
    }

    pub fn empty_kind(&self) -> ListEmptiness {
        if self.is_offline {
            ListEmptiness::Offline
        } else if self.active_query.as_deref().is_some_and(|q| !q.trim().is_empty()) {
            ListEmptiness::NoResults
        } else if !self.filters.is_empty() {
            ListEmptiness::Filtered
        } else {
            ListEmptiness::Folder
        }
    }

    /// Why the list is empty.
    pub fn empty_list_text(&self) -> String {
        match self.empty_kind() {
            ListEmptiness::Offline => text(S::Mail_ListOffline).to_owned(),
            ListEmptiness::NoResults => text(S::Mail_NoSearchResults).to_owned(),
            ListEmptiness::Filtered => text(match self.filters.only() {
                Some(MailFilter::Unread) => S::Mail_NoUnread,
                Some(MailFilter::Attachments) => S::Mail_NoAttachments,
                Some(MailFilter::Important) => S::Mail_NoImportant,
                None => S::Mail_NoFilterMatch,
            })
            .to_owned(),
            ListEmptiness::Folder => match self.selected() {
                Some(f) => fmt(S::Mail_FolderEmpty, &[&f.display_name()]),
                None => text(S::Mail_Empty).to_owned(),
            },
        }
    }

    /// The line under the empty list's words: what shows up in the folder, or what to try.
    pub fn empty_list_detail(&self) -> &'static str {
        match self.empty_kind() {
            ListEmptiness::Offline => "",
            ListEmptiness::NoResults => text(S::Mail_SearchTryOther),
            ListEmptiness::Filtered if self.filters.only() == Some(MailFilter::Unread) => text(S::Mail_AllRead),
            ListEmptiness::Filtered => "",
            ListEmptiness::Folder => match self.selected().map(|f| f.well_known) {
                None => "",
                Some(WellKnownFolder::Inbox) => text(S::Mail_EmptyInbox),
                Some(WellKnownFolder::Drafts) => text(S::Mail_EmptyDrafts),
                Some(WellKnownFolder::SentItems) => text(S::Mail_EmptySent),
                Some(WellKnownFolder::DeletedItems) => text(S::Mail_EmptyDeletedItems),
                Some(WellKnownFolder::JunkEmail) => text(S::Mail_EmptyJunk),
                Some(WellKnownFolder::Outbox) => text(S::Mail_EmptyOutbox),
                Some(WellKnownFolder::None) => text(S::Mail_EmptyFolder),
            },
        }
    }

    pub fn has_empty_list_detail(&self) -> bool {
        !self.empty_list_detail().is_empty()
    }

    /// The filters are why the list is (or may be) empty: "Süzgeci kaldır" shows under the empty state.
    pub fn can_clear_filters(&self) -> bool {
        !self.filters.is_empty()
    }

    pub fn clear_filters_text(&self) -> &'static str {
        text(if self.filters.only().is_some() { S::Mail_ClearFilter } else { S::Mail_ClearFilters })
    }

    /// The empty reading pane's second line: the open folder's unread count, or that all is read; empty with
    /// several selected, while searching, and in folders without unread mail (Sent Items…).
    pub fn placeholder_detail(&self) -> String {
        let Some(folder) = self.selected() else { return String::new() };
        if self.is_multi_select() || self.is_search_active() || !folder.counts_unread() {
            return String::new();
        }
        if folder.unread_count > 0 {
            return count(i64::from(folder.unread_count), S::Mail_FolderUnread_One, S::Mail_FolderUnread);
        }
        if self.messages.iter().any(|m| !m.is_placeholder) { text(S::Mail_FolderAllRead).to_owned() } else { String::new() }
    }

    pub fn has_placeholder_detail(&self) -> bool {
        !self.placeholder_detail().is_empty()
    }

    /// The first unread row the list has loaded, which "Open the first unread" opens.
    pub fn first_unread(&self) -> Option<&MessageItemViewModel> {
        if !self.has_placeholder_detail() {
            return None;
        }
        self.messages.iter().find(|m| !m.is_placeholder && !m.is_read)
    }

    pub fn can_open_first_unread(&self) -> bool {
        self.first_unread().is_some()
    }

    /// The list under day headings: each heading with the rows under it (a conversation's messages stay under it).
    pub fn groups<Tz: TimeZone>(&self, now: &DateTime<Tz>) -> Vec<(GroupKey, Range<usize>)> {
        runs(self.messages.iter().map(|m| m.group_key(now)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mail::folders::flatten_tree;
    use crate::mail::items::MessageItemViewModel;
    use crate::strings::{count, fmt, text, S};
    use chrono::{FixedOffset, TimeZone};
    use postaci_ews::model::{Importance, ItemId, MailFolder, MailSummary, WellKnownFolder};
    use std::collections::HashSet;

    fn folder(id: &str, kind: WellKnownFolder, unread: i32) -> MailFolder {
        MailFolder {
            id: id.into(),
            parent_id: None,
            display_name: id.into(),
            total_count: 5,
            unread_count: unread,
            well_known: kind,
            children: vec![],
        }
    }

    fn row(id: &str, read: bool) -> MessageItemViewModel {
        MessageItemViewModel::for_message(
            MailSummary {
                item_id: ItemId::new(id, None),
                subject: id.into(),
                from: None,
                display_to: String::new(),
                received: FixedOffset::east_opt(0).unwrap().with_ymd_and_hms(2026, 10, 20, 8, 0, 0).unwrap(),
                is_read: read,
                has_attachments: false,
                importance: Importance::Normal,
                preview: String::new(),
                item_class: "IPM.Note".into(),
            },
            false,
        )
    }

    fn state() -> MailState {
        let tree = [
            folder("INBOX", WellKnownFolder::Inbox, 2),
            folder("SENT", WellKnownFolder::SentItems, 0),
            folder("DELETED", WellKnownFolder::DeletedItems, 0),
            folder("OUTBOX", WellKnownFolder::Outbox, 0),
        ];
        MailState {
            account_email: "ben@sirket.com".into(),
            folders: flatten_tree(&tree, &HashSet::new()),
            selected_folder: Some("INBOX".into()),
            ..MailState::default()
        }
    }

    #[test]
    fn placeholder_rows_show_only_while_an_empty_list_loads() {
        let mut s = MailState::default();
        assert!(!s.show_list_skeleton());
        s.is_loading_list = true;
        assert!(s.show_list_skeleton());
        assert!(!s.is_list_empty());
        s.messages.push(row("1", true));
        assert!(!s.show_list_skeleton()); // a reload keeps the rows on screen
    }

    #[test]
    fn an_empty_list_says_whether_a_search_found_nothing() {
        let mut s = MailState::default();
        assert_eq!(s.empty_list_text(), text(S::Mail_Empty));
        assert_eq!(s.empty_kind(), ListEmptiness::Folder);
        s.active_query = Some("rapor".into());
        assert_eq!(s.empty_list_text(), text(S::Mail_NoSearchResults));
        assert_eq!(s.empty_list_detail(), text(S::Mail_SearchTryOther));
        assert_eq!(s.empty_kind(), ListEmptiness::NoResults);
        s.is_offline = true;
        assert_eq!(s.empty_list_text(), text(S::Mail_ListOffline));
        assert!(!s.has_empty_list_detail());
    }

    #[test]
    fn an_empty_folder_shows_its_own_words() {
        let mut s = state();
        s.selected_folder = Some("DELETED".into());
        let deleted = s.selected().unwrap().display_name();
        assert_eq!(s.empty_list_text(), fmt(S::Mail_FolderEmpty, &[&deleted]));
        assert_eq!(s.empty_list_detail(), text(S::Mail_EmptyDeletedItems));
        assert!(!s.can_clear_filters());
        s.selected_folder = Some("OUTBOX".into());
        assert_eq!(s.empty_list_detail(), text(S::Mail_EmptyOutbox));
        s.selected_folder = Some("INBOX".into());
        assert_eq!(s.empty_list_detail(), text(S::Mail_EmptyInbox));
    }

    #[test]
    fn an_empty_folder_leaves_the_reading_pane_blank() {
        let mut s = state();
        s.messages.push(row("1", true));
        assert!(s.show_placeholder()); // "Okumak için bir ileti seçin" while the list has messages
        s.messages.clear();
        assert!(!s.show_placeholder()); // the list's own empty state says so
    }

    #[test]
    fn a_filter_that_leaves_nothing_says_so_and_can_be_taken_off() {
        let mut s = state();
        s.filters = s.filters.with(MailFilter::Unread, true);
        assert!(s.is_search_active());
        assert_eq!(s.empty_list_text(), text(S::Mail_NoUnread));
        assert_eq!(s.empty_list_detail(), text(S::Mail_AllRead));
        assert!(s.can_clear_filters());
        assert_eq!(s.clear_filters_text(), text(S::Mail_ClearFilter));
        s.filters = s.filters.with(MailFilter::Attachments, true);
        assert_eq!(s.empty_list_text(), text(S::Mail_NoFilterMatch));
        assert_eq!(s.clear_filters_text(), text(S::Mail_ClearFilters));
        s.filters = MailFilters::NONE.with(MailFilter::Important, true);
        assert_eq!(s.empty_list_text(), text(S::Mail_NoImportant));
        s.filters = MailFilters::NONE;
        assert!(!s.is_search_active());
    }

    #[test]
    fn the_read_button_says_what_it_will_do() {
        let mut s = state();
        s.messages = vec![row("B", false), row("A", true)];
        s.selection = vec!["B".into()];
        assert!(s.toggle_marks_read());
        assert_eq!((s.toggle_read_label(), s.toggle_read_tooltip()), (text(S::Mail_MarkRead), "Okundu yap (Ctrl+Q)".to_owned()));
        s.selection = vec!["A".into()];
        assert!(!s.toggle_marks_read());
        assert_eq!((s.toggle_read_label(), s.toggle_read_shortcut()), (text(S::Mail_MarkUnread), "Ctrl+U"));
        assert!(s.can_mark_unread() && !s.can_mark_read());
    }

    #[test]
    fn several_selected_messages_are_counted_in_the_reading_pane() {
        let mut s = state();
        s.messages = vec![row("B", false), row("A", true)];
        assert_eq!(s.placeholder_text(), text(S::Mail_SelectItem));
        s.selection = vec!["B".into(), "A".into()];
        assert!(s.is_multi_select() && s.has_selection());
        assert_eq!(s.placeholder_text(), fmt(S::Mail_ItemsSelected, &[&2]));
        assert_eq!(s.placeholder_detail(), ""); // nothing about the folder with several selected
    }

    #[test]
    fn the_empty_reading_pane_says_what_waits_in_the_folder() {
        let mut s = state();
        s.messages = vec![row("A", true), row("B", false)];
        assert_eq!(s.placeholder_detail(), count(2, S::Mail_FolderUnread_One, S::Mail_FolderUnread));
        assert_eq!(s.first_unread().map(|r| r.key()), Some("B".to_owned()));
        assert!(s.can_open_first_unread());

        s.folders[0].unread_count = 0;
        s.messages[1].set_read(true);
        assert_eq!(s.placeholder_detail(), text(S::Mail_FolderAllRead));
        assert!(!s.can_open_first_unread());

        // Sent mail is neither read nor unread.
        s.selected_folder = Some("SENT".into());
        assert_eq!(s.placeholder_detail(), "");
        assert!(!s.has_placeholder_detail());
    }

    #[test]
    fn the_inbox_count_and_the_account_title() {
        let mut s = state();
        assert_eq!(s.inbox_unread_count(), 2);
        assert_eq!(s.account_title(), "ben@sirket.com");
        assert!(!s.has_account_name());
        s.account_name = Some("Ben Yılmaz".into());
        assert_eq!(s.account_title(), "Ben Yılmaz");
    }

    #[test]
    fn rows_go_under_day_headings_and_messages_under_their_conversation() {
        let mut s = state();
        s.messages = vec![row("A", true), row("B", true)];
        let now = FixedOffset::east_opt(3 * 3600).unwrap().with_ymd_and_hms(2026, 10, 20, 14, 0, 0).unwrap();
        let groups = s.groups(&now);
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].1, 0..2);
    }
}
