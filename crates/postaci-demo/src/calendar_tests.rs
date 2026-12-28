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

// The mail page's meeting band (C# `MeetingInvitationTests`, `MeetingCancellationTests`, `MeetingReplyTests`).

use postaci_core::calendar::band::MeetingBand;
use postaci_core::mail::list::MailState;
use postaci_core::mail::main::{MailEvent, MainViewModel};
use postaci_ews::model::{ItemId, MeetingResponse};
use std::time::Duration;

fn mail(conversations: bool) -> (MainViewModel, DemoTransport) {
    let now = Local.with_ymd_and_hms(2026, 10, 28, 10, 0, 0).unwrap();
    let demo = DemoTransport::new(DemoMailbox::new(Lang::Tr, now));
    let account = AccountSettings { email: demo.mailbox().me.address.clone(), ews_url: EWS_URL.into(), ..AccountSettings::default() };
    let preferences = UserPreferences { conversation_view: conversations, ..UserPreferences::default() };
    let session = MailSession::new(demo.client(), account, preferences, Clock::fixed(now.fixed_offset()));
    (MainViewModel::new(Arc::new(session)), demo)
}

async fn until(vm: &MainViewModel, done: impl Fn(&MailState) -> bool) {
    let mut changes = vm.state().subscribe();
    let wait = async {
        while !vm.state().read(&done) {
            changes.changed().await.unwrap();
        }
    };
    tokio::time::timeout(Duration::from_secs(10), wait).await.expect("the page never got there");
}

async fn opened_mail(conversations: bool) -> (MainViewModel, DemoTransport) {
    let (vm, demo) = mail(conversations);
    vm.initialize().await;
    until(&vm, |s| !s.messages.is_empty() && !s.is_loading_list).await;
    (vm, demo)
}

fn row_of(vm: &MainViewModel, class: &str) -> String {
    vm.state().read(|s| s.messages.iter().find(|m| m.summary.item_class == class).map(|m| m.key())).expect(class)
}

async fn open_row(vm: &MainViewModel, key: &str) {
    vm.set_selection(&[key.to_owned()]);
    let key = key.to_owned();
    until(vm, move |s| s.selected_message.as_deref() == Some(key.as_str()) && s.current.is_some() && !s.is_loading_message).await;
}

#[tokio::test]
async fn the_demo_invitation_is_for_a_meeting_in_the_calendar_and_answering_it_files_it_away() {
    let now = Local.with_ymd_and_hms(2026, 10, 28, 10, 0, 0).unwrap();
    let demo = DemoTransport::new(DemoMailbox::new(Lang::En, now));
    let client = demo.client();
    let invitation = demo.mailbox().messages.iter().find(|m| m.item_class == "IPM.Schedule.Meeting.Request").unwrap().id.clone();
    let invitation = ItemId::new(invitation, None);

    let meeting = client.get_meeting_invitation(&invitation).await.unwrap().unwrap();
    let item = demo.mailbox().events.iter().find(|e| Some(&e.id) == meeting.calendar_item_id.as_ref().map(|i| &i.id)).unwrap().clone();
    assert_eq!((item.start, item.end, item.location.clone()), (meeting.start, meeting.end, meeting.location.clone()));
    assert_eq!(meeting.organizer.as_ref().map(|o| o.address.clone()), Some(item.organizer.address.clone()));
    let band = MeetingBand::new(meeting.clone(), &client.find_appointments(meeting.start, meeting.end).await.unwrap(), false, None, now.fixed_offset());
    assert!(band.show_buttons());

    client.respond_to_meeting(&invitation, MeetingResponse::Accept, true).await.unwrap();

    let inbox = client.find_items("inbox", 0, 100, None).await.unwrap();
    assert!(!inbox.items.iter().any(|m| m.item_id.id == invitation.id));
    let answered = MeetingBand::new(meeting.clone(), &client.find_appointments(meeting.start, meeting.end).await.unwrap(), false, None, now.fixed_offset());
    assert!(answered.is_answered());
    assert_eq!(answered.answered_text(), "Kabul ettiniz, takviminizde");
}

