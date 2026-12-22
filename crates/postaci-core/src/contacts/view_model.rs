//! The Contacts page (C# `ContactsViewModel`): your contacts under their first letters, the company directory
//! searched as you type, and adding, editing and deleting (with Undo) your own.

use super::item::{groups, ContactGroup, ContactItem};
use crate::diagnostics;
use crate::error_text::{describe, kind};
use crate::mail::undo::{UndoOffer, UNDO_LASTS};
use crate::model::Model;
use crate::session::MailSession;
use crate::strings::{count, fmt, text, S};
use postaci_ews::model::{ContactInfo, ItemId, MailboxAddress, NewContact};
use postaci_ews::EwsError;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;
use tokio::sync::broadcast;
use tokio::task::AbortHandle;

/// Your contacts are read this many at a time.
pub const PAGE_SIZE: i32 = 100;
/// How long typing in the directory search must pause before it searches.
pub const TYPING_PAUSE: Duration = Duration::from_millis(400);
/// The fewest letters the directory is searched for as you type (Enter searches for fewer too).
pub const MIN_TYPED_LETTERS: usize = 3;
/// The directory gives at most this many; at this many the status says to narrow the search.
const DIRECTORY_LIMIT: usize = 100;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ContactSource {
    /// The personal Contacts folder.
    #[default]
    Mine,
    /// The company directory (GAL).
    Directory,
}

/// What the page shows.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ContactsState {
    pub source: ContactSource,
    pub search_text: String,
    pub contacts: Vec<ContactItem>,
    /// Whether the list goes under letters (your contacts without a search).
    pub by_letter: bool,
    /// A place in `contacts`.
    pub selected: Option<usize>,
    pub has_more: bool,
    pub is_loading: bool,
    pub error_message: Option<String>,
    /// "12 kişi", "3 sonuç", "Kişi güncellendi." and the like; empty for none.
    pub status_text: String,
    pub undo: Option<UndoOffer>,
}

impl ContactsState {
    /// The list as shown: under letters, or in one group without a heading.
    pub fn groups(&self) -> Vec<ContactGroup> {
        groups(&self.contacts, self.by_letter)
    }

    pub fn selected_item(&self) -> Option<&ContactItem> {
        self.selected.and_then(|i| self.contacts.get(i))
    }

    pub fn is_directory(&self) -> bool {
        self.source == ContactSource::Directory
    }

    pub fn is_empty(&self) -> bool {
        self.contacts.is_empty() && !self.is_loading
    }

    /// The directory's hint before a search, "Kişi bulunamadı." after one.
    pub fn empty_text(&self) -> &'static str {
        if self.is_directory() && self.search_text.trim().is_empty() {
            text(S::Contacts_DirectoryHint)
        } else {
            text(S::Contacts_NoneFound)
        }
    }

    pub fn search_placeholder(&self) -> &'static str {
        text(if self.is_directory() { S::Contacts_SearchDirectoryPlaceholder } else { S::Contacts_SearchMinePlaceholder })
    }

    /// E-posta, Dosya gönder and Toplantı: the selected contact has an address.
    pub fn can_send_mail(&self) -> bool {
        self.selected_item().is_some_and(ContactItem::has_email)
    }

    /// Düzenle and Sil: one of your own contacts is selected.
    pub fn can_edit(&self) -> bool {
        self.selected_item().is_some_and(|c| !c.is_directory_entry())
    }

    pub fn can_delete(&self) -> bool {
        self.can_edit()
    }

    /// "Kişilerime ekle": a directory entry with an address is selected.
    pub fn can_add_to_contacts(&self) -> bool {
        self.selected_item().is_some_and(|c| c.is_directory_entry() && c.has_email())
    }
}

/// What the page tells the shell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContactsNotice {
    /// The server refused the password: the app asks for it again. Sent once.
    PasswordRefused,
}

/// The Contacts page.
#[derive(Clone)]
pub struct ContactsViewModel {
    inner: Arc<Inner>,
}

struct Inner {
    session: Arc<MailSession>,
    state: Model<ContactsState>,
    notices: broadcast::Sender<ContactsNotice>,
    work: Mutex<Work>,
}

/// What the page keeps for itself: the work in flight (newest wins).
#[derive(Default)]
struct Work {
    initialized: bool,
    load_gen: u64,
    next_offset: i32,
    typing: Option<AbortHandle>,
    undo_id: u64,
    /// The deleted contact's id in Deleted Items, while Undo is offered.
    undo: Option<(u64, ItemId)>,
    undo_close: Option<AbortHandle>,
    password_told: bool,
}

impl ContactsViewModel {
    pub fn new(session: Arc<MailSession>) -> ContactsViewModel {
        let state = ContactsState { by_letter: true, ..ContactsState::default() };
        ContactsViewModel {
            inner: Arc::new(Inner {
                session,
                state: Model::new(state),
                notices: broadcast::channel(4).0,
                work: Mutex::new(Work::default()),
            }),
        }
    }

    pub fn state(&self) -> &Model<ContactsState> {
        &self.inner.state
    }

    pub fn session(&self) -> &Arc<MailSession> {
        &self.inner.session
    }

    pub fn notices(&self) -> broadcast::Receiver<ContactsNotice> {
        self.inner.notices.subscribe()
    }

