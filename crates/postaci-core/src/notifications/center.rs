//! Which notifications are shown, and what their buttons and clicks ask the app to do (C# `ShellPage.OnNewMail`,
//! `IsBusyNowAsync`, `NotificationService`'s activation). The desktop's notification server sits behind [`Notifier`];
//! the center remembers which of its notices is about what, closes them when they are no longer needed (the mail was
//! read, the reminder was dismissed elsewhere) and turns what the server sends back into [`NoticeCommand`]s.

use super::content::{self, ActionKey, Notice};
use super::quiet;
use super::text::markup;
use crate::calendar::band::is_invitation;
use crate::diagnostics;
use crate::error_text::kind;
use crate::mail::main::MainViewModel;
use crate::reminders::timing::default_snooze;
use crate::reminders::DueReminder;
use crate::session::MailSession;
use postaci_ews::model::{ItemId, MailSummary, MeetingResponse, Time};
use std::collections::{HashMap, HashSet};
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// What a [`Notifier`] call gives back, later.
pub type NoticeFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// What the notification server can do, as it says when asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Capabilities {
    /// Buttons on a notification.
    pub actions: bool,
    /// Markup in the body (`&`, `<` and `>` have to be escaped).
    pub body_markup: bool,
}

/// The desktop's notification server.
pub trait Notifier: Send + Sync {
    fn capabilities(&self) -> Capabilities;
    /// Shows a notice; its id on the server, none when it could not be shown.
    fn show(&self, notice: &Notice) -> NoticeFuture<'_, Option<u32>>;
    fn close(&self, id: u32) -> NoticeFuture<'_, ()>;
}

/// What the notification server sends back.
#[derive(Debug, Clone, PartialEq)]
pub enum NotifierEvent {
    /// A button, or the notification itself, was clicked.
    Action { id: u32, key: String },
    /// The notification went (closed, timed out, or closed by the app).
    Closed { id: u32 },
    /// The token that lets the app bring its window to the front for the action that follows.
    Token { id: u32, token: String },
}

/// What a click on a notification asks the app to do.
#[derive(Debug, Clone, PartialEq)]
pub enum NoticeCommand {
    /// The window, to the front.
    Show,
    /// An inbox message, opened.
    OpenMessage(String),
    /// The inbox.
    OpenInbox,
    MarkRead(String),
    Delete(String),
    Respond(String, MeetingResponse),
    OpenCalendar,
    /// The calendar, at this meeting.
    Prepare { id: String, start: Time },
    Snooze { id: ItemId, delay: Duration },
    Dismiss(ItemId),
    /// The online meeting's address, opened in the browser.
    Join(String),
}

impl NoticeCommand {
    /// The command shows the window (the activation token is for it).
    pub fn shows_window(&self) -> bool {
        matches!(self, NoticeCommand::Show | NoticeCommand::OpenMessage(_) | NoticeCommand::OpenInbox | NoticeCommand::OpenCalendar | NoticeCommand::Prepare { .. })
    }
}

/// A command and the token that came with its click.
#[derive(Debug, Clone, PartialEq)]
pub struct Activation {
    pub command: NoticeCommand,
    pub token: Option<String>,
}

/// What a shown notice is about.
#[derive(Debug, Clone)]
enum Shown {
    /// New mail: its messages, of which these are still unread; one message has its id.
    Mail { single: Option<String>, unread: HashSet<String> },
    Reminder(DueReminder),
    Info,
}

/// How long the calendar's answer to "busy now?" is kept.
const BUSY_KEPT: Duration = Duration::from_secs(5 * 60);

/// The notification center of a signed-in session. Cloning shares it.
#[derive(Clone)]
pub struct NotificationCenter(Arc<Inner>);

struct Inner {
    session: Arc<MailSession>,
    notifier: Arc<dyn Notifier>,
    demo: bool,
    shown: Mutex<HashMap<u32, Shown>>,
    tokens: Mutex<HashMap<u32, String>>,
    busy_now: Mutex<Option<(Time, bool)>>,
}