#[tokio::test]
async fn the_demo_cancellation_is_for_a_cancelled_meeting_that_removing_takes_off_the_calendar() {
    let (_, demo) = calendar();
    let client = demo.client();
    let cancellation = demo.mailbox().messages.iter().find(|m| m.item_class == "IPM.Schedule.Meeting.Canceled").unwrap().id.clone();
    let cancellation = ItemId::new(cancellation, None);

    let meeting = client.get_meeting_invitation(&cancellation).await.unwrap().unwrap();
    let item = meeting.calendar_item_id.clone().unwrap().id;
    let calendar = client.find_appointments(meeting.start, meeting.end).await.unwrap();
    assert!(calendar.iter().any(|e| e.item_id.id == item && e.is_cancelled));

    client.remove_meeting_from_calendar(&cancellation).await.unwrap();

    assert!(!client.find_appointments(meeting.start, meeting.end).await.unwrap().iter().any(|e| e.item_id.id == item));
}

#[tokio::test]
async fn opening_an_invitation_shows_its_meeting_with_the_message() {
    let (vm, _demo) = opened_mail(false).await;
    // Whenever a message shows, its band is there with it, not filled in after.
    let mut changes = vm.state().subscribe();
    let watcher = {
        let vm = vm.clone();
        tokio::spawn(async move {
            let mut seen = Vec::new();
            while changes.changed().await.is_ok() {
                seen.push(vm.state().read(|s| (s.current.is_some(), s.is_meeting_request(), s.invitation.is_some())));
                if seen.iter().any(|(current, request, _)| *current && *request) {
                    break;
                }
            }
            seen
        })
    };
    open_row(&vm, &row_of(&vm, "IPM.Schedule.Meeting.Request")).await;
    let seen = watcher.await.unwrap();
    assert!(seen.iter().filter(|(current, request, _)| *current && *request).all(|(_, _, band)| *band), "{seen:?}");
    vm.state().read(|s| {
        assert!(s.is_meeting_request());
        assert!(s.shows_meeting_band());
        assert_eq!(s.meeting_band_name(), text(S::Mail_MeetingInvitation));
        assert!(s.invitation.as_ref().unwrap().show_buttons());
    });

    let plain = vm.state().read(|s| s.messages.iter().find(|m| m.summary.item_class == "IPM.Note").map(|m| m.key())).unwrap();
    open_row(&vm, &plain).await;
    vm.state().read(|s| {
        assert!(!s.is_meeting_request() && !s.shows_meeting_band());
        assert!(s.invitation.is_none());
    });
}

#[tokio::test]
async fn opening_a_cancellation_shows_its_band_and_removing_the_meeting_says_so() {
    let (vm, demo) = opened_mail(false).await;
    open_row(&vm, &row_of(&vm, "IPM.Schedule.Meeting.Canceled")).await;
    until(&vm, |s| s.invitation.is_some()).await;
    vm.state().read(|s| {
        assert!(s.is_meeting_cancellation());
        assert!(!s.is_meeting_request()); // no answers to give
        assert!(s.shows_meeting_band());
        assert_eq!(s.meeting_band_name(), text(S::Mail_MeetingCancelled));
        assert!(s.invitation.as_ref().unwrap().can_remove_from_calendar());
    });

    vm.remove_from_calendar().await;

    vm.state().read(|s| {
        assert!(s.invitation.as_ref().unwrap().is_removed_from_calendar());
        assert_eq!(s.status_text, text(S::Meeting_RemovedFromCalendar));
    });
    assert!(!demo.mailbox().events.iter().any(|e| e.is_cancelled));
}

#[tokio::test]
async fn opening_a_reply_shows_its_band() {
    let (vm, _demo) = opened_mail(false).await;
    let key = row_of(&vm, "IPM.Schedule.Meeting.Resp.Pos");
    let from = vm.state().read(|s| s.row(&key).and_then(|r| r.summary.from.clone())).unwrap();
    open_row(&vm, &key).await;
    until(&vm, |s| s.invitation.is_some()).await;
    vm.state().read(|s| {
        assert!(s.is_meeting_reply());
        assert!(!s.is_meeting_request());
        assert!(s.shows_meeting_band());
        assert_eq!(s.meeting_band_name(), text(S::Mail_MeetingResponse));
        assert_eq!(s.invitation.as_ref().unwrap().reply_text(), fmt(S::Meeting_ReplyAccepted, &[&from.display()]));
    });
}

