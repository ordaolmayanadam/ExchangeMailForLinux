//! What a new mail notification's buttons and click do to the mail page (C# `MainViewModel`'s `...FromNotification`
//! methods, `InvitationForNotificationAsync`, `OpenInboxMessageAsync`, `OpenWhenLoaded`).

use super::*;
use postaci_ews::model::{DeleteMode, MeetingInvitation, MeetingResponse, WellKnownFolder};

/// How long a new mail notification waits for the meeting an invitation is for.
const INVITATION_WAIT: Duration = Duration::from_secs(2);
/// How long opening a message waits for its folder's list.
const LIST_WAIT: Duration = Duration::from_secs(10);

impl MainViewModel {
    /// An inbox message to show once the folders are loaded (the app was started from its notification).
    pub fn open_when_loaded(&self, item_id: String) {
        self.work().open_when_loaded = Some(item_id);
    }

    /// The key of a row showing just this message (not a conversation).
    fn message_row(&self, item_id: &str) -> Option<MessageItemViewModel> {
        self.inner.state.read(|s| s.messages.iter().find(|m| m.conversation.is_none() && m.id.id == item_id).cloned())
    }

    /// Mark as read on a message's notification. A row of the list showing just that message is updated as if
    /// marked here; otherwise (a conversation row, another folder shown) Exchange is told and the next check brings
    /// the counts.
    pub async fn mark_read_from_notification(&self, item_id: &str) {
        if let Some(row) = self.message_row(item_id) {
            if !row.is_read
                && let Err(e) = self.set_read(&[row.key()], true).await
            {
                diagnostics::log("Mark as read from a notification", &kind(&e));
            }
            return;
        }
        if let Err(e) = self.client().set_read_state(&[ItemId { id: item_id.to_owned(), change_key: None }], true).await {
            diagnostics::log("Mark as read from a notification", &kind(&e));
            return;
        }
        let _ = self.inner.events.send(MailEvent::MessagesRead(vec![item_id.to_owned()]));
        self.background_refresh().await;
    }

    /// Delete on a message's notification: to Deleted Items. Its row leaves the list; the selection only moves on if
    /// that row was selected.
    pub async fn delete_from_notification(&self, item_id: &str) {
        let row = self.message_row(item_id);
        let id = row.as_ref().map(|r| r.id.clone()).unwrap_or(ItemId { id: item_id.to_owned(), change_key: None });
        let client = self.client().clone();
        let delete = async move { client.delete_items(&[id], DeleteMode::MoveToDeletedItems).await };
        if let Some(row) = row {
            let key = row.key();
            let reselect = self.inner.state.read(|s| s.selection.contains(&key));
            if self.remove_from_list(&[key], delete, reselect).await.is_none() {
                return;
            }
        } else if let Err(e) = delete.await {
            diagnostics::log("Delete from a notification", &kind(&e));
            return;
        }
        self.inner.state.update(|s| {
            if let Some(deleted) = s.folders.iter_mut().find(|f| f.well_known == WellKnownFolder::DeletedItems) {
                deleted.total_count += 1;
            }
        });
        self.background_refresh().await;
    }

    /// An answer on a meeting invitation's notification: sent as from the reading pane. Exchange then files the
    /// invitation in Deleted Items, so a row showing just it leaves the list; the next check brings the rest.
    pub async fn respond_from_notification(&self, item_id: &str, response: MeetingResponse) {
        let row = self.message_row(item_id);
        let id = row.as_ref().map(|r| r.id.clone()).unwrap_or(ItemId { id: item_id.to_owned(), change_key: None });
        let client = self.client().clone();
        let answer = async move { client.respond_to_meeting(&id, response, true).await };
        if let Some(row) = row {
            let key = row.key();
            let reselect = self.inner.state.read(|s| s.selection.contains(&key));
            if self.remove_from_list(&[key], answer, reselect).await.is_none() {
                return;
            }
        } else if let Err(e) = answer.await {
            diagnostics::log("Answering an invitation from its notification", &kind(&e));
            return;
        }
        let sent = match response {
            MeetingResponse::Accept => S::Meeting_Accepted,
            MeetingResponse::Tentative => S::Meeting_TentativeSent,
            MeetingResponse::Decline => S::Meeting_Declined,
        };
        self.inner.state.update(|s| s.status_text = text(sent).to_owned());
        self.background_refresh().await;
    }

    /// The meeting of a newly arrived invitation, for its notification, if Exchange tells within two seconds; the
    /// notification never waits longer (it then shows as other new mail does).
    pub async fn invitation_for_notification(&self, mail: &MailSummary) -> Option<MeetingInvitation> {
        if !band::is_invitation(&mail.item_class) {
            return None;
        }
        tokio::time::timeout(INVITATION_WAIT, self.client().get_meeting_invitation(&mail.item_id)).await.ok()?.ok()?
    }

