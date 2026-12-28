//! The contacts page and the person card against the demo mailbox (C# `ContactsListTests`, `DeleteUndoTests`' contact
//! row and `CalendarContactsTests`' contacts half).

use crate::{DemoMailbox, DemoTransport, EWS_URL};
use chrono::{Local, TimeZone};
use postaci_core::clock::Clock;
use postaci_core::contacts::card::{CardOptions, PersonCardViewModel};
use postaci_core::contacts::form::ContactForm;
use postaci_core::contacts::item::ContactItem;
use postaci_core::contacts::view_model::{ContactSource, ContactsViewModel};
use postaci_core::mail::main::MainViewModel;
use postaci_core::preferences::UserPreferences;
use postaci_core::session::MailSession;
use postaci_core::settings::AccountSettings;
use postaci_core::strings::{fmt, Lang, S};
use postaci_ews::model::{MailboxAddress, NewContact};
use std::sync::Arc;
use std::time::Duration;

fn session(lang: Lang) -> (Arc<MailSession>, DemoTransport) {
    let now = Local.with_ymd_and_hms(2026, 10, 28, 10, 0, 0).unwrap();
    let demo = DemoTransport::new(DemoMailbox::new(lang, now));
    let account = AccountSettings { email: demo.mailbox().me.address.clone(), ews_url: EWS_URL.into(), ..AccountSettings::default() };
    let session = MailSession::new(demo.client(), account, UserPreferences::default(), Clock::fixed(now.fixed_offset()));
    (Arc::new(session), demo)
}

fn names(vm: &ContactsViewModel) -> Vec<String> {
    vm.state().read(|s| s.contacts.iter().map(ContactItem::display_name).collect())
}

fn select(vm: &ContactsViewModel, name: &str) {
    let at = names(vm).iter().position(|n| n == name);
    assert!(at.is_some(), "{name}");
    vm.select(at);
}

#[tokio::test]
async fn the_contact_list_and_directory_are_filled() {
    let (session, _demo) = session(Lang::Tr);
    let vm = ContactsViewModel::new(session);
    vm.initialize().await;
    let listed = names(&vm);
    assert_eq!(listed.len(), 10); // the colleagues but me, and two from outside
    assert!(listed.contains(&"Kemal Aksoy".to_owned()) && listed.contains(&"Nazlı Erdem".to_owned()));
    assert!(!listed.contains(&"Deniz Kaya".to_owned()));
    vm.state().read(|s| {
        assert_eq!(s.status_text, "10 kişi");
        assert!(!s.has_more);
        let letters: Vec<String> = s.groups().into_iter().map(|g| g.key).collect();
        assert_eq!(letters, ["A", "B", "C", "E", "K", "M", "N", "S", "Z"]); // in the alphabet's order
        let kemal = s.contacts.iter().find(|c| c.display_name() == "Kemal Aksoy").unwrap();
        assert_eq!(kemal.second_line(), "Satın Alma Müdürü · Denizyolu Taşımacılık");
    });

    vm.set_source(ContactSource::Directory).await;
    vm.set_search_text("Emre");
    vm.search().await;
    assert_eq!(names(&vm), ["Emre Çelik"]);
    assert_eq!(vm.state().read(|s| s.contacts[0].second_line()), "BT Destek Uzmanı · Bilgi Teknolojileri");
}

#[tokio::test]
async fn your_own_contacts_are_searched_on_enter() {
    let (session, _demo) = session(Lang::En);
    let vm = ContactsViewModel::new(session);
    vm.initialize().await;
    vm.set_search_text("Emma");
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert_eq!(names(&vm).len(), 10); // not as typed
    vm.search().await;
    assert_eq!(names(&vm), ["Emma Clarke"]);
}

