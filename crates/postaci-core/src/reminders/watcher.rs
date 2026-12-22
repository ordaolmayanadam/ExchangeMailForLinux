//! Reads the mailbox's reminders every minute and reports the ones that are due, once each (C# `ReminderWatcher`).
//! Dismissing and snoozing go to Exchange, so Outlook and phones agree, and are also remembered here: a reminder the
//! user dismissed or snoozed is not shown again (before its snooze ends) even if Exchange still lists it. Reminders of
//! events that are already over are left to Outlook.

use super::{key_of, DueReminder};
use crate::calendar::link::{find_meeting_link, parse_hosts};
use crate::calendar::prep::attendance_text;
use crate::diagnostics;
use crate::error_text::kind;
use crate::session::MailSession;
use postaci_ews::model::{EventReminder, ItemId, Time};
use postaci_ews::EwsError;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::broadcast;

/// How often the reminders are read.
pub const INTERVAL: Duration = Duration::from_secs(60);
/// How long a reminder's notification waits for how attendees answered.
const ATTENDANCE_WAIT: Duration = Duration::from_secs(2);

#[derive(Debug, Clone, PartialEq)]
pub enum ReminderEvent {
    /// A reminder became due.
    Due(DueReminder),
    /// A reminder that was reported is no longer due (dismissed or snoozed elsewhere); its key.
    Gone(String),
}

/// The watcher of one signed-in session. Cloning shares it.
#[derive(Clone)]
pub struct ReminderWatcher(Arc<Inner>);

struct Inner {
    session: Arc<MailSession>,
    seen: Mutex<Seen>,
    events: broadcast::Sender<ReminderEvent>,
}

#[derive(Default)]
struct Seen {
    shown: HashMap<String, DueReminder>,
    dismissed: HashSet<String>,
    snoozed_until: HashMap<String, Time>,
}

impl ReminderWatcher {
    pub fn new(session: Arc<MailSession>) -> ReminderWatcher {
        let (events, _) = broadcast::channel(64);
        ReminderWatcher(Arc::new(Inner { session, seen: Mutex::default(), events }))
    }

    pub fn events(&self) -> broadcast::Receiver<ReminderEvent> {
        self.0.events.subscribe()
    }

    fn now(&self) -> Time {
        self.0.session.clock.now().fixed_offset()
    }

    /// One check: reports newly due reminders and the ones that went away.
    pub async fn check(&self) -> Result<(), EwsError> {
        let now = self.now();
        let reminders = self.0.session.client.get_reminders(now - chrono::Duration::days(1), now + chrono::Duration::days(1)).await?;
        let interval = chrono::Duration::from_std(INTERVAL).unwrap_or_default();
        let (new, gone) = {
            let mut seen = self.0.seen.lock().unwrap();
            let mut due: Vec<(String, EventReminder)> = Vec::new();
            for r in reminders {
                let ready = r.is_calendar
                    && r.reminder_time <= now + interval
                    && r.end > now
                    && !seen.dismissed.contains(&r.item_id.id)
                    && !seen.snoozed_until.get(&r.item_id.id).is_some_and(|until| *until > now);
                let key = key_of(&r);
                if ready && !due.iter().any(|(k, _)| *k == key) {
                    due.push((key, r));
                }
            }
            let gone: Vec<String> = seen.shown.keys().filter(|k| !due.iter().any(|(d, _)| d == *k)).cloned().collect();
            for key in &gone {
                seen.shown.remove(key);
            }
            let new: Vec<(String, EventReminder)> = due.into_iter().filter(|(k, _)| !seen.shown.contains_key(k)).collect();
            (new, gone)
        };
        for key in gone {
            let _ = self.0.events.send(ReminderEvent::Gone(key));
        }
        let count = new.len();
        for (key, reminder) in new {
            let join_url = self.join_url(&reminder).await;
            let due = DueReminder { reminder, join_url };
            {
                let mut seen = self.0.seen.lock().unwrap();
                // Dismissed or snoozed while its details were read: not shown after all.
                if seen.dismissed.contains(&due.reminder.item_id.id) || seen.snoozed_until.get(&due.reminder.item_id.id).is_some_and(|u| *u > now) {
                    continue;
                }
                seen.shown.insert(key, due.clone());
            }
            // Times only: the subject stays out of the log.
            diagnostics::log("Reminder due", &format!("reminder {}, start {}, {count} new", due.reminder.reminder_time.to_rfc3339(), due.reminder.start.to_rfc3339()));
            let _ = self.0.events.send(ReminderEvent::Due(due));
        }
        Ok(())
    }

