//! The calendar page against the demo mailbox (C# `DeleteUndoTests`' calendar rows).

use crate::{DemoMailbox, DemoTransport, EWS_URL};
use chrono::{Local, TimeZone};
use postaci_core::calendar::view_model::CalendarViewModel;
use postaci_core::clock::Clock;
use postaci_core::mail::main::{Confirmation, ConfirmFn};
use postaci_core::preferences::UserPreferences;
use postaci_core::session::MailSession;
use postaci_core::settings::AccountSettings;
use postaci_core::strings::{fmt, text, Lang, S};
use std::sync::{Arc, Mutex};

type Asked = Arc<Mutex<Vec<(String, String)>>>;

fn calendar() -> (CalendarViewModel, DemoTransport) {
    let now = Local.with_ymd_and_hms(2026, 10, 28, 10, 0, 0).unwrap();
    let demo = DemoTransport::new(DemoMailbox::new(Lang::Tr, now));
    let account = AccountSettings { email: demo.mailbox().me.address.clone(), ews_url: EWS_URL.into(), ..AccountSettings::default() };
    let session = MailSession::new(demo.client(), account, UserPreferences::default(), Clock::fixed(now.fixed_offset()));
    (CalendarViewModel::new(Arc::new(session)), demo)
}

/// Records each question (its title and the button's text) and answers it.
fn record(asked: &Asked, answer: bool) -> ConfirmFn {
    let asked = asked.clone();
    Arc::new(move |c: Confirmation| {
        asked.lock().unwrap().push((c.title, c.confirm));
        Box::pin(async move { answer })
    })
}

async fn open(vm: &CalendarViewModel, subject: &str) {
    let id = vm.state().read(|s| s.events.iter().find(|e| e.event.subject == subject).map(|e| e.event.item_id.id.clone())).unwrap();
    vm.select(Some(&id)).await;
    assert!(vm.state().read(|s| s.detail.is_some()), "{subject}");
}

fn listed(vm: &CalendarViewModel, subject: &str) -> bool {
    vm.state().read(|s| s.events.iter().any(|e| e.event.subject == subject))
}

fn in_mailbox(demo: &DemoTransport, subject: &str) -> bool {
    demo.mailbox().events.iter().any(|e| e.subject == subject)
}

#[tokio::test]
async fn deleting_an_own_event_asks_nothing_and_undo_puts_it_back() {
    let (vm, demo) = calendar();
    let asked = Asked::default();
    vm.set_confirm(record(&asked, true));
    vm.initialize().await;
    open(&vm, "Lojistik Fuarı").await;

    vm.delete().await;

    assert!(asked.lock().unwrap().is_empty());
    assert!(!in_mailbox(&demo, "Lojistik Fuarı"));
    assert!(!listed(&vm, "Lojistik Fuarı"));
    assert_eq!(vm.state().read(|s| s.undo.clone()).map(|u| u.text), Some(fmt(S::Mail_UndoDeleted, &[&"Lojistik Fuarı"])));

    vm.undo().await;

    assert!(vm.state().read(|s| s.undo.is_none()));
    assert!(in_mailbox(&demo, "Lojistik Fuarı"));
    assert!(listed(&vm, "Lojistik Fuarı"));
}

#[tokio::test]
async fn cancelling_a_meeting_still_asks_with_the_action_on_the_button_and_offers_no_undo() {
    let (vm, demo) = calendar();
    let asked = Asked::default();
    vm.set_confirm(record(&asked, false));
    vm.initialize().await;
    open(&vm, "Kampanya planlaması").await;

    vm.delete().await;

    let title = text(S::Calendar_CancelMeetingTitle).to_owned();
    assert_eq!(*asked.lock().unwrap(), vec![(title.clone(), title)]);
    assert!(in_mailbox(&demo, "Kampanya planlaması")); // "Vazgeç" kept it

    vm.set_confirm(record(&asked, true));
    vm.delete().await;

    assert!(!in_mailbox(&demo, "Kampanya planlaması"));
    assert!(vm.state().read(|s| s.undo.is_none())); // the attendees were told: nothing to undo
}

#[tokio::test]
async fn removing_a_cancelled_meeting_asks_nothing_and_can_be_undone() {
    let (vm, demo) = calendar();
    let asked = Asked::default();
    vm.set_confirm(record(&asked, false));
    vm.initialize().await;
    vm.next().await;
    let subject = "İptal edildi: Tedarikçi değerlendirmesi";
    open(&vm, subject).await;
    assert!(vm.state().read(|s| s.detail.as_ref().unwrap().can_delete()));

    vm.delete().await;

    assert!(asked.lock().unwrap().is_empty());
    assert!(!in_mailbox(&demo, subject));
    assert!(vm.state().read(|s| s.undo.is_some()));

    vm.undo().await;

    assert!(in_mailbox(&demo, subject));
    assert!(listed(&vm, subject));
}