impl NotificationCenter {
    pub fn new(session: Arc<MailSession>, notifier: Arc<dyn Notifier>, demo: bool) -> NotificationCenter {
        NotificationCenter(Arc::new(Inner {
            session,
            notifier,
            demo,
            shown: Mutex::default(),
            tokens: Mutex::default(),
            busy_now: Mutex::default(),
        }))
    }

    fn now(&self) -> chrono::DateTime<crate::clock::Zone> {
        self.0.session.clock.now()
    }

    /// New mail arrived in the inbox: a notification, unless they are off or it is quiet.
    pub async fn new_mail(&self, items: &[MailSummary], mail: &MainViewModel) {
        let preferences = self.0.session.preferences.snapshot();
        if !preferences.show_notifications {
            diagnostics::log("New mail in the inbox", &format!("{}, notification off in Settings", items.len()));
            return;
        }
        let now = self.now();
        let busy = if quiet::needs_calendar(&preferences, now.naive_local()) { self.busy_now().await } else { None };
        let is_quiet = quiet::is_quiet(&preferences, now.naive_local(), busy);
        let shown = quiet::to_notify(items, is_quiet, preferences.notify_high_importance);
        diagnostics::log(
            "New mail in the inbox",
            &format!("{}, notification for {}{}", items.len(), shown.len(), if is_quiet { " (quiet hours)" } else { "" }),
        );
        if shown.is_empty() {
            return;
        }
        // A single invitation says when and where its meeting is, and can be answered from the notification.
        let invitation = match shown.as_slice() {
            [one] if is_invitation(&one.item_class) => mail.invitation_for_notification(one).await,
            _ => None,
        };
        let notice = content::new_mail(&shown, invitation.as_ref(), now.timezone(), self.0.demo);
        let single = match shown.as_slice() {
            [one] => Some(one.item_id.id.clone()),
            _ => None,
        };
        let unread = shown.iter().map(|m| m.item_id.id.clone()).collect();
        self.show(notice, Shown::Mail { single, unread }).await;
    }

    /// Whether the calendar shows the user busy now, asked at most every 5 minutes; none when it could not be asked.
    async fn busy_now(&self) -> Option<bool> {
        let now = self.now().fixed_offset();
        let known = *self.0.busy_now.lock().unwrap();
        if let Some((at, busy)) = known
            && (now - at).to_std().is_ok_and(|d| d < BUSY_KEPT)
        {
            return Some(busy);
        }
        match self.0.session.client.find_appointments(now, now + chrono::Duration::minutes(1)).await {
            Ok(events) => {
                let busy = quiet::is_busy(&events, now);
                *self.0.busy_now.lock().unwrap() = Some((now, busy));
                Some(busy)
            }
            Err(e) => {
                diagnostics::log("Quiet hours: calendar", &kind(&e));
                None
            }
        }
    }

    /// Shows the notice as the server can take it, and remembers what it is about.
    async fn show(&self, mut notice: Notice, about: Shown) {
        let caps = self.0.notifier.capabilities();
        if !caps.actions {
            notice.actions.clear();
        }
        if caps.body_markup {
            notice.body = notice.body.iter().map(|line| markup(line)).collect();
        }
        if let Some(id) = self.0.notifier.show(&notice).await {
            self.0.shown.lock().unwrap().insert(id, about);
        }
    }

    /// Takes a notice off the screen.
    async fn close(&self, id: u32) {
        self.0.shown.lock().unwrap().remove(&id);
        self.0.tokens.lock().unwrap().remove(&id);
        self.0.notifier.close(id).await;
    }

    /// Messages were read: a mail notice goes once all its messages are read.
    pub async fn messages_read(&self, ids: &[String]) {
        let done: Vec<u32> = {
            let mut shown = self.0.shown.lock().unwrap();
            shown
                .iter_mut()
                .filter_map(|(id, about)| match about {
                    Shown::Mail { unread, .. } => {
                        let before = unread.len();
                        unread.retain(|m| !ids.contains(m));
                        (unread.is_empty() && before > 0).then_some(*id)
                    }
                    _ => None,
                })
                .collect()
        };
        for id in done {
            self.close(id).await;
        }
    }