#[tokio::test]
async fn answering_from_a_plain_row_takes_it_off_the_list() {
    let (vm, demo) = opened_mail(false).await;
    let key = row_of(&vm, "IPM.Schedule.Meeting.Request");
    open_row(&vm, &key).await;

    vm.respond_to_meeting(MeetingResponse::Tentative).await;

    vm.state().read(|s| {
        assert!(s.row(&key).is_none());
        assert_eq!(s.status_text, text(S::Meeting_TentativeSent));
    });
    let mailbox = demo.mailbox();
    assert_eq!(mailbox.messages.iter().find(|m| m.item_class == "IPM.Schedule.Meeting.Request").unwrap().folder_id, "deleteditems");
    assert!(mailbox.events.iter().any(|e| e.subject == "Müşteri hazırlığı" && e.my_response == "Tentative"));
}

#[tokio::test]
async fn a_double_click_on_an_answer_sends_one_answer() {
    // A conversation row stays in the list while the answer goes, so the row alone does not stop a second answer.
    let (vm, demo) = opened_mail(true).await;
    let key = vm.state().read(|s| s.messages.iter().find(|m| m.summary.item_class == "IPM.Schedule.Meeting.Request" || m.summary.subject == "Müşteri ziyareti: hazırlık toplantısı").map(|m| m.key())).unwrap();
    open_row(&vm, &key).await;
    until(&vm, |s| s.is_meeting_request()).await;

    tokio::join!(vm.respond_to_meeting(MeetingResponse::Accept), vm.respond_to_meeting(MeetingResponse::Accept));

    assert_eq!(demo.mailbox().answers_sent, 1);
}

#[tokio::test]
async fn a_double_click_on_remove_from_calendar_sends_it_once() {
    let (vm, demo) = opened_mail(false).await;
    open_row(&vm, &row_of(&vm, "IPM.Schedule.Meeting.Canceled")).await;
    until(&vm, |s| s.invitation.is_some()).await;

    tokio::join!(vm.remove_from_calendar(), vm.remove_from_calendar());

    assert_eq!(demo.mailbox().answers_sent, 1);
    vm.state().read(|s| assert!(s.error_message.is_none()));
}

#[tokio::test]
async fn answering_from_a_conversation_row_reloads_the_list() {
    let (vm, demo) = opened_mail(true).await;
    let key = vm.state().read(|s| s.messages.iter().find(|m| m.summary.item_class == "IPM.Schedule.Meeting.Request" || m.summary.subject == "Müşteri ziyareti: hazırlık toplantısı").map(|m| m.key())).unwrap();
    assert!(vm.state().read(|s| s.row(&key).unwrap().conversation.is_some()));
    open_row(&vm, &key).await;
    until(&vm, |s| s.is_meeting_request()).await;

    vm.respond_to_meeting(MeetingResponse::Accept).await;
    until(&vm, |s| !s.is_loading_list).await;

    vm.state().read(|s| {
        assert_eq!(s.status_text, text(S::Meeting_Accepted));
        assert!(!s.messages.iter().any(|m| m.summary.subject == "Müşteri ziyareti: hazırlık toplantısı"));
    });
    assert!(demo.mailbox().events.iter().any(|e| e.subject == "Müşteri hazırlığı" && e.my_response == "Accept"));
}

#[tokio::test]
async fn show_in_calendar_tells_the_app_the_meeting_and_its_start() {
    let (vm, demo) = opened_mail(false).await;
    open_row(&vm, &row_of(&vm, "IPM.Schedule.Meeting.Request")).await;
    let mut events = vm.events();

    vm.show_in_calendar();

    let meeting = demo.mailbox().events.iter().find(|e| e.my_response == "NoResponseReceived").unwrap().clone();
    match events.try_recv().unwrap() {
        MailEvent::ShowInCalendar { item_id, start } => assert_eq!((item_id, start), (meeting.id, meeting.start)),
        other => panic!("{other:?}"),
    }
}

