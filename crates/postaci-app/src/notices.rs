//! The session's notifications (C# `ShellPage`'s setup of `NotificationService` and `ReminderWatcher`): new mail and
//! read mail go to the notification center, reminders are watched and shown, and what comes back from the desktop's
//! notification server is done here (the buttons that need no window) or handed to the shell (what shows a page).

use postaci_core::mail::main::{MailEvent, MainViewModel};
use postaci_core::notifications::center::{Activation, NoticeCommand, NotificationCenter, Notifier, NotifierEvent};
use postaci_core::reminders::watcher::{ReminderEvent, ReminderWatcher};
use postaci_core::session::MailSession;
use std::sync::Arc;
use tokio::sync::{broadcast, mpsc};
use tokio::task::JoinHandle;

/// The desktop's notification server, connected once for the app; each session listens to its events.
pub struct DesktopNotices {
    pub notifier: Arc<dyn Notifier>,
    events: broadcast::Sender<NotifierEvent>,
}

static DESKTOP: tokio::sync::OnceCell<Option<DesktopNotices>> = tokio::sync::OnceCell::const_new();

impl DesktopNotices {
    pub fn events(&self) -> broadcast::Receiver<NotifierEvent> {
        self.events.subscribe()
    }
}

/// The desktop's notification server; none without one (the app then shows no notifications).
pub async fn desktop() -> Option<&'static DesktopNotices> {
    DESKTOP
        .get_or_init(|| async {
            #[cfg(target_os = "linux")]
            {
                let (notifier, mut received) = crate::desktop::notify_dbus::DbusNotifier::connect().await?;
                let (events, _) = broadcast::channel(64);
                let forward = events.clone();
                tokio::spawn(async move {
                    while let Some(event) = received.recv().await {
                        let _ = forward.send(event);
                    }
                });
                Some(DesktopNotices { notifier: Arc::new(notifier), events })
            }
            #[cfg(not(target_os = "linux"))]
            None
        })
        .await
        .as_ref()
}

/// A plain notice outside any session (the app still runs in the tray), signed in or not, as C# `ShowInfo`: whatever
/// the notification preferences. Returns when it was clicked, with the click's activation token (`Some(None)`
/// without one); None when it closed unclicked or could not be shown.
pub async fn tell(title: &str, body: &str, demo: bool) -> Option<Option<String>> {
    let desktop = desktop().await?;
    let mut notice = postaci_core::notifications::content::info(title, body, demo);
    if desktop.notifier.capabilities().body_markup {
        notice.body = notice.body.iter().map(|line| postaci_core::notifications::text::markup(line)).collect();
    }
    let mut events = desktop.events();
    let shown = desktop.notifier.show(&notice).await?;
    clicked(shown, &mut events).await
}

/// Waits for the notice's click (or its closing); its token comes before the click.
async fn clicked(shown: u32, events: &mut broadcast::Receiver<NotifierEvent>) -> Option<Option<String>> {
    let mut token = None;
    loop {
        match events.recv().await {
            Ok(NotifierEvent::Token { id, token: t }) if id == shown => token = Some(t),
            Ok(NotifierEvent::Action { id, .. }) if id == shown => return Some(token),
            Ok(NotifierEvent::Closed { id }) if id == shown => return None,
            Ok(_) | Err(broadcast::error::RecvError::Lagged(_)) => {}
            Err(broadcast::error::RecvError::Closed) => return None,
        }
    }
}

/// The notifications of one signed-in session; dropping it (signing out, a refused password) stops the reminders and
/// takes the session's notices off the screen.
pub struct NoticeSession {
    center: NotificationCenter,
    reminders: ReminderWatcher,
    tasks: Vec<JoinHandle<()>>,
    /// Its place in [`OPEN`].
    number: u64,
}

/// The centers of the sessions running now, so quitting and restarting (which end the process without dropping
/// them) can take their notices off the screen.
static OPEN: std::sync::Mutex<Vec<(u64, NotificationCenter)>> = std::sync::Mutex::new(Vec::new());