#[tokio::test]
async fn a_new_contact_is_listed_and_can_be_edited() {
    let (session, demo) = session(Lang::Tr);
    let vm = ContactsViewModel::new(session);
    vm.initialize().await;
    let created = vm
        .create(NewContact {
            given_name: "Okan".into(),
            surname: "Bulut".into(),
            email: "okan@bulut.example".into(),
            company: "Bulut Gemi".into(),
            ..NewContact::default()
        })
        .await;
    assert!(created);
    assert_eq!(names(&vm).len(), 11);
    let at = names(&vm).iter().position(|n| n == "Okan Bulut").unwrap();
    assert_eq!(names(&vm)[at - 1], "Nazlı Erdem"); // in its place by name
    vm.select(Some(at));

    let saved = vm
        .update(&vm.state().read(|s| s.contacts[at].contact.item_id.clone()).unwrap(), NewContact { given_name: "Okan".into(), surname: "Bulutlu".into(), mobile_phone: "0555 111 22 33".into(), ..NewContact::default() })
        .await;

    assert!(saved);
    vm.state().read(|s| {
        let okan = s.selected_item().unwrap();
        assert_eq!(okan.display_name(), "Okan Bulutlu");
        assert_eq!(okan.mobile_phone(), "0555 111 22 33");
        assert_eq!(okan.email(), None); // an emptied field is cleared
        assert_eq!(okan.contact.given_name.as_deref(), Some("Okan"));
        assert_eq!(s.status_text, "Kişi güncellendi.");
    });
    assert!(demo.mailbox().contacts.iter().any(|c| c.person.name == "Okan Bulutlu"));
}

#[tokio::test]
async fn deleting_a_contact_asks_nothing_and_undo_brings_it_back_selected() {
    let (session, demo) = session(Lang::Tr);
    let vm = ContactsViewModel::new(session);
    vm.search().await;
    let count = names(&vm).len();
    select(&vm, "Kemal Aksoy");

    vm.delete().await;

    assert!(!names(&vm).contains(&"Kemal Aksoy".to_owned()));
    assert!(!demo.mailbox().contacts.iter().any(|c| c.person.name == "Kemal Aksoy")); // in Deleted Items
    assert_eq!(vm.state().read(|s| s.undo.clone()).map(|u| u.text), Some(fmt(S::Mail_UndoDeleted, &[&"Kemal Aksoy"])));

    vm.undo().await;

    assert!(vm.state().read(|s| s.undo.is_none()));
    assert!(demo.mailbox().contacts.iter().any(|c| c.person.name == "Kemal Aksoy"));
    assert_eq!(names(&vm).len(), count);
    assert_eq!(vm.state().read(|s| s.selected_item().map(ContactItem::display_name)).as_deref(), Some("Kemal Aksoy"));
    assert_eq!(vm.state().read(|s| s.error_message.clone()), None);
}

#[tokio::test]
async fn a_directory_entry_added_to_your_contacts_is_there() {
    let (session, demo) = session(Lang::Tr);
    let vm = ContactsViewModel::new(session);
    vm.show_person(&MailboxAddress { name: Some("Emre Çelik".into()), address: "emre.celik@kuzeylojistik.example".into() }).await;
    assert!(vm.state().read(|s| s.is_directory() && s.can_add_to_contacts()));
    vm.add_to_contacts().await;
    assert_eq!(vm.state().read(|s| s.status_text.clone()), "Emre Çelik kişilerinize eklendi.");
    let added = demo.mailbox().contacts.iter().filter(|c| c.person.name == "Emre Çelik").count();
    assert_eq!(added, 2); // already a contact, and now again
}

#[tokio::test]
async fn the_card_shows_the_last_three_messages_but_not_the_open_one() {
    let (session, demo) = session(Lang::Tr);
    let (elif, mut mail) = {
        let mailbox = demo.mailbox();
        let elif = mailbox.people.iter().find(|p| p.name == "Elif Yıldız").unwrap().address.clone();
        let mail: Vec<_> =
            mailbox.messages.iter().filter(|m| m.from.address == elif && ["inbox", "routes"].contains(&m.folder_id.as_str())).map(|m| (m.received, m.id.clone())).collect();
        (elif, mail)
    };
    mail.sort_by_key(|(at, _)| std::cmp::Reverse(*at));
    let card = PersonCardViewModel::new(session);
    let options = CardOptions { mail_folders: vec!["inbox".into(), "routes".into()], except_message: Some(mail[0].1.clone()), ..CardOptions::default() };

    card.load_with(MailboxAddress { name: None, address: elif }, options).await;

    let expected: Vec<_> = mail.iter().skip(1).take(3).map(|(_, id)| id.clone()).collect();
    assert!(!expected.is_empty());
    card.state().read(|s| {
        assert_eq!(s.recent_mail.iter().map(|m| m.item_id.id.clone()).collect::<Vec<_>>(), expected);
        assert!(s.today_strip.is_some());
    });
}