    /// The meeting address, from the event's details (the reminder itself has only subject, place and time).
    async fn join_url(&self, reminder: &EventReminder) -> Option<String> {
        let hosts = parse_hosts(&self.0.session.preferences.read(|p| p.meeting_hosts.clone()));
        match self.0.session.client.get_appointment(&reminder.item_id).await {
            Ok(detail) => find_meeting_link(detail.join_url.as_deref(), Some(&detail.event.location), Some(&detail.body), &hosts),
            Err(_) => find_meeting_link(None, Some(&reminder.location), None, &hosts),
        }
    }

    /// Checks every minute until the password is refused (trying again could lock the account; signing in again
    /// starts a new watcher). Other failures are logged and the next check tries again. The app ends it by dropping
    /// its task.
    pub async fn run(&self) {
        loop {
            match self.check().await {
                Err(EwsError::PasswordRefused) => {
                    diagnostics::log("Reminders stopped", "PasswordRefused");
                    return;
                }
                Err(e) => diagnostics::log("Reminders", &kind(&e)),
                Ok(()) => {}
            }
            tokio::time::sleep(INTERVAL).await;
        }
    }

    /// Dismisses the reminder in Exchange; it is not shown again here either way.
    pub async fn dismiss(&self, id: &ItemId) {
        self.forget(id, |seen| {
            seen.dismissed.insert(id.id.clone());
        });
        match self.0.session.client.dismiss_reminder(id).await {
            Ok(changed) => diagnostics::log("Reminder dismissed", if changed { "Exchange updated the item" } else { "Exchange reported no change" }),
            // The reminder stays in Exchange; it is not shown here again either way.
            Err(e) => diagnostics::log("Reminder action", &kind(&e)),
        }
    }

    /// Snoozes the reminder in Exchange; it is shown again here when the delay is over.
    pub async fn snooze(&self, id: &ItemId, delay: Duration) {
        let until = self.now() + chrono::Duration::from_std(delay).unwrap_or_default();
        self.forget(id, |seen| {
            seen.snoozed_until.insert(id.id.clone(), until);
        });
        match self.0.session.client.snooze_reminder(id, until).await {
            Ok(changed) => diagnostics::log(
                "Reminder snoozed",
                &format!("{} min, {}", delay.as_secs() / 60, if changed { "Exchange updated the item" } else { "Exchange reported no change" }),
            ),
            // The reminder stays in Exchange and comes back here when the delay is over.
            Err(e) => diagnostics::log("Reminder action", &kind(&e)),
        }
    }

    fn forget(&self, id: &ItemId, remember: impl FnOnce(&mut Seen)) {
        let mut seen = self.0.seen.lock().unwrap();
        remember(&mut seen);
        seen.shown.retain(|_, due| due.reminder.item_id.id != id.id);
    }