/// How many sessions' notifications run now: one while signed in.
pub fn open_sessions() -> usize {
    OPEN.lock().unwrap_or_else(|e| e.into_inner()).len()
}

/// Takes every session's notices off the screen (before the process ends: a reminder left there would come back
/// from the next start a second time).
pub async fn close_open_notices() {
    let centers: Vec<NotificationCenter> = OPEN.lock().unwrap_or_else(|e| e.into_inner()).iter().map(|(_, c)| c.clone()).collect();
    for center in centers {
        center.close_all().await;
    }
}

impl NoticeSession {
    /// Starts the session's notifications. What has to show a page comes out of the receiver.
    pub fn start(
        session: Arc<MailSession>,
        mail: MainViewModel,
        mail_events: broadcast::Receiver<MailEvent>,
        notifier: Arc<dyn Notifier>,
        notifier_events: broadcast::Receiver<NotifierEvent>,
        demo: bool,
    ) -> (NoticeSession, mpsc::UnboundedReceiver<Activation>) {
        let center = NotificationCenter::new(session.clone(), notifier, demo);
        let reminders = ReminderWatcher::new(session);
        let (commands, received) = mpsc::unbounded_channel();
        let mut tasks = Vec::new();

        let (shown, read) = (center.clone(), mail.clone());
        let mut mail_events = mail_events;
        tasks.push(tokio::spawn(async move {
            while let Some(event) = crate::bind::next_event(&mut mail_events).await {
                match event {
                    MailEvent::NewMailArrived(items) => shown.new_mail(&items, &read).await,
                    MailEvent::MessagesRead(ids) => shown.messages_read(&ids).await,
                    _ => {}
                }
            }
        }));

        let mut reminder_events = reminders.events();
        let (reminded, watched) = (center.clone(), reminders.clone());
        tasks.push(tokio::spawn(async move {
            while let Some(event) = crate::bind::next_event(&mut reminder_events).await {
                match event {
                    ReminderEvent::Due(due) => {
                        let attendance = watched.attendance(&due).await;
                        reminded.reminder_due(&due, attendance.as_deref()).await;
                    }
                    ReminderEvent::Gone(key) => reminded.reminder_gone(&key).await,
                }
            }
        }));
        let watcher = reminders.clone();
        tasks.push(tokio::spawn(async move { watcher.run().await }));

        let (answered, acting, mut notifier_events) = (center.clone(), reminders.clone(), notifier_events);
        tasks.push(tokio::spawn(async move {
            while let Some(event) = crate::bind::next_event(&mut notifier_events).await {
                let Some(activation) = answered.event(event).await else { continue };
                match activation.command {
                    NoticeCommand::MarkRead(id) => mail.mark_read_from_notification(&id).await,
                    NoticeCommand::Delete(id) => mail.delete_from_notification(&id).await,
                    NoticeCommand::Respond(id, response) => mail.respond_from_notification(&id, response).await,
                    NoticeCommand::Snooze { id, delay } => acting.snooze(&id, delay).await,
                    NoticeCommand::Dismiss(id) => acting.dismiss(&id).await,
                    _ => {
                        let _ = commands.send(activation);
                    }
                }
            }
        }));
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let number = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let open = {
            let mut open = OPEN.lock().unwrap_or_else(|e| e.into_inner());
            open.push((number, center.clone()));
            open.len()
        };
        // How many run now: one while signed in (each would ask Exchange the same and tell the same new mail).
        postaci_core::diagnostics::log("Notice session started", &format!("{open} open"));
        (NoticeSession { center, reminders, tasks, number }, received)
    }

    /// Takes the session's notices off the screen.
    pub async fn close_notices(&self) {
        self.center.close_all().await;
    }

    pub fn reminders(&self) -> &ReminderWatcher {
        &self.reminders
    }
}

