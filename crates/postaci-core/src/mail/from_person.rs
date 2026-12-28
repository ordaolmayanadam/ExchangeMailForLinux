//! What a person card shows and opens on the mail page: the folders it looks in for the person's latest messages, and
//! those messages in the list (C# `MainViewModel.PersonMailFolders`, `ShowMessagesFromAsync`).

use super::*;
use postaci_ews::ops::folders::INBOX_FOLDER;

impl MainViewModel {
    /// The folders a person card looks in for the person's latest messages: the inbox, and the open folder unless it
    /// lists your own messages.
    pub fn person_mail_folders(&self) -> Vec<String> {
        let open = self.inner.state.read(|s| {
            s.selected().filter(|f| !f.shows_recipients() && f.well_known != WellKnownFolder::Inbox).map(|f| f.id.clone())
        });
        std::iter::once(INBOX_FOLDER.to_owned()).chain(open).collect()
    }

    /// The messages from `person` in all folders (this once: where you search stays your choice), with `item_id`
    /// selected. A message already in the list is selected there instead.
    pub async fn show_messages_from(&self, person: &MailboxAddress, item_id: Option<&str>) {
        if self.reveal_item(item_id) {
            return;
        }
        let Some(query) = search::from(&person.address) else { return };
        self.inner.state.update(|s| {
            s.reset_search();
            s.search_all_folders = true;
        });
        self.search(&query).await;
        self.reveal_item(item_id);
    }

    /// Selects the row that has the item, if the list does.
    fn reveal_item(&self, item_id: Option<&str>) -> bool {
        let key = item_id.and_then(|id| {
            self.inner.state.read(|s| s.messages.iter().find(|m| m.item_ids().iter().any(|i| i.id == id)).map(MessageItemViewModel::key))
        });
        if let Some(key) = &key {
            self.reveal_message(key);
        }
        key.is_some()
    }

    /// Selects a row from outside the list, which brings it into view.
    pub(super) fn reveal_message(&self, key: &str) {
        self.select_message(Some(key));
        self.inner.state.update(|s| s.reveal = Some(key.to_owned()));
    }

    /// The list has brought the row into view.
    pub fn revealed(&self) {
        self.inner.state.update(|s| s.reveal = None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mail::fixtures::*;
    use crate::preferences::{MarkAsReadMode, UserPreferences};
    use postaci_ews::fake::FakeEwsServer;

    fn mail_folders() -> String {
        folders(&[("INBOX", "ROOT", "Gelen Kutusu", 1), ("SENT", "ROOT", "Gönderilmiş Öğeler", 0), ("projects", "ROOT", "Projeler", 0)])
    }

    async fn open(server: &FakeEwsServer) -> MainViewModel {
        server.on("GetFolder", &well_known()).on("FindFolder", &mail_folders()).on("FindItem", &items(&[("B", false), ("A", true)]));
        answer_details(server, 5);
        let vm = page(server, UserPreferences { mark_as_read: MarkAsReadMode::Never, conversation_view: false, ..UserPreferences::default() });
        vm.initialize().await;
        until(&vm, |s| s.messages.len() == 2 && !s.is_loading_list).await;
        vm
    }

    fn ayse() -> MailboxAddress {
        MailboxAddress { name: Some("Ayşe Kaya".into()), address: "ayse@sirket.com".into() }
    }

    fn open_message(vm: &MainViewModel) -> Option<String> {
        vm.state().read(|s| s.selected_message.as_deref().and_then(|k| s.row(k)).map(|r| r.id.id.clone()))
    }

    #[tokio::test(start_paused = true)]
    async fn the_card_looks_in_the_inbox_and_the_open_folder() {
        let server = FakeEwsServer::new();
        let vm = open(&server).await;
        assert_eq!(vm.person_mail_folders(), ["inbox"]);
        server.on("FindItem", &items(&[("P", true)])).on("FindItem", &items(&[("S", true)]));
        vm.select_folder("projects");
        assert_eq!(vm.person_mail_folders(), ["inbox", "projects"]);
        vm.select_folder("SENT"); // only your own there
        assert_eq!(vm.person_mail_folders(), ["inbox"]);
    }

    #[tokio::test(start_paused = true)]
    async fn a_listed_message_is_selected_where_it_is() {
        let server = FakeEwsServer::new();
        let vm = open(&server).await;
        vm.show_messages_from(&ayse(), Some("A")).await;
        assert_eq!(open_message(&vm).as_deref(), Some("A"));
        assert!(!vm.state().read(MailState::is_search_active));
        assert_eq!(sent(&server, "FindItem"), 1);
        // It may be far down the list, or the page not shown yet: the list brings it into view once.
        assert_eq!(vm.state().read(|s| (s.reveal.clone(), s.selected_message.clone())), (Some(key(&vm, 1)), Some(key(&vm, 1))));
        vm.revealed();
        assert_eq!(vm.state().read(|s| s.reveal.clone()), None);
    }

    #[tokio::test(start_paused = true)]
    async fn any_other_message_is_shown_among_the_persons_in_all_folders_this_once() {
        let server = FakeEwsServer::new();
        let vm = open(&server).await;
        for _ in 0..3 {
            server.on("FindItem", &items(&[("P", true)]));
        }
        vm.show_messages_from(&ayse(), Some("P")).await;
        vm.state().read(|s| {
            assert_eq!(s.active_query.as_deref(), Some("from:ayse@sirket.com"));
            assert_eq!(s.search_text, "from:ayse@sirket.com");
            assert!(s.search_all_folders);
        });
        assert_eq!(open_message(&vm).as_deref(), Some("P"));
        assert!(!vm.session().preferences.read(|p| p.search_all_folders)); // where you search stays your choice
        server.on("FindItem", &items(&[("B", false), ("A", true)]));
        vm.clear_search().await;
        assert!(!vm.state().read(|s| s.search_all_folders));
    }

    #[tokio::test(start_paused = true)]
    async fn emptying_the_box_also_goes_back_to_your_own_scope() {
        let server = FakeEwsServer::new();
        let vm = open(&server).await;
        for _ in 0..4 {
            server.on("FindItem", &items(&[("P", true)]));
        }
        vm.show_messages_from(&ayse(), None).await;
        assert!(vm.state().read(|s| s.search_all_folders));
        assert_eq!(open_message(&vm), None);
        vm.search("").await;
        assert!(!vm.state().read(|s| s.search_all_folders || s.is_search_active()));
        // All folders picked by hand meanwhile stays.
        vm.set_search_scope(SearchScope::AllFolders);
        vm.search("").await;
        assert!(vm.state().read(|s| s.search_all_folders));
    }

    #[tokio::test(start_paused = true)]
    async fn without_an_address_nothing_is_searched() {
        let server = FakeEwsServer::new();
        let vm = open(&server).await;
        vm.show_messages_from(&MailboxAddress { name: Some("Ayşe Kaya".into()), address: String::new() }, None).await;
        assert!(!vm.state().read(MailState::is_search_active));
        assert_eq!(sent(&server, "FindItem"), 1);
    }
}