// Writing to the demo calendar straight through EWS (C# `DemoEwsHandler.CreateEvents`, `UpdateItem`, `Availability`).

use chrono::{Datelike, Timelike, Weekday};
type Span = chrono::Duration;
use postaci_ews::model::{FreeBusyStatus, NewAppointment, RecurrenceKind, RecurrencePattern, Time};

fn demo_now() -> Time {
    Local.with_ymd_and_hms(2026, 10, 28, 10, 0, 0).unwrap().fixed_offset()
}

fn appointment(subject: &str, start: Time, minutes: i64) -> NewAppointment {
    NewAppointment {
        subject: subject.into(),
        start,
        end: start + Span::minutes(minutes),
        html_body: "<p>Not</p>".into(),
        reminder_minutes: Some(15),
        free_busy: FreeBusyStatus::Busy,
        ..NewAppointment::default()
    }
}

fn address_of(demo: &DemoTransport, name: &str) -> String {
    demo.mailbox().people.iter().find(|p| p.name == name).map(|p| p.address.clone()).unwrap()
}

fn series_of(demo: &DemoTransport, subject: &str) -> Vec<crate::mailbox::DemoEvent> {
    let mut events: Vec<_> = demo.mailbox().events.iter().filter(|e| e.subject == subject).cloned().collect();
    events.sort_by_key(|e| e.start);
    events
}

#[tokio::test]
async fn a_new_event_is_in_the_calendar() {
    let (_, demo) = calendar();
    let elif = address_of(&demo, "Elif Yıldız");
    let mut new = appointment("Sınama etkinliği", demo_now() + Span::days(1), 30);
    new.location = "Toplantı Odası 2".into();
    new.required_attendees = vec![elif.to_uppercase()];
    new.reminder_minutes = Some(30);
    new.free_busy = FreeBusyStatus::Tentative;

    let id = demo.client().create_appointment(&new).await.unwrap();

    let mailbox = demo.mailbox();
    let e = mailbox.events.iter().find(|e| e.id == id.id).expect("created");
    assert_eq!((e.subject.as_str(), e.location.as_str()), ("Sınama etkinliği", "Toplantı Odası 2"));
    assert_eq!((e.start, e.end), (new.start, new.end));
    assert_eq!((e.my_response, e.free_busy, e.reminder_minutes), ("Organizer", "Tentative", Some(30)));
    assert_eq!(e.organizer, mailbox.me);
    assert_eq!(e.attendees.iter().map(|p| p.address.as_str()).collect::<Vec<_>>(), [elif.as_str()]);
    assert!(e.series_id.is_none() && !e.is_all_day);
    assert!(e.body_html.contains("Not"));
}

#[tokio::test]
async fn a_weekday_series_skips_the_weekend() {
    let (_, demo) = calendar();
    let monday = Local.with_ymd_and_hms(2026, 11, 2, 8, 0, 0).unwrap().fixed_offset();
    let mut new = appointment("Günlük kısa toplantı", monday, 15);
    new.recurrence = Some(RecurrencePattern { kind: RecurrenceKind::Weekdays, until: Some(monday.date_naive() + Span::days(10)) });

    let id = demo.client().create_appointment(&new).await.unwrap();

    let occurrences = series_of(&demo, "Günlük kısa toplantı");
    assert_eq!(occurrences.len(), 9);
    assert_eq!(occurrences[0].id, id.id);
    assert!(occurrences.iter().all(|e| e.series_id.is_some() && e.series_id == occurrences[0].series_id));
    assert!(occurrences.iter().all(|e| !matches!(e.start.weekday(), Weekday::Sat | Weekday::Sun)));
    assert!(occurrences.iter().all(|e| e.end - e.start == Span::minutes(15) && e.start.time() == monday.time()));
}

#[tokio::test]
async fn updating_an_occurrence_changes_only_it() {
    let (_, demo) = calendar();
    let before = series_of(&demo, "Haftalık özet");
    let first = &before[0];
    let mut change = appointment("Haftalık değerlendirme", first.start + Span::hours(1), 30);
    change.location = String::new();

    demo.client().update_appointment(&ItemId { id: first.id.clone(), change_key: None }, &change, false, false, true, false).await.unwrap();

    let mailbox = demo.mailbox();
    let changed = mailbox.events.iter().find(|e| e.id == first.id).unwrap();
    assert_eq!((changed.subject.as_str(), changed.location.as_str()), ("Haftalık değerlendirme", ""));
    assert_eq!((changed.start, changed.end), (change.start, change.end));
    let second = mailbox.events.iter().find(|e| e.id == before[1].id).unwrap();
    assert_eq!(*second, before[1]);
}