    fn work(&self) -> MutexGuard<'_, Work> {
        self.inner.work.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The first time the page shows: your contacts.
    pub async fn initialize(&self) {
        if std::mem::replace(&mut self.work().initialized, true) {
            return;
        }
        // Cut off before the list came (the page was left): the next time the page shows loads again.
        struct Unfinished<'a>(&'a ContactsViewModel);
        impl Drop for Unfinished<'_> {
            fn drop(&mut self) {
                self.0.work().initialized = false;
                self.0.inner.state.update(|s| s.is_loading = false);
            }
        }
        let unfinished = Unfinished(self);
        self.load(true).await;
        std::mem::forget(unfinished);
    }

    /// Kişilerim or Şirket rehberi: nothing selected, the other list loads.
    pub async fn set_source(&self, source: ContactSource) {
        let changed = self.inner.state.update(|s| {
            let changed = s.source != source;
            if changed {
                s.source = source;
                s.selected = None;
                s.status_text.clear();
            }
            changed
        });
        if changed {
            self.load(true).await;
        }
    }

    /// The search box changed. The directory is searched as you type, once the typing pauses, from three letters; an
    /// emptied box empties the list. Your own contacts are searched on Enter ([`search`](Self::search)).
    pub fn set_search_text(&self, value: &str) {
        let directory = self.inner.state.update(|s| {
            s.search_text = value.to_owned();
            s.is_directory()
        });
        if !directory {
            return;
        }
        let typed = value.trim().to_owned();
        let me = self.clone();
        let task = tokio::spawn(async move {
            tokio::time::sleep(TYPING_PAUSE).await;
            if typed.is_empty() {
                me.work().load_gen += 1; // a search on its way is not shown
                me.inner.state.update(|s| {
                    s.selected = None;
                    s.contacts.clear();
                    s.status_text.clear();
                    s.is_loading = false;
                });
            } else if typed.chars().count() >= MIN_TYPED_LETTERS {
                me.work().typing = None; // the search itself is not cut off by the next key (as in C#), only the wait
                me.load_now(true).await;
            }
        });
        if let Some(old) = self.work().typing.replace(task.abort_handle()) {
            old.abort();
        }
    }

    /// Enter in the search box: searches now.
    pub async fn search(&self) {
        self.load(true).await;
    }

    /// "Daha fazla yükle": the next page of your contacts.
    pub async fn load_more(&self) {
        if self.inner.state.read(|s| !s.has_more || s.is_loading) {
            return;
        }
        self.load(false).await;
    }

    /// Loads now; a search waiting for the typing to pause is dropped.
    async fn load(&self, reset: bool) {
        if let Some(typing) = self.work().typing.take() {
            typing.abort();
        }
        self.load_now(reset).await;
    }

    async fn load_now(&self, reset: bool) {
        let (generation, offset) = {
            let mut w = self.work();
            w.load_gen += 1;
            (w.load_gen, if reset { 0 } else { w.next_offset })
        };
        let (directory, search) = self.inner.state.update(|s| {
            s.is_loading = true;
            s.error_message = None;
            (s.is_directory(), s.search_text.trim().to_owned())
        });
        let client = &self.inner.session.client;
        let result: Result<(Vec<ContactInfo>, bool, String, Option<i32>), EwsError> = if directory {
            client.search_directory(&search).await.map(|items| {
                let status = if items.len() >= DIRECTORY_LIMIT {
                    text(S::Contacts_First100).to_owned()
                } else if items.is_empty() {
                    String::new()
                } else {
                    count(items.len() as i64, S::Common_ResultCount_One, S::Common_ResultCount)
                };
                (items, false, status, None)
            })
        } else {
            let query = (!search.is_empty()).then_some(search.as_str());
            client.find_contacts(offset, PAGE_SIZE, query).await.map(|page| {
                (page.items, !page.is_last_page, count(i64::from(page.total_count), S::Contacts_Count_One, S::Contacts_Count), Some(page.next_offset))
            })
        };
        if self.work().load_gen != generation {
            return; // a newer load, or an emptied search box, has the list
        }
        match result {
            Ok((items, has_more, status, next_offset)) => {
                if let Some(next_offset) = next_offset {
                    self.work().next_offset = next_offset;
                }
                self.inner.state.update(|s| {
                    let items = items.into_iter().map(ContactItem::new);
                    if reset {
                        s.selected = None;
                        s.by_letter = !directory && search.is_empty();
                        s.contacts = items.collect();
                    } else {
                        s.contacts.extend(items);
                    }
                    s.has_more = has_more;
                    s.status_text = status;
                    s.is_loading = false;
                });
            }
            Err(e) => {
                diagnostics::log("contacts.load", &kind(&e));
                self.inner.state.update(|s| s.is_loading = false);
                self.fail(&e, S::Contacts_LoadFailed);
            }
        }
    }

    pub fn select(&self, index: Option<usize>) {
        self.inner.state.update(|s| s.selected = index.filter(|&i| i < s.contacts.len()));
    }

    /// Shows a person (a name in a contact's organization chain or members): selected in the list when there, else
    /// looked up in the company directory by address.
    pub async fn show_person(&self, person: &MailboxAddress) {
        let same = |c: &ContactItem| c.email().is_some_and(|e| e.eq_ignore_ascii_case(person.address.trim()));
        let listed = self.inner.state.update(|s| {
            let at = s.contacts.iter().position(same);
            if at.is_some() {
                s.selected = at;
            }
            at.is_some()
        });
        if listed {
            return;
        }
        self.inner.state.update(|s| {
            s.search_text = person.address.clone(); // looked up below, not as typed
            s.source = ContactSource::Directory;
            s.selected = None;
            s.status_text.clear();
        });
        self.load(true).await;
        self.inner.state.update(|s| s.selected = s.contacts.iter().position(same).or((!s.contacts.is_empty()).then_some(0)));
    }

    /// The selected person, for E-posta, Dosya gönder and Toplantı; none without an address.
    pub fn selected_mailbox(&self) -> Option<MailboxAddress> {
        self.inner.state.read(|s| s.selected_item().and_then(ContactItem::mailbox))
    }

    /// Sil: no question; the contact goes to Deleted Items, with Undo offered.
    pub async fn delete(&self) {
        let Some((index, id, name)) = self.inner.state.read(|s| {
            let c = s.selected_item().filter(|c| !c.is_directory_entry())?;
            Some((s.selected?, c.contact.item_id.clone()?, c.display_name()))
        }) else {
            return;
        };
        match self.inner.session.client.move_items_to(std::slice::from_ref(&id), "deleteditems").await {
            Ok(moved) => {
                self.inner.state.update(|s| {
                    if s.contacts.get(index).is_some_and(|c| c.contact.item_id.as_ref().map(|i| &i.id) == Some(&id.id)) {
                        s.contacts.remove(index);
                    }
                    s.selected = None;
                });
                if let Some(deleted) = moved.into_iter().next().flatten() {
                    self.offer_undo(fmt(S::Mail_UndoDeleted, &[&name]), deleted);
                }
            }
            Err(e) => {
                diagnostics::log("contacts.delete", &kind(&e));
                self.fail(&e, S::Contacts_DeleteFailed);
            }
        }
    }

    fn offer_undo(&self, text: String, deleted: ItemId) {
        let id = {
            let mut w = self.work();
            if let Some(close) = w.undo_close.take() {
                close.abort();
            }
            w.undo_id += 1;
            w.undo = Some((w.undo_id, deleted));
            w.undo_id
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

    /// The undo offer goes.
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

    /// Geri al: moves the deleted contact back to Contacts and, on your contacts, shows it selected again.
    pub async fn undo(&self) {
        let deleted = self.work().undo.take().map(|(_, id)| id);
        self.dismiss_undo();
        let Some(deleted) = deleted else { return };
        let back = match self.inner.session.client.move_items_to(std::slice::from_ref(&deleted), "contacts").await {
            Ok(moved) => moved.into_iter().next().flatten(),
            Err(e) => {
                diagnostics::log("contacts.undo", &kind(&e));
                self.fail_with(&e, describe(&e)); // as the mail list's Undo
                return;
            }
        };
        if self.inner.state.read(ContactsState::is_directory) {
            return;
        }
        self.load(true).await;
        if let Some(back) = back {
            self.select_id(&back.id);
        }
    }

    fn select_id(&self, id: &str) {
        self.inner.state.update(|s| {
            s.selected = s.contacts.iter().position(|c| c.contact.item_id.as_ref().is_some_and(|i| i.id == id));
        });
    }

    /// Kişilerime ekle: copies the selected directory entry into your Contacts folder; the directory list stays.
    pub async fn add_to_contacts(&self) {
        let Some(entry) = self.inner.state.read(|s| s.selected_item().filter(|c| c.is_directory_entry() && c.has_email()).cloned()) else {
            return;
        };
        let name = entry.display_name();
        let (given, surname) = split_name(&name);
        let c = &entry.contact;
        let contact = NewContact {
            given_name: given,
            surname,
            email: entry.email().unwrap_or_default().to_owned(),
            company: c.company.clone().unwrap_or_default(),
            job_title: c.job_title.clone().unwrap_or_default(),
            department: c.department.clone().unwrap_or_default(),
            business_phone: c.business_phone.clone().unwrap_or_default(),
            mobile_phone: c.mobile_phone.clone().unwrap_or_default(),
        };
        if self.save_new(&contact, false).await {
            self.inner.state.update(|s| s.status_text = fmt(S::Contacts_AddedFormat, &[&name]));
        }
    }

    /// Kaydet in the new contact dialog; your contacts reload. False with the error shown when it failed.
    pub async fn create(&self, contact: NewContact) -> bool {
        self.save_new(&contact, true).await
    }

    async fn save_new(&self, contact: &NewContact, reload: bool) -> bool {
        match self.inner.session.client.create_contact(contact).await {
            Ok(_) => {
                if reload && !self.inner.state.read(ContactsState::is_directory) {
                    self.load(true).await;
                }
                true
            }
            Err(e) => {
                diagnostics::log("contacts.create", &kind(&e));
                self.fail(&e, S::Contacts_SaveFailed);
                false
            }
        }
    }

    /// Kaydet in the edit dialog for the contact it opened on (by its id, as the list may have reloaded meanwhile): it
    /// stays selected after the reload.
    pub async fn update(&self, id: &ItemId, changes: NewContact) -> bool {
        match self.inner.session.client.update_contact(id, &changes).await {
            Ok(()) => {
                self.load(true).await;
                self.select_id(&id.id);
                self.inner.state.update(|s| s.status_text = text(S::Contacts_Updated).to_owned());
                true
            }
            Err(e) => {
                diagnostics::log("contacts.update", &kind(&e));
                self.fail(&e, S::Contacts_UpdateFailed);
                false
            }
        }
    }

    pub fn dismiss_error(&self) {
        self.inner.state.update(|s| s.error_message = None);
    }

    fn fail(&self, e: &EwsError, message: S) {
        self.fail_with(e, fmt(message, &[&describe(e)]));
    }

    fn fail_with(&self, e: &EwsError, message: String) {
        if matches!(e, EwsError::PasswordRefused) {
            self.inner.state.update(|s| s.error_message = Some(text(S::Mail_PasswordRefused).to_owned()));
            if !std::mem::replace(&mut self.work().password_told, true) {
                let _ = self.inner.notices.send(ContactsNotice::PasswordRefused);
            }
            return;
        }
        self.inner.state.update(|s| s.error_message = Some(message));
    }
}

/// A name split at its first space: "Ayşe Nur Kaya" is "Ayşe" and "Nur Kaya".
pub fn split_name(name: &str) -> (String, String) {
    match name.trim().split_once(' ') {
        Some((given, rest)) => (given.to_owned(), rest.trim().to_owned()),
        None => (name.trim().to_owned(), String::new()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mail::fixtures::{clock, ME};
    use crate::preferences::UserPreferences;
    use crate::settings::AccountSettings;
    use postaci_ews::fake::{envelope, ok_body, FakeEwsServer, FakeReply};
    use postaci_ews::model::{ContactInfo, ItemId};
    use std::time::Duration;

    fn view(server: &FakeEwsServer) -> ContactsViewModel {
        let account = AccountSettings { email: ME.into(), ..AccountSettings::default() };
        ContactsViewModel::new(Arc::new(MailSession::new(server.client(), account, UserPreferences::default(), clock())))
    }

    /// A page of your contacts: `(id, name, address)`.
    fn page(contacts: &[(&str, &str, &str)], total: usize, offset: usize, last: bool) -> String {
        let items: String = contacts
            .iter()
            .map(|(id, name, address)| {
                let email = if address.is_empty() {
                    String::new()
                } else {
                    format!(r#"<t:EmailAddresses><t:Entry Key="EmailAddress1">{address}</t:Entry></t:EmailAddresses>"#)
                };
                format!(r#"<t:Contact><t:ItemId Id="{id}" ChangeKey="c" /><t:DisplayName>{name}</t:DisplayName>{email}</t:Contact>"#)
            })
            .collect();
        ok_body(
            "FindItem",
            &format!(
                r#"<m:RootFolder IndexedPagingOffset="{offset}" TotalItemsInView="{total}" IncludesLastItemInRange="{last}"><t:Items>{items}</t:Items></m:RootFolder>"#
            ),
        )
    }

    /// Directory entries found: `(name, address)`.
    fn directory(people: &[(&str, &str)]) -> String {
        let found: String = people
            .iter()
            .map(|(name, address)| {
                format!(
                    r#"<t:Resolution><t:Mailbox><t:Name>{name}</t:Name><t:EmailAddress>{address}</t:EmailAddress><t:RoutingType>SMTP</t:RoutingType><t:MailboxType>Mailbox</t:MailboxType></t:Mailbox>
                       <t:Contact><t:DisplayName>{name}</t:DisplayName><t:JobTitle>Uzman</t:JobTitle><t:Department>Finans</t:Department><t:CompanyName>Şirket</t:CompanyName></t:Contact></t:Resolution>"#
                )
            })
            .collect();
        format!(
            r#"<m:ResolveNamesResponse><m:ResponseMessages><m:ResolveNamesResponseMessage ResponseClass="Success"><m:ResponseCode>NoError</m:ResponseCode>
              <m:ResolutionSet TotalItemsInView="{n}" IncludesLastItemInRange="true">{found}</m:ResolutionSet>
            </m:ResolveNamesResponseMessage></m:ResponseMessages></m:ResolveNamesResponse>"#,
            n = people.len()
        )
    }

    fn moved(id: &str) -> String {
        ok_body("MoveItem", &format!(r#"<m:Items><t:Contact><t:ItemId Id="{id}" ChangeKey="mv" /></t:Contact></m:Items>"#))
    }

    fn contact(name: &str, address: Option<&str>) -> ContactItem {
        ContactItem::new(ContactInfo {
            item_id: Some(ItemId { id: name.to_owned(), change_key: None }),
            display_name: name.to_owned(),
            email: address.map(str::to_owned),
            ..ContactInfo::default()
        })
    }

    fn names(vm: &ContactsViewModel) -> Vec<String> {
        vm.state().read(|s| s.contacts.iter().map(ContactItem::display_name).collect())
    }

    fn selected(vm: &ContactsViewModel) -> Option<String> {
        vm.state().read(|s| s.selected_item().map(ContactItem::display_name))
    }

    const MINE: [(&str, &str, &str); 3] =
        [("C1", "Ayşe Kaya", "ayse@sirket.com"), ("C2", "Can Demir", "can@sirket.com"), ("C3", "Kemal Aksoy", "kemal@deniz.com")];

    #[tokio::test]
    async fn your_contacts_load_under_their_letters_with_a_count() {
        let server = FakeEwsServer::new();
        server.on("FindItem", &page(&MINE, 3, 3, true));
        let vm = view(&server);
        vm.initialize().await;
        vm.initialize().await; // once
        assert_eq!(server.operations(), ["FindItem"]);
        vm.state().read(|s| {
            assert_eq!(s.groups().iter().map(|g| g.key.as_str()).collect::<Vec<_>>(), ["A", "C", "K"]);
            assert_eq!(s.status_text, "3 kişi");
            assert!(!s.has_more && !s.is_loading && !s.is_empty());
            assert_eq!(s.search_placeholder(), text(S::Contacts_SearchMinePlaceholder));
        });
    }

    #[tokio::test(start_paused = true)]
    async fn the_directory_is_searched_as_you_type_from_three_letters() {
        let server = FakeEwsServer::new();
        server.on("ResolveNames", &directory(&[("Emma Clarke", "emma@sirket.com"), ("Emre Ak", "emre@sirket.com")]));
        let vm = view(&server);
        vm.set_source(ContactSource::Directory).await;
        assert_eq!(vm.state().read(|s| s.empty_text()), "Şirket rehberinde aramak için yukarıya en az 3 harf yazın.");
        vm.set_search_text("Em");
        tokio::time::sleep(Duration::from_millis(500)).await;
        assert!(server.operations().is_empty()); // too short to search as typed
        vm.set_search_text("Emma");
        tokio::time::sleep(Duration::from_millis(399)).await;
        assert!(server.operations().is_empty()); // the typing has not paused yet
        tokio::time::sleep(Duration::from_millis(10)).await;
        assert_eq!(names(&vm), ["Emma Clarke", "Emre Ak"]);
        vm.state().read(|s| {
            let groups = s.groups();
            assert_eq!(groups.len(), 1);
            assert!(!groups[0].has_key()); // results have no letters
            assert_eq!(s.status_text, "2 sonuç");
            assert_eq!(s.contacts[0].second_line(), "Uzman · Finans");
        });
        vm.set_search_text("");
        tokio::time::sleep(Duration::from_millis(500)).await;
        assert!(names(&vm).is_empty());
        assert_eq!(vm.state().read(|s| s.status_text.clone()), "");
        assert_eq!(server.operations(), ["ResolveNames"]);
    }

    #[tokio::test(start_paused = true)]
    async fn your_own_contacts_are_not_searched_as_you_type() {
        let server = FakeEwsServer::new();
        server.on("FindItem", &page(&MINE, 3, 3, true)).on("FindItem", &page(&MINE[1..2], 1, 1, true));
        let vm = view(&server);
        vm.initialize().await;
        vm.set_search_text("Can");
        tokio::time::sleep(Duration::from_millis(500)).await;
        assert_eq!(names(&vm).len(), 3); // Enter searches them
        vm.search().await;
        assert_eq!(names(&vm), ["Can Demir"]);
        vm.state().read(|s| {
            assert!(!s.groups()[0].has_key()); // a search has no letters
            assert_eq!(s.empty_text(), "Kişi bulunamadı.");
        });
        let query = server.requests()[1].descendants().into_iter().find(|d| d.local() == "QueryString").map(|q| q.value());
        assert_eq!(query.as_deref(), Some("Can"));
    }

    #[tokio::test(start_paused = true)]
    async fn a_search_typed_away_leaves_the_list_empty() {
        let server = FakeEwsServer::new();
        server.on_reply(
            "ResolveNames",
            FakeReply::After(Duration::from_secs(1), Box::new(FakeReply::Status(200, envelope(&directory(&[("Emma Clarke", "emma@sirket.com")]))))),
        );
        let vm = view(&server);
        vm.set_source(ContactSource::Directory).await;
        vm.set_search_text("Emm");
        tokio::time::sleep(Duration::from_millis(450)).await; // the search is on its way
        assert_eq!(server.operations(), ["ResolveNames"]);
        vm.set_search_text("");
        tokio::time::sleep(Duration::from_secs(3)).await; // and has answered
        assert!(names(&vm).is_empty());
        vm.state().read(|s| {
            assert_eq!(s.status_text, "");
            assert!(!s.is_loading);
            assert!(s.is_empty());
        });

        // The same with a search started by Enter.
        server.on_reply(
            "ResolveNames",
            FakeReply::After(Duration::from_secs(1), Box::new(FakeReply::Status(200, envelope(&directory(&[("Emma Clarke", "emma@sirket.com")]))))),
        );
        vm.set_search_text("Em");
        let searching = {
            let vm = vm.clone();
            tokio::spawn(async move { vm.search().await })
        };
        tokio::time::sleep(Duration::from_millis(50)).await;
        assert_eq!(server.operations(), ["ResolveNames", "ResolveNames"]);
        vm.set_search_text("");
        tokio::time::sleep(Duration::from_secs(3)).await;
        searching.await.unwrap();
        assert!(names(&vm).is_empty());
        assert_eq!(vm.state().read(|s| s.status_text.clone()), "");
    }

    #[tokio::test]
    async fn the_directory_says_when_there_are_too_many_to_show() {
        let server = FakeEwsServer::new();
        let many: Vec<(String, String)> = (0..100).map(|i| (format!("Kişi {i:03}"), format!("k{i}@sirket.com"))).collect();
        let many: Vec<(&str, &str)> = many.iter().map(|(n, a)| (n.as_str(), a.as_str())).collect();
        server.on("ResolveNames", &directory(&many));
        let vm = view(&server);
        vm.set_source(ContactSource::Directory).await;
        vm.set_search_text("Kişi");
        vm.search().await;
        assert_eq!(vm.state().read(|s| s.status_text.clone()), "İlk 100 sonuç gösteriliyor; aramayı daraltın.");
    }

    #[tokio::test]
    async fn the_directory_tab_does_not_keep_the_contact_count() {
        let server = FakeEwsServer::new();
        server.on("FindItem", &page(&MINE[..1], 10, 1, false));
        let vm = view(&server);
        vm.initialize().await;
        assert_ne!(vm.state().read(|s| s.status_text.clone()), "");
        vm.set_source(ContactSource::Directory).await;
        assert_eq!(vm.state().read(|s| s.status_text.clone()), "");
        assert!(vm.state().read(|s| s.contacts.is_empty() && s.is_directory()));
    }

    #[tokio::test]
    async fn more_contacts_load_under_the_first_page() {
        let server = FakeEwsServer::new();
        server.on("FindItem", &page(&MINE[..2], 3, 2, false)).on("FindItem", &page(&MINE[2..], 3, 3, true));
        let vm = view(&server);
        vm.initialize().await;
        assert!(vm.state().read(|s| s.has_more));
        vm.select(Some(1));
        vm.load_more().await;
        assert_eq!(names(&vm), ["Ayşe Kaya", "Can Demir", "Kemal Aksoy"]);
        assert_eq!(selected(&vm).as_deref(), Some("Can Demir"));
        assert!(!vm.state().read(|s| s.has_more));
        let offset = server.requests()[1].descendants().into_iter().find(|d| d.local() == "IndexedPageItemView").and_then(|v| v.attr_value("Offset").map(str::to_owned));
        assert_eq!(offset.as_deref(), Some("2"));
    }

    #[tokio::test]
    async fn someone_in_the_list_is_selected_there() {
        let server = FakeEwsServer::new();
        let vm = view(&server);
        vm.state().update(|s| s.contacts = vec![contact("Elif Kaya", Some("elif@sirket.com")), contact("Can Demir", Some("can@sirket.com"))]);
        vm.show_person(&MailboxAddress { name: Some("Can Demir".into()), address: "CAN@sirket.com".into() }).await;
        assert_eq!(selected(&vm).as_deref(), Some("Can Demir"));
        assert!(server.operations().is_empty());
    }

    #[tokio::test]
    async fn someone_else_is_looked_up_in_the_directory() {
        let server = FakeEwsServer::new();
        server.on("ResolveNames", &directory(&[("Can Demir", "can@sirket.com")]));
        let vm = view(&server);
        vm.show_person(&MailboxAddress { name: Some("Can Demir".into()), address: "can@sirket.com".into() }).await;
        vm.state().read(|s| {
            assert!(s.is_directory());
            assert_eq!(s.search_text, "can@sirket.com");
            assert_eq!(s.selected_item().and_then(ContactItem::email), Some("can@sirket.com"));
        });
        assert_eq!(server.operations(), ["ResolveNames"]);
    }

    #[tokio::test]
    async fn the_actions_ask_for_the_selected_person() {
        let vm = view(&FakeEwsServer::new());
        assert!(!vm.state().read(ContactsState::can_send_mail));
        vm.state().update(|s| s.contacts = vec![contact("Elif Kaya", Some("elif@sirket.com"))]);
        vm.select(Some(0));
        assert!(vm.state().read(ContactsState::can_send_mail));
        assert_eq!(vm.selected_mailbox(), Some(MailboxAddress { name: Some("Elif Kaya".into()), address: "elif@sirket.com".into() }));
    }

    #[tokio::test]
    async fn a_contact_without_an_address_has_no_actions() {
        let vm = view(&FakeEwsServer::new());
        vm.state().update(|s| s.contacts = vec![contact("Adressiz", None)]);
        vm.select(Some(0));
        vm.state().read(|s| {
            assert!(!s.can_send_mail());
            assert!(s.can_edit() && s.can_delete());
            assert!(!s.can_add_to_contacts());
        });
        assert_eq!(vm.selected_mailbox(), None);
    }

    #[tokio::test]
    async fn deleting_a_contact_asks_nothing_and_undo_brings_it_back_selected() {
        let server = FakeEwsServer::new();
        server
            .on("FindItem", &page(&MINE, 3, 3, true))
            .on("MoveItem", &moved("C3-DEL"))
            .on("MoveItem", &moved("C3-BACK"))
            .on("FindItem", &page(&[MINE[0], MINE[1], ("C3-BACK", "Kemal Aksoy", "kemal@deniz.com")], 3, 3, true));
        let vm = view(&server);
        vm.initialize().await;
        vm.select(Some(2));
        vm.delete().await;
        assert_eq!(names(&vm), ["Ayşe Kaya", "Can Demir"]);
        vm.state().read(|s| {
            assert_eq!(s.selected, None);
            assert_eq!(s.undo.as_ref().map(|u| u.text.as_str()), Some("“Kemal Aksoy” silindi"));
        });
        let to = |i: usize| server.requests()[i].descendants().into_iter().find(|d| d.local() == "DistinguishedFolderId").and_then(|f| f.attr_value("Id").map(str::to_owned));
        assert_eq!(to(1).as_deref(), Some("deleteditems"));

        vm.undo().await;

        assert_eq!(to(2).as_deref(), Some("contacts"));
        let back = server.requests()[2].descendants().into_iter().find(|d| d.local() == "ItemId").and_then(|i| i.attr_value("Id").map(str::to_owned));
        assert_eq!(back.as_deref(), Some("C3-DEL"));
        assert_eq!(names(&vm).len(), 3);
        assert_eq!(selected(&vm).as_deref(), Some("Kemal Aksoy"));
        vm.state().read(|s| {
            assert_eq!(s.undo, None);
            assert_eq!(s.error_message, None);
        });
    }

    #[tokio::test]
    async fn undo_in_the_directory_brings_the_contact_back_without_touching_the_list() {
        let server = FakeEwsServer::new();
        server
            .on("FindItem", &page(&MINE, 3, 3, true))
            .on("MoveItem", &moved("C3-DEL"))
            .on("ResolveNames", &directory(&[("Emma Clarke", "emma@sirket.com")]))
            .on("MoveItem", &moved("C3-BACK"));
        let vm = view(&server);
        vm.initialize().await;
        vm.select(Some(2));
        vm.delete().await;
        vm.set_source(ContactSource::Directory).await;
        vm.set_search_text("Emma");
        vm.search().await;
        vm.select(Some(0));

        vm.undo().await;

        assert_eq!(server.operations(), ["FindItem", "MoveItem", "ResolveNames", "MoveItem"]);
        assert_eq!(names(&vm), ["Emma Clarke"]);
        assert_eq!(selected(&vm).as_deref(), Some("Emma Clarke"));
    }

    #[tokio::test(start_paused = true)]
    async fn the_undo_offer_goes_after_a_while() {
        let server = FakeEwsServer::new();
        server.on("FindItem", &page(&MINE, 3, 3, true)).on("MoveItem", &moved("C3-DEL"));
        let vm = view(&server);
        vm.initialize().await;
        vm.select(Some(2));
        vm.delete().await;
        assert!(vm.state().read(|s| s.undo.is_some()));
        tokio::time::sleep(crate::mail::undo::UNDO_LASTS + Duration::from_millis(10)).await;
        assert!(vm.state().read(|s| s.undo.is_none()));
        vm.undo().await; // nothing left to undo
        assert_eq!(server.operations(), ["FindItem", "MoveItem"]);
    }

    #[tokio::test]
    async fn adding_a_directory_entry_copies_it_into_your_contacts() {
        let server = FakeEwsServer::new();
        server
            .on("ResolveNames", &directory(&[("Ayşe Nur Kaya", "aysenur@sirket.com")]))
            .on("CreateItem", &ok_body("CreateItem", r#"<m:Items><t:Contact><t:ItemId Id="N" ChangeKey="c" /></t:Contact></m:Items>"#));
        let vm = view(&server);
        vm.set_source(ContactSource::Directory).await;
        vm.set_search_text("Ayşe");
        vm.search().await;
        vm.select(Some(0));
        assert!(vm.state().read(ContactsState::can_add_to_contacts));
        assert!(!vm.state().read(ContactsState::can_edit));
        vm.add_to_contacts().await;
        let created = server.request("CreateItem");
        let value = |name: &str| created.descendants().into_iter().find(|d| d.local() == name).map(|d| d.value());
        assert_eq!(value("GivenName").as_deref(), Some("Ayşe"));
        assert_eq!(value("Surname").as_deref(), Some("Nur Kaya"));
        assert_eq!(value("Department").as_deref(), Some("Finans"));
        assert_eq!(vm.state().read(|s| s.status_text.clone()), "Ayşe Nur Kaya kişilerinize eklendi.");
        assert_eq!(server.operations(), ["ResolveNames", "CreateItem"]); // the directory list stays
    }

    #[tokio::test]
    async fn a_new_contact_reloads_your_contacts() {
        let server = FakeEwsServer::new();
        server
            .on("FindItem", &page(&MINE[..1], 1, 1, true))
            .on("CreateItem", &ok_body("CreateItem", r#"<m:Items><t:Contact><t:ItemId Id="N" ChangeKey="c" /></t:Contact></m:Items>"#))
            .on("FindItem", &page(&[MINE[0], ("N", "Zeynep Ak", "")], 2, 2, true));
        let vm = view(&server);
        vm.initialize().await;
        let saved = vm.create(NewContact { given_name: "Zeynep".into(), surname: "Ak".into(), ..NewContact::default() }).await;
        assert!(saved);
        assert_eq!(names(&vm), ["Ayşe Kaya", "Zeynep Ak"]);
    }

    #[tokio::test(start_paused = true)]
    async fn a_first_load_cut_off_runs_again_next_time() {
        let server = FakeEwsServer::new();
        server.on_reply("FindItem", FakeReply::After(Duration::from_secs(1), Box::new(FakeReply::Status(200, envelope(&page(&MINE, 3, 3, true))))));
        server.on("FindItem", &page(&MINE, 3, 3, true));
        let vm = view(&server);
        let opening = {
            let vm = vm.clone();
            tokio::spawn(async move { vm.initialize().await })
        };
        tokio::time::sleep(Duration::from_millis(100)).await;
        opening.abort(); // the page was left before the list came
        let _ = opening.await;
        vm.initialize().await;
        assert_eq!(names(&vm), ["Ayşe Kaya", "Can Demir", "Kemal Aksoy"]);
        assert!(!vm.state().read(|s| s.is_loading));
    }

    #[tokio::test(start_paused = true)]
    async fn erasing_below_three_letters_while_a_search_runs_ends_the_wait() {
        let server = FakeEwsServer::new();
        server.on_reply(
            "ResolveNames",
            FakeReply::After(Duration::from_secs(1), Box::new(FakeReply::Status(200, envelope(&directory(&[("Emma Clarke", "emma@sirket.com")]))))),
        );
        let vm = view(&server);
        vm.set_source(ContactSource::Directory).await;
        vm.set_search_text("Emm");
        tokio::time::sleep(Duration::from_millis(450)).await; // the search is on its way
        vm.set_search_text("Em");
        tokio::time::sleep(Duration::from_secs(3)).await;
        assert!(!vm.state().read(|s| s.is_loading));
    }

    #[tokio::test(start_paused = true)]
    async fn an_older_page_does_not_move_where_the_next_one_starts() {
        let server = FakeEwsServer::new();
        server
            .on("FindItem", &page(&MINE[..2], 3, 2, false))
            .on_reply("FindItem", FakeReply::After(Duration::from_secs(1), Box::new(FakeReply::Status(200, envelope(&page(&MINE[2..], 300, 200, false))))))
            .on("FindItem", &page(&MINE[..2], 3, 2, false))
            .on("FindItem", &page(&MINE[2..], 3, 3, true));
        let vm = view(&server);
        vm.initialize().await;
        let more = {
            let vm = vm.clone();
            tokio::spawn(async move { vm.load_more().await })
        };
        tokio::time::sleep(Duration::from_millis(50)).await;
        vm.search().await; // Enter, while "Daha fazla yükle" is on its way
        let _ = more.await;
        vm.load_more().await;
        let offset = server.requests()[3].descendants().into_iter().find(|d| d.local() == "IndexedPageItemView").and_then(|v| v.attr_value("Offset").map(str::to_owned));
        assert_eq!(offset.as_deref(), Some("2"));
    }

    #[tokio::test]
    async fn an_edit_saves_the_contact_it_opened_on_after_the_list_changed() {
        let server = FakeEwsServer::new();
        server
            .on("FindItem", &page(&MINE, 3, 3, true))
            .on("FindItem", &page(&[MINE[2], MINE[1]], 2, 2, true))
            .on("UpdateItem", &ok_body("UpdateItem", r#"<m:Items><t:Contact><t:ItemId Id="C1" ChangeKey="c1" /></t:Contact></m:Items>"#))
            .on("FindItem", &page(&MINE, 3, 3, true));
        let vm = view(&server);
        vm.initialize().await;
        let opened = vm.state().read(|s| s.contacts[0].contact.item_id.clone()).unwrap(); // Ayşe Kaya
        vm.search().await; // the list reloads while the dialog is open; Ayşe's place is someone else's now
        let saved = vm.update(&opened, NewContact { given_name: "Ayşe".into(), surname: "Kara".into(), ..NewContact::default() }).await;
        assert!(saved);
        let id = server.requests()[2].descendants().into_iter().find(|d| d.local() == "ItemId").and_then(|v| v.attr_value("Id").map(str::to_owned));
        assert_eq!(id.as_deref(), Some("C1"));
        assert_eq!(selected(&vm).as_deref(), Some("Ayşe Kaya"));
    }

    #[tokio::test]
    async fn an_update_keeps_the_contact_selected() {
        let server = FakeEwsServer::new();
        server
            .on("FindItem", &page(&MINE, 3, 3, true))
            .on("UpdateItem", &ok_body("UpdateItem", r#"<m:Items><t:Contact><t:ItemId Id="C2" ChangeKey="c2" /></t:Contact></m:Items>"#))
            .on("FindItem", &page(&[MINE[0], ("C2", "Can Demirci", "can@sirket.com"), MINE[2]], 3, 3, true));
        let vm = view(&server);
        vm.initialize().await;
        vm.select(Some(1));
        let saved = vm
            .update(&ItemId { id: "C2".into(), change_key: Some("c".into()) }, NewContact { given_name: "Can".into(), surname: "Demirci".into(), email: "can@sirket.com".into(), ..NewContact::default() })
            .await;
        assert!(saved);
        assert_eq!(selected(&vm).as_deref(), Some("Can Demirci"));
        assert_eq!(vm.state().read(|s| s.status_text.clone()), "Kişi güncellendi.");
    }

    #[tokio::test]
    async fn a_failed_save_says_why() {
        let server = FakeEwsServer::new(); // nothing queued: the server fails
        let vm = view(&server);
        let saved = vm.create(NewContact { given_name: "Zeynep".into(), ..NewContact::default() }).await;
        assert!(!saved);
        assert!(vm.state().read(|s| s.error_message.clone()).unwrap().starts_with("Kişi kaydedilemedi: "));
    }
}