impl Drop for NoticeSession {
    fn drop(&mut self) {
        let open = {
            let mut open = OPEN.lock().unwrap_or_else(|e| e.into_inner());
            open.retain(|(n, _)| *n != self.number);
            open.len()
        };
        postaci_core::diagnostics::log("Notice session stopped", &format!("{open} open"));
        for task in &self.tasks {
            task.abort();
        }
        if let Ok(runtime) = tokio::runtime::Handle::try_current() {
            let center = self.center.clone();
            runtime.spawn(async move { center.close_all().await });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use postaci_core::clock::Clock;
    use postaci_core::notifications::center::{Capabilities, NoticeFuture};
    use postaci_core::notifications::content::{ActionKey, Notice};
    use postaci_core::preferences::UserPreferences;
    use postaci_core::settings::AccountSettings;
    use postaci_ews::fake::{ok_body, FakeEwsServer};
    use postaci_ews::model::{Importance, ItemId, MailSummary, MailboxAddress};
    use chrono::{FixedOffset, TimeZone};
    use std::sync::Mutex;
    use std::time::Duration;

    #[tokio::test]
    async fn a_plain_notice_reports_its_own_click_with_its_token() {
        let (events, mut received) = broadcast::channel(8);
        for e in [
            NotifierEvent::Action { id: 3, key: "default".into() },
            NotifierEvent::Token { id: 7, token: "t7".into() },
            NotifierEvent::Action { id: 7, key: "default".into() },
        ] {
            events.send(e).unwrap();
        }
        assert_eq!(clicked(7, &mut received).await, Some(Some("t7".into())), "another notice's click is not its own");
        events.send(NotifierEvent::Closed { id: 8 }).unwrap();
        assert_eq!(clicked(8, &mut received).await, None, "closed unclicked");
    }

    #[derive(Default)]
    struct FakeNotifier {
        shown: Mutex<Vec<Notice>>,
        closed: Mutex<Vec<u32>>,
    }

    impl Notifier for FakeNotifier {
        fn capabilities(&self) -> Capabilities {
            Capabilities { actions: true, body_markup: false }
        }

        fn show(&self, notice: &Notice) -> NoticeFuture<'_, Option<u32>> {
            let mut shown = self.shown.lock().unwrap();
            shown.push(notice.clone());
            let id = shown.len() as u32;
            Box::pin(async move { Some(id) })
        }

        fn close(&self, id: u32) -> NoticeFuture<'_, ()> {
            self.closed.lock().unwrap().push(id);
            Box::pin(async {})
        }
    }

    struct Setup {
        server: FakeEwsServer,
        notifier: Arc<FakeNotifier>,
        mail_tx: broadcast::Sender<MailEvent>,
        notifier_tx: broadcast::Sender<NotifierEvent>,
        notices: Option<NoticeSession>,
        commands: mpsc::UnboundedReceiver<Activation>,
    }

    fn setup() -> Setup {
        let server = FakeEwsServer::new();
        let now = FixedOffset::east_opt(3 * 3600).unwrap().with_ymd_and_hms(2026, 10, 21, 10, 0, 0).unwrap();
        let account = AccountSettings { email: "ben@sirket.com".into(), ..AccountSettings::default() };
        let session = Arc::new(MailSession::new(server.client(), account, UserPreferences::default(), Clock::fixed(now)));
        let mail = MainViewModel::new(session.clone());
        let notifier = Arc::new(FakeNotifier::default());
        let (mail_tx, _) = broadcast::channel(16);
        let (notifier_tx, _) = broadcast::channel(16);
        let (notices, commands) = NoticeSession::start(session, mail, mail_tx.subscribe(), notifier.clone(), notifier_tx.subscribe(), false);
        Setup { server, notifier, mail_tx, notifier_tx, notices: Some(notices), commands }
    }

    fn arrived(id: &str) -> MailSummary {
        MailSummary {
            item_id: ItemId { id: id.into(), change_key: Some("ck".into()) },
            subject: "Gündem".into(),
            from: Some(MailboxAddress { name: Some("Elif".into()), address: "elif@sirket.com".into() }),
            display_to: String::new(),
            received: FixedOffset::east_opt(3 * 3600).unwrap().with_ymd_and_hms(2026, 10, 21, 9, 59, 0).unwrap(),
            is_read: false,
            has_attachments: false,
            importance: Importance::Normal,
            preview: String::new(),
            item_class: "IPM.Note".into(),
        }
    }