#[tokio::test]
async fn updating_the_series_moves_every_occurrence() {
    let (_, demo) = calendar();
    let before = series_of(&demo, "Haftalık özet");
    let client = demo.client();
    let master = client.get_recurring_master(&ItemId { id: before[1].id.clone(), change_key: None }).await.unwrap();
    assert_eq!(master.event.start, before[0].start);
    let change = appointment("Haftalık değerlendirme", master.event.start + Span::hours(1), 60);

    client.update_appointment(&master.event.item_id, &change, false, false, true, false).await.unwrap();

    let after = series_of(&demo, "Haftalık değerlendirme");
    assert_eq!(after.len(), before.len());
    for (old, new) in before.iter().zip(&after) {
        assert_eq!(new.id, old.id);
        assert_eq!(new.start, old.start + Span::hours(1));
        assert_eq!(new.end - new.start, Span::hours(1));
    }
}

#[tokio::test]
async fn updating_the_series_changes_every_occurrence_as_a_whole() {
    let (_, demo) = calendar();
    let before = series_of(&demo, "Haftalık özet");
    let elif = address_of(&demo, "Elif Yıldız");
    let client = demo.client();
    let master = client.get_recurring_master(&ItemId { id: before[1].id.clone(), change_key: None }).await.unwrap();
    let mut change = appointment("Haftalık özet", master.event.start, 30);
    change.location = "Toplantı Odası 5".into();
    change.html_body = "<p>Yeni gündem</p>".into();
    change.required_attendees = vec![elif.clone()];
    change.reminder_minutes = Some(30);
    change.free_busy = FreeBusyStatus::Tentative;

    client.update_appointment(&master.event.item_id, &change, true, true, false, true).await.unwrap();

    let after = series_of(&demo, "Haftalık özet");
    assert_eq!(after.len(), before.len());
    for (old, new) in before.iter().zip(&after) {
        assert_eq!((new.start, new.end), (old.start, old.end), "the times did not change");
        assert_eq!(new.location, "Toplantı Odası 5");
        assert!(new.body_html.contains("Yeni gündem"), "{}", new.body_html);
        assert_eq!(new.attendees.iter().map(|p| p.address.as_str()).collect::<Vec<_>>(), [elif.as_str()]);
        assert_eq!((new.reminder_minutes, new.free_busy), (Some(30), "Tentative"));
    }
}

#[tokio::test]
async fn moving_sets_the_new_times() {
    let (_, demo) = calendar();
    let event = series_of(&demo, "Kampanya planlaması").remove(0);
    let (start, end) = (event.start + Span::days(1), event.end + Span::days(1) + Span::minutes(30));

    demo.client().move_appointment(&ItemId { id: event.id.clone(), change_key: None }, start, end, false).await.unwrap();

    let moved = series_of(&demo, "Kampanya planlaması").remove(0);
    assert_eq!((moved.start, moved.end), (start, end));
    assert_eq!(moved.subject, event.subject);
}

#[tokio::test]
async fn availability_has_the_peoples_meetings_and_an_error_for_a_stranger() {
    let (_, demo) = calendar();
    let me = demo.mailbox().me.address.clone();
    let elif = address_of(&demo, "Elif Yıldız");
    let (start, end) = (demo_now() - Span::days(7), demo_now() + Span::days(14));
    let expected = |address: &str| {
        demo.mailbox()
            .events
            .iter()
            .filter(|e| !e.is_all_day && e.free_busy != "Free" && e.start < end && e.end > start)
            .filter(|e| e.organizer.address == address || e.attendees.iter().any(|p| p.address == address))
            .count()
    };
    let (mine, hers) = (expected(&me), expected(&elif));
    assert!(mine > 0 && hers > 0);

    let people = demo.client().get_availability(&[me.clone(), elif.clone(), "yok@baska.example".into()], start, end).await.unwrap();

    assert_eq!(people.iter().map(|p| p.address.as_str()).collect::<Vec<_>>(), [me.as_str(), elif.as_str(), "yok@baska.example"]);
    assert_eq!((people[0].busy.len(), people[1].busy.len()), (mine, hers));
    assert!(people[0].error.is_none() && people[1].error.is_none());
    assert!(people[2].busy.is_empty());
    assert!(people[2].error.is_some());
}