    /// Shows a message of the inbox, e.g. after its notification was clicked: the inbox opens, its first page loads
    /// if needed.
    pub async fn open_inbox_message(&self, item_id: &str) {
        self.go_to_inbox();
        if self.inner.state.read(|s| s.inbox().is_none_or(|i| s.selected_folder.as_deref() != Some(i.id.as_str()))) {
            return;
        }
        let mut changes = self.inner.state.subscribe();
        let loaded = async {
            while self.inner.state.read(|s| s.is_loading_list) {
                if changes.changed().await.is_err() {
                    return;
                }
            }
        };
        let _ = tokio::time::timeout(LIST_WAIT, loaded).await;
        let find = || self.inner.state.read(|s| s.messages.iter().find(|m| m.item_ids().iter().any(|i| i.id == item_id)).map(MessageItemViewModel::key));
        let mut key = find();
        if key.is_none() {
            let _ = self.spawn_list(true).await;
            key = find();
        }
        if let Some(key) = key {
            self.select_message(Some(&key));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mail::fixtures::*;
    use crate::preferences::{MarkAsReadMode, UserPreferences};
    use postaci_ews::fake::{ok_body, FakeEwsServer, FakeReply};

    fn mail_folders() -> String {
        folders(&[("INBOX", "ROOT", "Gelen Kutusu", 1), ("DELETED", "ROOT", "Silinmiş Öğeler", 0), ("invoices", "ROOT", "Faturalar", 0)])
    }

    fn prefs() -> UserPreferences {
        UserPreferences { mark_as_read: MarkAsReadMode::Never, conversation_view: false, ..UserPreferences::default() }
    }

    /// The inbox with B (unread) over A (read) and C (read).
    async fn open(server: &FakeEwsServer) -> MainViewModel {
        server.on("GetFolder", &well_known()).on("FindFolder", &mail_folders()).on("FindItem", &items(&[("B", false), ("A", true), ("C", true)]));
        let vm = page(server, prefs());
        vm.initialize().await;
        until(&vm, |s| s.messages.len() == 3 && !s.is_loading_list).await;
        vm
    }

    fn summary(id: &str, class: &str) -> MailSummary {
        MailSummary {
            item_id: ItemId { id: id.into(), change_key: Some("ck".into()) },
            subject: id.into(),
            from: None,
            display_to: String::new(),
            received: clock().now().fixed_offset(),
            is_read: false,
            has_attachments: false,
            importance: postaci_ews::model::Importance::Normal,
            preview: String::new(),
            item_class: class.into(),
        }
    }

    /// The last request of `op`.
    fn last(server: &FakeEwsServer, op: &str) -> postaci_ews::xml::El {
        server.requests().into_iter().rfind(|r| r.local() == op).unwrap()
    }

    const ANSWERED: &str = r#"<m:CreateItemResponse><m:ResponseMessages><m:CreateItemResponseMessage ResponseClass="Success"><m:ResponseCode>NoError</m:ResponseCode><m:Items /></m:CreateItemResponseMessage></m:ResponseMessages></m:CreateItemResponse>"#;

    fn meeting_request(id: &str) -> String {
        ok_body("GetItem", &format!(r#"<m:Items><t:MeetingRequest><t:ItemId Id="{id}" ChangeKey="FRESH" /><t:Start>2026-10-21T11:00:00Z</t:Start><t:End>2026-10-21T12:00:00Z</t:End><t:Location>Salon 2</t:Location></t:MeetingRequest></m:Items>"#))
    }

    #[tokio::test(start_paused = true)]
    async fn started_from_a_notification_the_message_opens_once_the_inbox_is_loaded() {
        let server = FakeEwsServer::new();
        server.on("GetFolder", &well_known()).on("FindFolder", &mail_folders()).on("FindItem", &items(&[("B", false), ("A", true)]));
        answer_details(&server, 5);
        let vm = page(&server, prefs());
        vm.open_when_loaded("A".into());
        vm.initialize().await;
        until(&vm, |s| s.selected_message.as_deref().and_then(|k| s.row(k)).is_some_and(|r| r.id.id == "A")).await;
        // Only once: a reload does not open it again.
        vm.select_message(None);
        server.on("FindItem", &items(&[("B", false), ("A", true)]));
        vm.refresh().await;
        settle().await;
        assert_eq!(vm.state().read(|s| s.selected_message.clone()), None);
    }

    #[tokio::test(start_paused = true)]
    async fn a_clicked_notification_opens_its_message_from_another_folder() {
        let server = FakeEwsServer::new();
        let vm = open(&server).await;
        server.on("FindItem", &items(&[("F", true)]));
        vm.select_folder("invoices");
        until(&vm, |s| !s.is_loading_list && s.messages.len() == 1).await;
        // The inbox list does not have it yet (it just arrived): the first page is read again.
        server.on("FindItem", &items(&[("B", false), ("A", true)])).on("FindItem", &items(&[("N", false), ("B", false), ("A", true)]));
        answer_details(&server, 5);
        vm.open_inbox_message("N").await;
        vm.state().read(|s| {
            assert_eq!(s.selected_folder.as_deref(), Some("INBOX"));
            assert_eq!(s.selected_message.as_deref().and_then(|k| s.row(k)).map(|r| r.id.id.as_str()), Some("N"));
        });
    }

    #[tokio::test(start_paused = true)]
    async fn mark_as_read_on_a_notification_updates_the_row() {
        let server = FakeEwsServer::new();
        let vm = open(&server).await;
        let mut events = vm.events();
        server.on("UpdateItem", &marked(&["B"]));
        vm.mark_read_from_notification("B").await;
        vm.state().read(|s| {
            assert!(s.messages[0].is_read);
            assert_eq!(s.inbox().unwrap().unread_count, 0);
        });
        assert_eq!(events.try_recv().ok(), Some(MailEvent::MessagesRead(vec!["B".into()])));
        // Already read: nothing to send.
        vm.mark_read_from_notification("A").await;
        assert_eq!(sent(&server, "UpdateItem"), 1);
    }

    #[tokio::test(start_paused = true)]
    async fn mark_as_read_on_a_notification_for_a_message_not_in_the_list_asks_the_server() {
        let server = FakeEwsServer::new();
        let vm = open(&server).await;
        let mut events = vm.events();
        server.on("UpdateItem", &marked(&["Z"]));
        vm.mark_read_from_notification("Z").await;
        assert_eq!(requested_ids(&server.request("UpdateItem"), "ItemId"), ["Z"]);
        assert_eq!(events.try_recv().ok(), Some(MailEvent::MessagesRead(vec!["Z".into()])));
        assert!(server.operations().iter().any(|o| o == "FindFolder" || o == "GetFolder"), "the counts are checked again");
        assert!(vm.state().read(|s| s.error_message.is_none()), "quiet");
    }

    #[tokio::test(start_paused = true)]
    async fn delete_on_a_notification_leaves_the_selection_alone() {
        let server = FakeEwsServer::new();
        let vm = open(&server).await;
        answer_details(&server, 2);
        vm.select_message(Some(&key(&vm, 0)));
        settle().await;
        server.on("DeleteItem", &ok_body("DeleteItem", ""));
        vm.delete_from_notification("C").await;
        assert_eq!(ids(&vm), ["B", "A"]);
        vm.state().read(|s| {
            assert_eq!(s.selected_message.as_deref().and_then(|k| s.row(k)).map(|r| r.id.id.as_str()), Some("B"));
            assert_eq!(s.folder("DELETED").unwrap().total_count, 11);
        });
        let request = server.request("DeleteItem");
        assert_eq!(request.attr_value("DeleteType"), Some("MoveToDeletedItems"));
        // Not in the list: Exchange alone.
        server.on("DeleteItem", &ok_body("DeleteItem", ""));
        vm.delete_from_notification("Z").await;
        assert_eq!(requested_ids(&last(&server, "DeleteItem"), "ItemId"), ["Z"]);
        assert_eq!(vm.state().read(|s| s.folder("DELETED").unwrap().total_count), 12);
    }

    #[tokio::test(start_paused = true)]
    async fn an_invitation_is_answered_from_its_notification() {
        let server = FakeEwsServer::new();
        let vm = open(&server).await;
        server.on("GetItem", &meeting_request("A")).on("CreateItem", ANSWERED);
        vm.respond_from_notification("A", MeetingResponse::Accept).await;
        assert_eq!(ids(&vm), ["B", "C"], "filed away, as Exchange does");
        assert_eq!(vm.state().read(|s| s.status_text.clone()), text(S::Meeting_Accepted));
        assert!(server.request("CreateItem").descendants().iter().any(|e| e.local() == "AcceptItem"));
        // Not in the list: answered all the same.
        server.on("GetItem", &meeting_request("Z")).on("CreateItem", ANSWERED);
        vm.respond_from_notification("Z", MeetingResponse::Decline).await;
        assert!(last(&server, "CreateItem").descendants().iter().any(|e| e.local() == "DeclineItem"));
        assert_eq!(vm.state().read(|s| s.status_text.clone()), text(S::Meeting_Declined));
    }

    #[tokio::test(start_paused = true)]
    async fn a_slow_invitation_makes_a_plain_notification() {
        let server = FakeEwsServer::new();
        let vm = open(&server).await;
        let invitation = summary("M", "IPM.Schedule.Meeting.Request");
        server.on("GetItem", &meeting_request("M"));
        let meeting = vm.invitation_for_notification(&invitation).await.unwrap();
        assert_eq!(meeting.location, "Salon 2");
        // Other mail: a plain notification, nothing asked.
        let asked = sent(&server, "GetItem");
        assert_eq!(vm.invitation_for_notification(&summary("P", "IPM.Note")).await, None);
        assert_eq!(sent(&server, "GetItem"), asked);
        // Exchange slow: no waiting past two seconds.
        server.on_reply("GetItem", FakeReply::Never);
        let started = tokio::time::Instant::now();
        assert_eq!(vm.invitation_for_notification(&invitation).await, None);
        assert_eq!(started.elapsed(), INVITATION_WAIT);
    }
}