    /// How a meeting's attendees answered ("5 kabul, 1 reddetti"), if Exchange tells within two seconds; the reminder
    /// never waits longer.
    pub async fn attendance(&self, due: &DueReminder) -> Option<String> {
        if !due.reminder.is_calendar {
            return None;
        }
        let detail = tokio::time::timeout(ATTENDANCE_WAIT, self.0.session.client.get_appointment(&due.reminder.item_id)).await.ok()?.ok()?;
        let attendees: Vec<_> = detail.required_attendees.into_iter().chain(detail.optional_attendees).collect();
        attendance_text(&attendees)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calendar::fixtures::{appointment, at, event};
    use crate::clock::Clock;
    use crate::preferences::UserPreferences;
    use crate::settings::AccountSettings;
    use postaci_ews::fake::{FakeEwsServer, FakeReply};

    const ACTION_OK: &str = r#"<m:PerformReminderActionResponse ResponseClass="Success"><m:ResponseCode>NoError</m:ResponseCode><m:UpdatedItemIds /></m:PerformReminderActionResponse>"#;

    /// 28 October 2026, 10:00 at +03:00 (07:00 UTC).
    fn now() -> Time {
        at(2026, 10, 28, 10, 0)
    }

    fn watcher(server: &FakeEwsServer, clock: &Clock) -> ReminderWatcher {
        let account = AccountSettings { email: "ben@sirket.com".into(), ..AccountSettings::default() };
        ReminderWatcher::new(Arc::new(MailSession::new(server.client(), account, UserPreferences::default(), clock.clone())))
    }

    /// One `<t:Reminder>`; times in UTC.
    fn reminder(id: &str, subject: &str, location: &str, reminder: &str, start: &str, end: &str, group: &str) -> String {
        format!(
            r#"<t:Reminder><t:Subject>{subject}</t:Subject><t:Location>{location}</t:Location><t:ReminderTime>{reminder}</t:ReminderTime><t:StartDate>{start}</t:StartDate><t:EndDate>{end}</t:EndDate><t:ItemId Id="{id}" ChangeKey="c" /><t:ReminderGroup>{group}</t:ReminderGroup></t:Reminder>"#
        )
    }

    fn reminders(items: &[String]) -> String {
        format!(
            r#"<m:GetRemindersResponse ResponseClass="Success"><m:ResponseCode>NoError</m:ResponseCode><m:Reminders>{}</m:Reminders></m:GetRemindersResponse>"#,
            items.concat()
        )
    }

    /// The inspection (10:00–12:00, reminder 09:45), the quick sync (10:15, reminder now), a task and a meeting whose
    /// reminder is later today.
    fn current() -> String {
        reminders(&[
            reminder("INSPECT", "Depo denetimi", "Depo", "2026-10-28T06:45:00Z", "2026-10-28T07:00:00Z", "2026-10-28T09:00:00Z", "Calendar"),
            reminder("SYNC", "Hızlı görüşme", "", "2026-10-28T07:00:00Z", "2026-10-28T07:15:00Z", "2026-10-28T07:45:00Z", "Calendar"),
            reminder("TASK", "Görev", "", "2026-10-28T06:00:00Z", "2026-10-28T06:00:00Z", "2026-10-28T06:00:00Z", "Task"),
            reminder("LATER", "Akşam", "", "2026-10-28T13:45:00Z", "2026-10-28T14:00:00Z", "2026-10-28T15:00:00Z", "Calendar"),
        ])
    }

    fn details(id: &str, body: &str) -> String {
        appointment(&event(id, "x", now(), now()), body)
    }

    const JITSI_BODY: &str = r#"<t:Body BodyType="HTML">&lt;p&gt;Katılım: &lt;a href="https://jitsi.kuzeylojistik.example/rota-planlama"&gt;bağlantı&lt;/a&gt;&lt;/p&gt;</t:Body>"#;

    fn drain(rx: &mut broadcast::Receiver<ReminderEvent>) -> Vec<ReminderEvent> {
        std::iter::from_fn(|| rx.try_recv().ok()).collect()
    }

    fn due_subjects(events: &[ReminderEvent]) -> Vec<String> {
        let mut subjects: Vec<String> = events.iter().filter_map(|e| if let ReminderEvent::Due(d) = e { Some(d.reminder.subject.clone()) } else { None }).collect();
        subjects.sort();
        subjects
    }

    #[tokio::test]
    async fn due_reminders_are_reported_once_with_their_meeting_and_come_back_after_snoozing() {
        let server = FakeEwsServer::new();
        let clock = Clock::fixed(now());
        // Two checks, the details of the two due meetings, a snooze, a check before the snooze ends and one after.
        server.on("GetReminders", &current()).on("GetReminders", &current());
        server.on("GetItem", &details("INSPECT", "")).on("GetItem", &details("SYNC", JITSI_BODY));
        server.on("PerformReminderAction", ACTION_OK).on("GetReminders", &current()).on("GetReminders", &current());
        server.on("GetItem", &details("SYNC", JITSI_BODY));
        let w = watcher(&server, &clock);
        let mut rx = w.events();
        w.check().await.unwrap();
        w.check().await.unwrap();
        let first = drain(&mut rx);
        // Within its reminder time and not yet over: the inspection and the quick sync; once each.
        assert_eq!(due_subjects(&first), ["Depo denetimi", "Hızlı görüşme"]);
        let sync = first.iter().find_map(|e| match e { ReminderEvent::Due(d) if d.reminder.subject == "Hızlı görüşme" => Some(d.clone()), _ => None }).unwrap();
        assert_eq!(sync.join_url.as_deref(), Some("https://jitsi.kuzeylojistik.example/rota-planlama"));

        w.snooze(&sync.reminder.item_id, Duration::from_secs(5 * 60)).await;
        w.check().await.unwrap();
        assert!(drain(&mut rx).is_empty(), "snoozed: not again before its time");
        clock.set(now() + chrono::Duration::minutes(5));
        w.check().await.unwrap();
        assert_eq!(due_subjects(&drain(&mut rx)), ["Hızlı görüşme"]);
    }

    #[tokio::test]
    async fn a_reminder_is_shown_once_even_when_exchange_moves_its_time_and_not_again_after_dismissing() {
        // The meeting is 14:00–16:00; it is 14:05 and each check reports another reminder time.
        let one = |time: &str| reminders(&[reminder("E1", "Toplantı", "", time, "2026-10-28T11:00:00Z", "2026-10-28T13:00:00Z", "Calendar")]);
        let server = FakeEwsServer::new();
        server.on("GetReminders", &one("2026-10-28T10:45:00Z")).on("GetItem", &details("E1", ""));
        server.on("GetReminders", &one("2026-10-28T11:05:00Z")).on("PerformReminderAction", ACTION_OK);
        server.on("GetReminders", &one("2026-10-28T11:06:00Z"));
        let clock = Clock::fixed(at(2026, 10, 28, 14, 5));
        let w = watcher(&server, &clock);
        let mut rx = w.events();
        w.check().await.unwrap();
        w.check().await.unwrap();
        let shown = drain(&mut rx);
        assert_eq!(due_subjects(&shown), ["Toplantı"], "once, whatever reminder time Exchange reports");
        w.dismiss(&ItemId { id: "E1".into(), change_key: Some("c".into()) }).await;
        w.check().await.unwrap();
        assert!(drain(&mut rx).is_empty(), "dismissed here: never again, even if Exchange still lists it");
    }

    #[tokio::test]
    async fn a_reminder_dismissed_elsewhere_is_gone() {
        let server = FakeEwsServer::new();
        let clock = Clock::fixed(now());
        server.on("GetReminders", &current()).on("GetItem", &details("INSPECT", "")).on("GetItem", &details("SYNC", ""));
        let without_inspection = reminders(&[reminder("SYNC", "Hızlı görüşme", "", "2026-10-28T07:00:00Z", "2026-10-28T07:15:00Z", "2026-10-28T07:45:00Z", "Calendar")]);
        server.on("GetReminders", &without_inspection);
        let w = watcher(&server, &clock);
        let mut rx = w.events();
        w.check().await.unwrap();
        let inspection = drain(&mut rx).into_iter().find_map(|e| match e { ReminderEvent::Due(d) if d.reminder.subject == "Depo denetimi" => Some(d), _ => None }).unwrap();
        w.check().await.unwrap();
        assert_eq!(drain(&mut rx), [ReminderEvent::Gone(inspection.key())]);
    }

    #[tokio::test]
    async fn reminders_of_events_that_are_over_and_of_tasks_are_left_alone() {
        let server = FakeEwsServer::new();
        server.on("GetReminders", &reminders(&[
            reminder("OVER", "Bitti", "", "2026-10-28T05:45:00Z", "2026-10-28T06:00:00Z", "2026-10-28T06:30:00Z", "Calendar"),
            reminder("TASK", "Görev", "", "2026-10-28T06:00:00Z", "2026-10-28T06:00:00Z", "2026-10-28T08:00:00Z", "Task"),
        ]));
        let w = watcher(&server, &Clock::fixed(now()));
        let mut rx = w.events();
        w.check().await.unwrap();
        assert!(drain(&mut rx).is_empty());
    }

    #[tokio::test]
    async fn without_the_details_the_meeting_address_comes_from_the_location() {
        let server = FakeEwsServer::new();
        server.on("GetReminders", &reminders(&[reminder("E1", "Planlama", "https://meet.jit.si/Planlama", "2026-10-28T07:00:00Z", "2026-10-28T07:15:00Z", "2026-10-28T08:00:00Z", "Calendar")]));
        server.on_reply("GetItem", FakeReply::Status(500, "boom".into()));
        let w = watcher(&server, &Clock::fixed(now()));
        let mut rx = w.events();
        w.check().await.unwrap();
        match drain(&mut rx).as_slice() {
            [ReminderEvent::Due(d)] => assert_eq!(d.join_url.as_deref(), Some("https://meet.jit.si/Planlama")),
            other => panic!("{other:?}"),
        }
    }

    #[tokio::test(start_paused = true)]
    async fn reminders_stop_checking_once_the_password_is_refused() {
        let server = FakeEwsServer::new();
        server.on_reply("GetReminders", FakeReply::Status(401, String::new()));
        let w = watcher(&server, &Clock::fixed(now()));
        let run = tokio::spawn({
            let w = w.clone();
            async move { w.run().await }
        });
        tokio::time::sleep(INTERVAL * 5).await;
        assert!(run.is_finished(), "the watcher ended");
        let asked = server.requests().iter().filter(|r| r.local() == "GetReminders").count();
        assert_eq!(asked, 1, "nothing more was sent");
    }

    #[tokio::test]
    async fn attendance_says_how_attendees_answered() {
        let server = FakeEwsServer::new();
        let attendees = r#"<t:RequiredAttendees><t:Attendee><t:Mailbox><t:Name>Ayşe</t:Name><t:EmailAddress>ayse@sirket.com</t:EmailAddress></t:Mailbox><t:ResponseType>Accept</t:ResponseType></t:Attendee><t:Attendee><t:Mailbox><t:Name>Can</t:Name><t:EmailAddress>can@sirket.com</t:EmailAddress></t:Mailbox><t:ResponseType>Decline</t:ResponseType></t:Attendee></t:RequiredAttendees>"#;
        server.on("GetItem", &details("E1", attendees));
        let w = watcher(&server, &Clock::fixed(now()));
        let due = DueReminder {
            reminder: EventReminder {
                item_id: ItemId { id: "E1".into(), change_key: None },
                subject: "s".into(),
                location: String::new(),
                start: now(),
                end: now(),
                reminder_time: now(),
                is_calendar: true,
            },
            join_url: None,
        };
        assert_eq!(w.attendance(&due).await.as_deref(), Some("1 kabul, 1 reddetti"));
    }

    #[tokio::test(start_paused = true)]
    async fn attendance_is_left_out_when_exchange_is_slow() {
        let server = FakeEwsServer::new();
        server.on_reply("GetItem", FakeReply::Never);
        let w = watcher(&server, &Clock::fixed(now()));
        let due = DueReminder {
            reminder: EventReminder {
                item_id: ItemId { id: "E1".into(), change_key: None },
                subject: "s".into(),
                location: String::new(),
                start: now(),
                end: now(),
                reminder_time: now(),
                is_calendar: true,
            },
            join_url: None,
        };
        assert_eq!(w.attendance(&due).await, None);
    }
}