// Editing, moving and creating through the calendar page (C# `CalendarEditingTests`, `CalendarSyncTests`,
// `DeleteUndoTests.Moving_a_meeting_asks_with_send_update_on_the_button`).

use postaci_core::calendar::view_model::{RecurrenceScope, ScopeFn};

/// Answers the occurrence-or-series question with `scope`.
fn answer_scope(scope: Option<RecurrenceScope>) -> ScopeFn {
    Arc::new(move |_, _| Box::pin(async move { scope }))
}

fn entry_id(vm: &CalendarViewModel, subject: &str) -> String {
    vm.state().read(|s| s.events.iter().rfind(|e| e.event.subject == subject).map(|e| e.event.item_id.id.clone())).expect(subject)
}

fn entry_times(vm: &CalendarViewModel, subject: &str) -> (Time, Time) {
    vm.state().read(|s| s.events.iter().find(|e| e.event.subject == subject).map(|e| (e.event.start, e.event.end))).expect(subject)
}

#[tokio::test]
async fn editing_the_series_of_an_occurrence_changes_every_occurrence() {
    let (vm, demo) = calendar();
    vm.set_ask_scope(answer_scope(Some(RecurrenceScope::Series)));
    vm.initialize().await;
    let id = entry_id(&vm, "Haftalık özet");
    vm.select(Some(&id)).await;
    assert!(vm.state().read(|s| s.detail.as_ref().is_some_and(|d| d.event().is_recurring)));

    let edited = vm.begin_edit().await.expect("the editor opens");

    // The editor gets the series, which starts with its first occurrence.
    assert!(edited.is_series());
    assert_eq!(edited.event().start, series_of(&demo, "Haftalık özet")[0].start);
    let later = edited.event().start + Span::hours(1);
    let changes = NewAppointment {
        subject: "Haftalık değerlendirme".into(),
        location: edited.event().location.clone(),
        start: later,
        end: later + (edited.event().end - edited.event().start),
        ..NewAppointment::default()
    };
    assert_eq!(vm.update(&edited, changes, false, false, true).await, Ok(()));

    let series = series_of(&demo, "Haftalık değerlendirme");
    assert_eq!(series.len(), 2);
    assert!(series.iter().all(|e| e.start.hour() == 16 && e.end - e.start == Span::hours(1)));
}

#[tokio::test]
async fn choosing_the_occurrence_edits_only_that_occurrence() {
    let (vm, _demo) = calendar();
    vm.set_ask_scope(answer_scope(Some(RecurrenceScope::Occurrence)));
    vm.initialize().await;
    let id = entry_id(&vm, "Haftalık özet");
    vm.select(Some(&id)).await;

    let edited = vm.begin_edit().await.expect("the editor opens");

    assert!(!edited.is_series());
    assert_eq!(edited.event().item_id.id, id);
}

#[tokio::test]
async fn cancelling_the_choice_opens_no_editor_and_deletes_nothing() {
    let (vm, demo) = calendar();
    vm.set_ask_scope(answer_scope(None));
    vm.initialize().await;
    open(&vm, "Haftalık özet").await;
    let count = demo.mailbox().events.len();

    assert!(vm.begin_edit().await.is_none());
    vm.delete().await;

    assert_eq!(demo.mailbox().events.len(), count);
}

