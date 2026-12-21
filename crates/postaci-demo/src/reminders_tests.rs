//! Reminders against the demo mailbox (C# `RemindersTests.Due_reminders_are_reported_once_with_their_meeting_...`).

use crate::{DemoMailbox, DemoTransport, EWS_URL};
use chrono::{Duration, Local, TimeZone};
use postaci_core::clock::Clock;
use postaci_core::preferences::UserPreferences;
use postaci_core::reminders::watcher::{ReminderEvent, ReminderWatcher};
use postaci_core::session::MailSession;
use postaci_core::settings::AccountSettings;
use postaci_core::strings::Lang;
use std::sync::Arc;

fn demo() -> (DemoTransport, chrono::DateTime<chrono::FixedOffset>) {
    // A Wednesday, 10:00.
    let now = Local.with_ymd_and_hms(2026, 10, 28, 10, 0, 0).unwrap();
    (DemoTransport::new(DemoMailbox::new(Lang::Tr, now)), now.fixed_offset())
}

#[tokio::test]
async fn the_demo_has_a_meeting_whose_reminder_is_due_soon() {
    let (demo, now) = demo();
    let reminders = demo.client().get_reminders(now - Duration::days(1), now + Duration::days(1)).await.unwrap();
    let sync = reminders.iter().find(|r| r.subject == "Hızlı görüşme").expect("the quick sync reminds");
    assert!(sync.is_calendar);
    assert_eq!(sync.reminder_time, sync.start - Duration::minutes(30));
    assert!(sync.start > now && sync.start <= now + Duration::minutes(30), "it starts soon");

    let account = AccountSettings { email: demo.mailbox().me.address.clone(), ews_url: EWS_URL.into(), ..AccountSettings::default() };
    let session = Arc::new(MailSession::new(demo.client(), account, UserPreferences::default(), Clock::fixed(now)));
    let watcher = ReminderWatcher::new(session);
    let mut events = watcher.events();
    watcher.check().await.unwrap();
    let mut due: Vec<_> = std::iter::from_fn(|| events.try_recv().ok())
        .filter_map(|e| if let ReminderEvent::Due(d) = e { Some(d) } else { None })
        .collect();
    due.sort_by(|a, b| a.reminder.subject.cmp(&b.reminder.subject));
    // Within its reminder time and not yet over: the inspection (10:00–12:00) and the quick sync.
    assert_eq!(due.iter().map(|d| d.reminder.subject.as_str()).collect::<Vec<_>>(), ["Depo denetimi", "Hızlı görüşme"]);
    assert_eq!(due[1].join_url.as_deref(), Some("https://jitsi.kuzeylojistik.example/rota-planlama"));
    assert_eq!(due[0].join_url, None);
}

#[tokio::test]
async fn the_quick_syncs_reminder_is_due_at_the_first_check_whenever_the_demo_opens() {
    for minute in 0..60 {
        let local = Local.with_ymd_and_hms(2026, 10, 28, 14, minute, 0).unwrap();
        let now = local.fixed_offset();
        let demo = DemoTransport::new(DemoMailbox::new(Lang::Tr, local));
        let reminders = demo.client().get_reminders(now - Duration::days(1), now + Duration::days(1)).await.unwrap();
        let sync = reminders.iter().find(|r| r.subject == "Hızlı görüşme").expect("the quick sync reminds");
        // The watcher reports what is due within the next minute.
        assert!(sync.reminder_time <= now + Duration::minutes(1), "opened at 14:{minute:02}: {:?}", sync.reminder_time);
        assert!(sync.start > now, "it has not started");
    }
}

#[tokio::test]
async fn dismissed_and_snoozed_reminders_are_remembered() {
    let (demo, now) = demo();
    let client = demo.client();
    let window = (now - Duration::days(1), now + Duration::days(1));
    let reminders = client.get_reminders(window.0, window.1).await.unwrap();
    let sync = reminders.iter().find(|r| r.subject == "Hızlı görüşme").unwrap().clone();
    let inspection = reminders.iter().find(|r| r.subject == "Depo denetimi").unwrap().clone();

    // As Exchange, it names the items it updated.
    assert!(client.snooze_reminder(&sync.item_id, now + Duration::minutes(10)).await.unwrap());
    assert!(client.dismiss_reminder(&inspection.item_id).await.unwrap());
    let reminders = client.get_reminders(window.0, window.1).await.unwrap();
    let snoozed = reminders.iter().find(|r| r.subject == "Hızlı görüşme").unwrap();
    assert_eq!(snoozed.reminder_time, now + Duration::minutes(10));
    assert!(!reminders.iter().any(|r| r.subject == "Depo denetimi"), "dismissed");
    // All-day events do not remind.
    assert!(reminders.iter().all(|r| demo.mailbox().events.iter().any(|e| e.id == r.item_id.id && !e.is_all_day)));
}