    /// A reminder is due: a notification, unless reminders are off.
    pub async fn reminder_due(&self, due: &DueReminder, attendance: Option<&str>) {
        if !self.0.session.preferences.read(|p| p.show_reminders) {
            return;
        }
        let now = self.now();
        let notice = content::reminder(due, attendance, now.fixed_offset(), now.timezone(), self.0.demo);
        self.show(notice, Shown::Reminder(due.clone())).await;
    }

    /// A reminder is no longer due (dismissed or snoozed elsewhere): its notice goes.
    pub async fn reminder_gone(&self, key: &str) {
        let gone: Vec<u32> = self
            .0
            .shown
            .lock()
            .unwrap()
            .iter()
            .filter_map(|(id, about)| matches!(about, Shown::Reminder(due) if due.key() == key).then_some(*id))
            .collect();
        for id in gone {
            self.close(id).await;
        }
    }

    /// A plain notice (the app still runs in the tray).
    pub async fn info(&self, title: &str, body: &str) {
        self.show(content::info(title, body, self.0.demo), Shown::Info).await;
    }

    /// Signing out: every notice of the session goes, and what comes back for them later is ignored.
    pub async fn close_all(&self) {
        let ids: Vec<u32> = self.0.shown.lock().unwrap().keys().copied().collect();
        for id in ids {
            self.close(id).await;
        }
    }