#[tokio::test]
async fn resizing_an_event_keeps_its_start_and_sets_the_new_end() {
    let (vm, demo) = calendar();
    vm.initialize().await;
    let id = entry_id(&vm, "Kampanya planlaması");
    let (start, end) = entry_times(&vm, "Kampanya planlaması");
    let new_end = end.with_timezone(&Local).naive_local() + Span::minutes(30);

    vm.resize_event(&id, new_end).await;

    vm.state().read(|s| {
        assert_eq!(s.error_message, None);
        assert_eq!(s.status_text, text(S::Calendar_EventResized));
    });
    let mailbox = demo.mailbox();
    let changed = mailbox.events.iter().find(|e| e.id == id).unwrap();
    assert_eq!(changed.start, start);
    assert_eq!(changed.end.with_timezone(&Local).naive_local(), new_end);
}

#[tokio::test]
async fn moving_a_meeting_asks_with_send_update_on_the_button() {
    let (vm, demo) = calendar();
    let asked = Asked::default();
    vm.set_confirm(record(&asked, false));
    vm.initialize().await;
    let id = entry_id(&vm, "Kampanya planlaması");
    let (start, end) = entry_times(&vm, "Kampanya planlaması");
    let redraws = vm.state().read(|s| s.redraws);

    vm.move_event(&id, start.with_timezone(&Local).naive_local() + Span::hours(1)).await;
    vm.resize_event(&id, end.with_timezone(&Local).naive_local() + Span::minutes(30)).await;

    let send = text(S::Appointment_SendUpdate).to_owned();
    assert_eq!(
        *asked.lock().unwrap(),
        [(text(S::Calendar_MoveMeetingTitle).to_owned(), send.clone()), (text(S::Calendar_ResizeMeetingTitle).to_owned(), send)]
    );
    // Each block goes back where it was.
    assert_eq!(vm.state().read(|s| s.redraws), redraws + 2);
    let mailbox = demo.mailbox();
    let e = mailbox.events.iter().find(|e| e.id == id).unwrap();
    assert_eq!((e.start, e.end), (start, end));
}

#[tokio::test]
async fn a_new_weekday_series_shows_its_occurrences_as_one_series() {
    let (vm, demo) = calendar();
    vm.initialize().await;
    let monday = Local.with_ymd_and_hms(2026, 11, 2, 8, 0, 0).unwrap().fixed_offset();
    let mut new = appointment("Günlük kısa toplantı", monday, 15);
    new.recurrence = Some(RecurrencePattern { kind: RecurrenceKind::Weekdays, until: Some(monday.date_naive() + Span::days(10)) });

    assert_eq!(vm.create(new).await, Ok(()));

    // Two working weeks: Monday to Friday, then Monday to Thursday (the last day).
    assert_eq!(series_of(&demo, "Günlük kısa toplantı").len(), 9);
    let shown = vm.state().read(|s| s.events.iter().filter(|e| e.event.subject == "Günlük kısa toplantı" && e.event.is_recurring).count());
    assert_eq!(shown, 5);
}

#[tokio::test]
async fn changes_wait_while_an_event_is_being_dragged() {
    let (vm, demo) = calendar();
    vm.initialize().await;
    vm.set_dragging(true);
    let removed = {
        let mut mailbox = demo.mailbox();
        let shown = vm.state().read(|s| s.events.iter().map(|e| e.event.item_id.id.clone()).collect::<Vec<_>>());
        let at = mailbox.events.iter().position(|e| shown.contains(&e.id)).unwrap();
        mailbox.events.remove(at).id
    };
    let listed = |vm: &CalendarViewModel| vm.state().read(|s| s.events.iter().any(|e| e.event.item_id.id == removed));

    vm.background_refresh().await;
    assert!(listed(&vm));

    vm.set_dragging(false);
    vm.background_refresh().await;
    assert!(!listed(&vm));
}

#[tokio::test]
async fn creating_an_event_in_another_week_goes_to_it() {
    let (vm, _demo) = calendar();
    vm.initialize().await;
    let start = Local.with_ymd_and_hms(2026, 11, 20, 10, 0, 0).unwrap().fixed_offset();

    assert_eq!(vm.create(appointment("Yıl sonu planı", start, 60)).await, Ok(()));

    vm.state().read(|s| {
        assert_eq!(s.anchor, start.date_naive());
        assert!(s.events.iter().any(|e| e.event.subject == "Yıl sonu planı"));
        assert_eq!(s.status_text, text(S::Calendar_EventCreated));
    });
}