    /// Lets the session's tasks run until `done`; fails after five seconds.
    async fn until(done: impl Fn() -> bool) {
        let wait = async {
            while !done() {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        };
        tokio::time::timeout(Duration::from_secs(5), wait).await.expect("never got there");
    }

    fn action(id: u32, key: ActionKey) -> NotifierEvent {
        NotifierEvent::Action { id, key: key.name().into() }
    }

    #[tokio::test]
    async fn new_mail_reaches_the_desktop_and_reading_it_takes_the_notice_away() {
        let s = setup();
        s.mail_tx.send(MailEvent::NewMailArrived(vec![arrived("N1")])).unwrap();
        until(|| s.notifier.shown.lock().unwrap().len() == 1).await;
        assert_eq!(s.notifier.shown.lock().unwrap()[0].title, "Elif");
        s.mail_tx.send(MailEvent::MessagesRead(vec!["N1".into()])).unwrap();
        until(|| *s.notifier.closed.lock().unwrap() == [1]).await;
    }

    #[tokio::test]
    async fn buttons_act_without_the_window() {
        let mut s = setup();
        s.server.on("UpdateItem", &ok_body("UpdateItem", r#"<m:Items><t:Message><t:ItemId Id="N1" ChangeKey="c2" /></t:Message></m:Items>"#));
        s.mail_tx.send(MailEvent::NewMailArrived(vec![arrived("N1")])).unwrap();
        until(|| s.notifier.shown.lock().unwrap().len() == 1).await;
        s.notifier_tx.send(action(1, ActionKey::MarkRead)).unwrap();
        until(|| s.server.operations().iter().any(|o| o == "UpdateItem")).await;
        assert!(s.commands.try_recv().is_err(), "nothing for the window");
    }

    #[tokio::test]
    async fn a_click_asks_the_window_to_open_the_message() {
        let mut s = setup();
        s.mail_tx.send(MailEvent::NewMailArrived(vec![arrived("N1")])).unwrap();
        until(|| s.notifier.shown.lock().unwrap().len() == 1).await;
        s.notifier_tx.send(NotifierEvent::Token { id: 1, token: "tok".into() }).unwrap();
        s.notifier_tx.send(action(1, ActionKey::Default)).unwrap();
        let got = tokio::time::timeout(Duration::from_secs(5), s.commands.recv()).await.unwrap().unwrap();
        assert_eq!(got, Activation { command: NoticeCommand::OpenMessage("N1".into()), token: Some("tok".into()) });
    }

    #[tokio::test]
    async fn quitting_takes_the_notices_off_the_screen() {
        // The process ends without dropping the session: a reminder left on screen would come back twice.
        let s = setup();
        s.mail_tx.send(MailEvent::NewMailArrived(vec![arrived("N1")])).unwrap();
        until(|| s.notifier.shown.lock().unwrap().len() == 1).await;
        s.notices.as_ref().unwrap().close_notices().await;
        assert_eq!(*s.notifier.closed.lock().unwrap(), [1]);
    }

    #[tokio::test(start_paused = true)]
    async fn signing_out_stops_the_reminders_and_closes_the_notices() {
        let mut s = setup();
        s.mail_tx.send(MailEvent::NewMailArrived(vec![arrived("N1")])).unwrap();
        until(|| s.notifier.shown.lock().unwrap().len() == 1).await;
        let checks = || s.server.operations().iter().filter(|o| *o == "GetReminders").count();
        assert_eq!(checks(), 1, "the reminders are checked from the start");
        drop(s.notices.take());
        until(|| *s.notifier.closed.lock().unwrap() == [1]).await;
        tokio::time::sleep(Duration::from_secs(5 * 60)).await;
        assert_eq!(checks(), 1, "no more checks");
        // What comes back later is ignored.
        let _ = s.notifier_tx.send(action(1, ActionKey::Default));
        tokio::task::yield_now().await;
        assert!(s.commands.try_recv().is_err());
    }
}