    /// What the server sent back; a click gives what to do. A button's notice goes.
    pub async fn event(&self, event: NotifierEvent) -> Option<Activation> {
        let (id, key) = match event {
            NotifierEvent::Closed { id } => {
                self.0.shown.lock().unwrap().remove(&id);
                self.0.tokens.lock().unwrap().remove(&id);
                return None;
            }
            NotifierEvent::Token { id, token } => {
                if self.0.shown.lock().unwrap().contains_key(&id) {
                    self.0.tokens.lock().unwrap().insert(id, token);
                }
                return None;
            }
            NotifierEvent::Action { id, key } => (id, ActionKey::from_name(&key)?),
        };
        let about = self.0.shown.lock().unwrap().get(&id).cloned()?;
        let command = match (about, key) {
            (Shown::Mail { single: Some(m), .. }, ActionKey::Default) => NoticeCommand::OpenMessage(m),
            (Shown::Mail { single: None, .. }, ActionKey::Default) => NoticeCommand::OpenInbox,
            (Shown::Mail { single: Some(m), .. }, ActionKey::MarkRead) => NoticeCommand::MarkRead(m),
            (Shown::Mail { single: Some(m), .. }, ActionKey::Delete) => NoticeCommand::Delete(m),
            (Shown::Mail { single: Some(m), .. }, ActionKey::Respond(answer)) => NoticeCommand::Respond(m, answer),
            (Shown::Reminder(_), ActionKey::Default) => NoticeCommand::OpenCalendar,
            (Shown::Reminder(due), ActionKey::Join) => NoticeCommand::Join(due.join_url?),
            (Shown::Reminder(due), ActionKey::Snooze) => {
                let r = &due.reminder;
                NoticeCommand::Snooze { id: r.item_id.clone(), delay: default_snooze(r.start, self.now().fixed_offset(), r.is_calendar) }
            }
            (Shown::Reminder(due), ActionKey::Dismiss) => NoticeCommand::Dismiss(due.reminder.item_id),
            (Shown::Reminder(due), ActionKey::Prepare) => NoticeCommand::Prepare { id: due.reminder.item_id.id, start: due.reminder.start },
            (Shown::Info, ActionKey::Default) => NoticeCommand::Show,
            _ => return None,
        };
        let token = self.0.tokens.lock().unwrap().remove(&id);
        if key != ActionKey::Default {
            self.close(id).await;
        }
        Some(Activation { command, token })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calendar::fixtures::{calendar_view, event};
    use crate::clock::Clock;
    use crate::preferences::UserPreferences;
    use crate::settings::AccountSettings;
    use crate::strings::{text, S};
    use chrono::{FixedOffset, TimeZone};
    use postaci_ews::fake::{FakeEwsServer, FakeReply};
    use postaci_ews::model::{EventReminder, FreeBusyStatus, Importance, MailboxAddress};

    #[derive(Default)]
    struct FakeNotifier {
        caps: Capabilities,
        shown: Mutex<Vec<(u32, Notice)>>,
        closed: Mutex<Vec<u32>>,
    }

    impl Notifier for FakeNotifier {
        fn capabilities(&self) -> Capabilities {
            self.caps
        }

        fn show(&self, notice: &Notice) -> NoticeFuture<'_, Option<u32>> {
            let mut shown = self.shown.lock().unwrap();
            let id = shown.len() as u32 + 1;
            shown.push((id, notice.clone()));
            Box::pin(async move { Some(id) })
        }

        fn close(&self, id: u32) -> NoticeFuture<'_, ()> {
            self.closed.lock().unwrap().push(id);
            Box::pin(async {})
        }
    }

    impl FakeNotifier {
        fn shown(&self) -> Vec<Notice> {
            self.shown.lock().unwrap().iter().map(|(_, n)| n.clone()).collect()
        }

        fn closed(&self) -> Vec<u32> {
            self.closed.lock().unwrap().clone()
        }
    }

    const FULL: Capabilities = Capabilities { actions: true, body_markup: false };

    /// Wednesday 21 October 2026, 14:00 at +03:00.
    fn now() -> Time {
        FixedOffset::east_opt(3 * 3600).unwrap().with_ymd_and_hms(2026, 10, 21, 14, 0, 0).unwrap()
    }

    struct Setup {
        server: FakeEwsServer,
        session: Arc<MailSession>,
        notifier: Arc<FakeNotifier>,
        center: NotificationCenter,
        mail: MainViewModel,
    }

    fn setup(caps: Capabilities, prefs: UserPreferences) -> Setup {
        let server = FakeEwsServer::new();
        let account = AccountSettings { email: "ben@sirket.com".into(), ..AccountSettings::default() };
        let session = Arc::new(MailSession::new(server.client(), account, prefs, Clock::fixed(now())));
        let notifier = Arc::new(FakeNotifier { caps, ..FakeNotifier::default() });
        let center = NotificationCenter::new(session.clone(), notifier.clone(), false);
        let mail = MainViewModel::new(session.clone());
        Setup { server, session, notifier, center, mail }
    }

    fn mail(id: &str, from: &str, importance: Importance) -> MailSummary {
        MailSummary {
            item_id: ItemId { id: id.into(), change_key: Some("ck".into()) },
            subject: format!("Konu {id}"),
            from: Some(MailboxAddress { name: Some(from.into()), address: format!("{id}@sirket.com") }),
            display_to: String::new(),
            received: now(),
            is_read: false,
            has_attachments: false,
            importance,
            preview: "<b>Önizleme</b> & devamı".into(),
            item_class: "IPM.Note".into(),
        }
    }

    fn normal(id: &str) -> MailSummary {
        mail(id, &format!("Kişi {id}"), Importance::Normal)
    }

    fn quiet_now() -> UserPreferences {
        // 13:00–15:00 covers 14:00.
        UserPreferences { quiet_hours_enabled: true, quiet_start: "13:00".into(), quiet_end: "15:00".into(), ..UserPreferences::default() }
    }

    fn action(id: u32, key: ActionKey) -> NotifierEvent {
        NotifierEvent::Action { id, key: key.name().into() }
    }

    fn due(join: Option<&str>) -> DueReminder {
        DueReminder {
            reminder: EventReminder {
                item_id: ItemId { id: "E1".into(), change_key: Some("c".into()) },
                subject: "Planlama".into(),
                location: String::new(),
                start: now() + chrono::Duration::minutes(12),
                end: now() + chrono::Duration::minutes(42),
                reminder_time: now() - chrono::Duration::minutes(3),
                is_calendar: true,
            },
            join_url: join.map(str::to_owned),
        }
    }

    #[tokio::test]
    async fn new_mail_is_shown_unless_notifications_are_off() {
        let s = setup(FULL, UserPreferences::default());
        s.center.new_mail(&[normal("1")], &s.mail).await;
        assert_eq!(s.notifier.shown().len(), 1);
        assert_eq!(s.notifier.shown()[0].title, "Kişi 1");
        s.session.preferences.update(|p| p.show_notifications = false);
        s.center.new_mail(&[normal("2")], &s.mail).await;
        assert_eq!(s.notifier.shown().len(), 1);
    }

    #[tokio::test]
    async fn quiet_hours_hold_back_all_but_high_importance() {
        let s = setup(FULL, quiet_now());
        let urgent = mail("U", "Müdür", Importance::High);
        s.center.new_mail(&[normal("1"), urgent.clone()], &s.mail).await;
        assert_eq!(s.notifier.shown().iter().map(|n| n.title.as_str()).collect::<Vec<_>>(), ["Müdür"], "high importance still shows");
        s.session.preferences.update(|p| p.notify_high_importance = false);
        s.center.new_mail(&[urgent], &s.mail).await;
        assert_eq!(s.notifier.shown().len(), 1, "nothing while quiet");
    }

    #[tokio::test]
    async fn the_calendar_is_asked_only_for_meetings_and_a_failure_is_not_quiet() {
        let s = setup(FULL, UserPreferences { quiet_in_meetings: true, ..UserPreferences::default() });
        // In a meeting now: quiet.
        let meeting = postaci_ews::model::CalendarEvent { free_busy: FreeBusyStatus::Busy, ..event("M", "Toplantı", now() - chrono::Duration::minutes(30), now() + chrono::Duration::minutes(30)) };
        s.server.on("FindItem", &calendar_view(&[meeting]));
        s.center.new_mail(&[normal("1")], &s.mail).await;
        assert!(s.notifier.shown().is_empty());
        // The answer is kept for five minutes.
        s.center.new_mail(&[normal("2")], &s.mail).await;
        assert_eq!(s.server.operations().iter().filter(|o| *o == "FindItem").count(), 1);
        assert!(s.notifier.shown().is_empty());
        // Later, the calendar cannot be read: not quiet.
        s.session.clock.set(now() + chrono::Duration::minutes(6));
        s.server.on_reply("FindItem", FakeReply::Status(500, "boom".into()));
        s.center.new_mail(&[normal("3")], &s.mail).await;
        assert_eq!(s.notifier.shown().len(), 1);
        // Meetings left out: the calendar is not asked.
        let s = setup(FULL, UserPreferences::default());
        s.center.new_mail(&[normal("1")], &s.mail).await;
        assert!(s.server.operations().is_empty());
    }

    #[tokio::test]
    async fn a_notice_goes_once_all_its_messages_are_read() {
        let s = setup(FULL, UserPreferences::default());
        s.center.new_mail(&[normal("1"), normal("2")], &s.mail).await;
        s.center.messages_read(&["1".into()]).await;
        assert!(s.notifier.closed().is_empty());
        s.center.messages_read(&["2".into(), "9".into()]).await;
        assert_eq!(s.notifier.closed(), [1]);
        // Gone already: not closed twice.
        s.center.messages_read(&["2".into()]).await;
        assert_eq!(s.notifier.closed(), [1]);
    }

    #[tokio::test]
    async fn buttons_become_commands_and_close_their_notice() {
        let s = setup(FULL, UserPreferences::default());
        s.center.new_mail(&[normal("1")], &s.mail).await;
        let got = s.center.event(action(1, ActionKey::MarkRead)).await.unwrap();
        assert_eq!(got.command, NoticeCommand::MarkRead("1".into()));
        assert_eq!(s.notifier.closed(), [1]);
        assert_eq!(s.center.event(action(1, ActionKey::Delete)).await, None, "its notice is gone");

        s.center.new_mail(&[normal("2")], &s.mail).await;
        assert_eq!(s.center.event(action(2, ActionKey::Delete)).await.unwrap().command, NoticeCommand::Delete("2".into()));

        s.center.reminder_due(&due(Some("https://meet.jit.si/x")), None).await;
        let snooze = s.center.event(action(3, ActionKey::Snooze)).await.unwrap().command;
        // 5 minutes before the start, worked out now: 7 minutes.
        assert_eq!(snooze, NoticeCommand::Snooze { id: due(None).reminder.item_id, delay: Duration::from_secs(7 * 60) });
        s.center.reminder_due(&due(Some("https://meet.jit.si/x")), None).await;
        assert_eq!(s.center.event(action(4, ActionKey::Join)).await.unwrap().command, NoticeCommand::Join("https://meet.jit.si/x".into()));
        s.center.reminder_due(&due(None), None).await;
        assert_eq!(s.center.event(action(5, ActionKey::Dismiss)).await.unwrap().command, NoticeCommand::Dismiss(due(None).reminder.item_id));
        s.center.reminder_due(&due(None), None).await;
        let prepare = s.center.event(action(6, ActionKey::Prepare)).await.unwrap().command;
        assert_eq!(prepare, NoticeCommand::Prepare { id: "E1".into(), start: due(None).reminder.start });
        assert!(prepare.shows_window());
        assert_eq!(s.notifier.closed(), [1, 2, 3, 4, 5, 6]);
    }

    #[tokio::test]
    async fn an_invitation_notice_answers_the_meeting() {
        let s = setup(FULL, UserPreferences::default());
        s.server.on(
            "GetItem",
            &postaci_ews::fake::ok_body("GetItem", r#"<m:Items><t:MeetingRequest><t:ItemId Id="M" ChangeKey="c" /><t:Start>2026-10-22T11:00:00Z</t:Start><t:End>2026-10-22T12:00:00Z</t:End><t:Location>Salon</t:Location></t:MeetingRequest></m:Items>"#),
        );
        let invitation = MailSummary { item_class: "IPM.Schedule.Meeting.Request".into(), ..normal("M") };
        s.center.new_mail(&[invitation], &s.mail).await;
        assert!(s.notifier.shown()[0].title.ends_with(text(S::Mail_MeetingInvitation)));
        let got = s.center.event(action(1, ActionKey::Respond(MeetingResponse::Tentative))).await.unwrap();
        assert_eq!(got.command, NoticeCommand::Respond("M".into(), MeetingResponse::Tentative));
    }

    #[tokio::test]
    async fn a_click_opens_the_message_or_the_inbox() {
        let s = setup(FULL, UserPreferences::default());
        s.center.new_mail(&[normal("1")], &s.mail).await;
        s.center.event(NotifierEvent::Token { id: 1, token: "tok".into() }).await;
        let got = s.center.event(action(1, ActionKey::Default)).await.unwrap();
        assert_eq!(got, Activation { command: NoticeCommand::OpenMessage("1".into()), token: Some("tok".into()) });
        assert!(s.notifier.closed().is_empty(), "the server closes a clicked notice itself");
        s.center.new_mail(&[normal("2"), normal("3")], &s.mail).await;
        assert_eq!(s.center.event(action(2, ActionKey::Default)).await.unwrap().command, NoticeCommand::OpenInbox);
        s.center.reminder_due(&due(None), None).await;
        assert_eq!(s.center.event(action(3, ActionKey::Default)).await.unwrap().command, NoticeCommand::OpenCalendar);
        s.center.info("Postacı çalışıyor", "Tepside.").await;
        assert_eq!(s.center.event(action(4, ActionKey::Default)).await.unwrap(), Activation { command: NoticeCommand::Show, token: None });
        // A button that is not on the notice: nothing.
        s.center.info("x", "y").await;
        assert_eq!(s.center.event(action(5, ActionKey::Delete)).await, None);
    }

    #[tokio::test]
    async fn a_server_without_actions_gets_no_buttons() {
        let s = setup(Capabilities::default(), UserPreferences::default());
        s.center.new_mail(&[normal("1")], &s.mail).await;
        s.center.reminder_due(&due(Some("https://meet.jit.si/x")), None).await;
        assert!(s.notifier.shown().iter().all(|n| n.actions.is_empty()));
    }

    #[tokio::test]
    async fn markup_is_escaped_only_for_servers_that_read_it() {
        let s = setup(FULL, UserPreferences::default());
        s.center.new_mail(&[normal("1")], &s.mail).await;
        assert_eq!(s.notifier.shown()[0].body[1], "<b>Önizleme</b> & devamı");
        let s = setup(Capabilities { actions: true, body_markup: true }, UserPreferences::default());
        s.center.new_mail(&[normal("1")], &s.mail).await;
        assert_eq!(s.notifier.shown()[0].body[1], "&lt;b&gt;Önizleme&lt;/b&gt; &amp; devamı");
        assert_eq!(s.notifier.shown()[0].title, "Kişi 1", "the title is never markup");
    }

    #[tokio::test]
    async fn a_reminder_gone_elsewhere_closes_its_notice() {
        let s = setup(FULL, UserPreferences::default());
        s.center.reminder_due(&due(None), Some("2 kabul")).await;
        assert_eq!(s.notifier.shown()[0].body.last().map(String::as_str), Some("2 kabul"));
        s.center.reminder_gone("başka").await;
        assert!(s.notifier.closed().is_empty());
        s.center.reminder_gone(&due(None).key()).await;
        assert_eq!(s.notifier.closed(), [1]);
    }

    #[tokio::test]
    async fn reminders_follow_their_own_switch() {
        let s = setup(FULL, UserPreferences { show_notifications: false, ..quiet_now() });
        s.center.reminder_due(&due(None), None).await;
        assert_eq!(s.notifier.shown().len(), 1, "neither mail notifications nor quiet hours stop a reminder");
        s.session.preferences.update(|p| p.show_reminders = false);
        s.center.reminder_due(&due(None), None).await;
        assert_eq!(s.notifier.shown().len(), 1);
    }

    #[tokio::test]
    async fn an_event_for_an_unknown_notice_is_ignored() {
        let s = setup(FULL, UserPreferences::default());
        assert_eq!(s.center.event(action(42, ActionKey::Default)).await, None);
        assert_eq!(s.center.event(NotifierEvent::Action { id: 42, key: "başka".into() }).await, None);
        s.center.new_mail(&[normal("1")], &s.mail).await;
        s.center.event(NotifierEvent::Closed { id: 1 }).await;
        assert_eq!(s.center.event(action(1, ActionKey::MarkRead)).await, None, "closed: forgotten");
        s.center.messages_read(&["1".into()]).await;
        assert!(s.notifier.closed().is_empty());
    }

    #[tokio::test]
    async fn signing_out_closes_every_notice() {
        let s = setup(FULL, UserPreferences::default());
        s.center.new_mail(&[normal("1")], &s.mail).await;
        s.center.reminder_due(&due(None), None).await;
        s.center.close_all().await;
        let mut closed = s.notifier.closed();
        closed.sort();
        assert_eq!(closed, [1, 2]);
        assert_eq!(s.center.event(action(1, ActionKey::MarkRead)).await, None);
    }

    #[tokio::test]
    async fn the_demo_says_so() {
        let server = FakeEwsServer::new();
        let account = AccountSettings { email: "ben@sirket.com".into(), ..AccountSettings::default() };
        let session = Arc::new(MailSession::new(server.client(), account, UserPreferences::default(), Clock::fixed(now())));
        let notifier = Arc::new(FakeNotifier { caps: FULL, ..FakeNotifier::default() });
        let center = NotificationCenter::new(session.clone(), notifier.clone(), true);
        center.info("Postacı", "x").await;
        assert_eq!(notifier.shown()[0].title, format!("Postacı {}", text(S::Notification_LinuxDemo)));
    }
}