#[tokio::test]
async fn someone_added_to_your_contacts_is_known_the_next_time() {
    let (session, _demo) = session(Lang::Tr);
    let card = PersonCardViewModel::new(session.clone());
    let kemal = MailboxAddress { name: Some("Kemal Aksoy".into()), address: "kemal.aksoy@denizyolu.example".into() };
    card.load(kemal).await;
    assert_eq!(card.state().read(|s| (s.is_in_directory(), s.title(), s.organization())), (false, "Satın Alma Müdürü".to_owned(), "Denizyolu Taşımacılık".to_owned()));

    let ece = MailboxAddress { name: Some("Ece Tan".into()), address: "ece.tan@baska.example".into() };
    card.load(ece.clone()).await;
    assert!(card.state().read(|s| s.contact.is_none()));
    session.client.create_contact(&ContactForm::for_person(&ece).build().unwrap()).await.unwrap();
    card.load(ece).await;
    assert_eq!(card.state().read(|s| s.contact.as_ref().map(|c| c.display_name.clone())).as_deref(), Some("Ece Tan"));
}

#[tokio::test]
async fn a_persons_messages_are_found_in_every_folder() {
    let (session, demo) = session(Lang::Tr);
    let (elif, elsewhere) = {
        let mailbox = demo.mailbox();
        let elif = mailbox.people.iter().find(|p| p.name == "Elif Yıldız").unwrap().address.clone();
        let elsewhere = mailbox.messages.iter().find(|m| m.folder_id == "routes" && m.from.address == elif).unwrap().id.clone();
        (elif, elsewhere)
    };
    let vm = MainViewModel::new(session);
    vm.initialize().await;

    vm.show_messages_from(&MailboxAddress { name: None, address: elif.clone() }, Some(&elsewhere)).await;

    vm.state().read(|s| {
        assert!(!s.messages.is_empty());
        assert!(s.messages.iter().all(|m| m.summary.from.as_ref().is_some_and(|f| f.address == elif)));
        assert_eq!(s.selected_message.as_deref().and_then(|k| s.row(k)).map(|r| r.id.id.as_str()), Some(elsewhere.as_str()));
    });
}

#[tokio::test]
async fn the_demo_card_has_a_chain_a_reply_and_members() {
    let (session, demo) = session(Lang::Tr);
    let (burak, team) = {
        let mailbox = demo.mailbox();
        let burak = mailbox.people.iter().find(|p| p.name == "Burak Şahin").unwrap().address.clone();
        (burak, mailbox.groups[0].0.address.clone())
    };
    let card = PersonCardViewModel::new(session.clone());
    card.load(MailboxAddress { name: Some("Burak Şahin".into()), address: burak }).await;
    card.state().read(|s| {
        assert_eq!(s.title(), "Depo Sorumlusu");
        assert_eq!(s.managers.iter().map(|m| m.display_name.as_str()).collect::<Vec<_>>(), ["Elif Yıldız"]);
        assert!(s.automatic_reply_text().contains("yıllık izindeyim"));
        assert!(s.today.is_some());
    });

    card.load(MailboxAddress { name: None, address: team }).await;
    card.state().read(|s| {
        assert!(s.person.as_ref().unwrap().is_distribution_list);
        assert_eq!(s.members.as_ref().unwrap().members.len(), 5);
        assert_eq!(s.today, None);
    });

    card.load(MailboxAddress { name: Some("Kemal Aksoy".into()), address: "kemal.aksoy@denizyolu.example".into() }).await;
    assert!(card.state().read(|s| s.shows_not_in_directory())); // a contact from outside is not in the directory
}
