//! The open mailbox's calendar on the session bus, read only (stage 9): `postaci mcp`, the panel widget and other
//! programs of this user read it there, and the panel opens an event or a day in the app. What is given is decided in `postaci_core::calendar_share`; here it only crosses the bus.
//!
//! The object is there for as long as the app runs. The bus is served on a thread of its own, the mailbox belongs to
//! the window's runtime: a question goes over a channel to the open session, and without one it is `SignedOut`.

use postaci_core::calendar_share::{CalendarShare, ShareError, Shown};
use postaci_core::model::Model;
use postaci_core::preferences::UserPreferences;
use std::sync::{Arc, Mutex, MutexGuard};
use tokio::sync::{mpsc, oneshot, watch};
use zbus::object_server::SignalEmitter;

pub const PATH: &str = "/io/github/ordaolmayanadam/Postaci/Calendar";
/// The demo's calendar has a name of its own, so it never answers for the real one (nor takes the real app's name).
pub const DEMO_NAME: &str = "io.github.ordaolmayanadam.Postaci.Demo";

/// The bus name the calendar is found under.
pub fn name(demo: bool) -> &'static str {
    if demo { DEMO_NAME } else { super::instance::NAME }
}

type Answer<T = String> = oneshot::Sender<Result<T, ShareError>>;

/// What the window is to show, with the token that lets the desktop raise it (when the panel has one).
#[derive(Debug, PartialEq)]
pub struct Show {
    pub what: Shown,
    pub token: Option<String>,
}

enum Question {
    List { start: String, end: String, answer: Answer },
    Detail { id: String, answer: Answer },
    ShowEvent { id: String, token: String, answer: Answer<()> },
    ShowDay { day: String, token: String, answer: Answer<()> },
}

/// Where the bus finds the open session. Cloning shares it.
#[derive(Clone)]
pub struct Hub(Arc<Inner>);

struct Inner {
    open: Mutex<Open>,
    changes: watch::Sender<u64>,
    preferences: Mutex<Option<Model<UserPreferences>>>,
}

#[derive(Default)]
struct Open {
    /// The open session's number and where its questions go.
    session: Option<(u64, mpsc::UnboundedSender<Question>)>,
    opened: u64,
}

impl Default for Hub {
    fn default() -> Hub {
        Hub(Arc::new(Inner { open: Mutex::default(), changes: watch::Sender::new(0), preferences: Mutex::default() }))
    }
}

/// The app's hub.
pub fn hub() -> &'static Hub {
    static HUB: std::sync::LazyLock<Hub> = std::sync::LazyLock::new(Hub::default);
    &HUB
}

impl Hub {
    fn open(&self) -> MutexGuard<'_, Open> {
        self.0.open.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Answers with `share` from now on, on this runtime, until what is returned is dropped (signing out). What the panel
    /// asks to be shown goes to `shows`.
    pub fn attach(&self, share: CalendarShare, shows: mpsc::UnboundedSender<Show>) -> Attached {
        let (questions, mut asked) = mpsc::unbounded_channel();
        let number = {
            let mut open = self.open();
            open.opened += 1;
            open.session = Some((open.opened, questions));
            open.opened
        };
        let task = tokio::spawn(async move {
            // Each question on its own: one that waits for the server does not hold up the next. They end with this task.
            let mut running = tokio::task::JoinSet::new();
            loop {
                tokio::select! {
                    question = asked.recv() => match question {
                        Some(question) => { running.spawn(answer(share.clone(), shows.clone(), question)); }
                        None => break,
                    },
                    Some(_) = running.join_next() => {}
                }
            }
        });
        self.changed();
        Attached { hub: self.clone(), number, task }
    }

    /// Reads from the app's live preferences who may read, signed in or not, and tells when that changes.
    pub fn follow(&self, preferences: Model<UserPreferences>) {
        let mut updates = preferences.subscribe();
        let read = |p: &UserPreferences| (p.share_calendar_agents, p.share_calendar_panel);
        let mut allowed = preferences.read(read);
        *self.0.preferences.lock().unwrap_or_else(|e| e.into_inner()) = Some(preferences.clone());
        let hub = self.clone();
        tokio::spawn(async move {
            while updates.changed().await.is_ok() {
                let now = preferences.read(read);
                if now != allowed {
                    allowed = now;
                    hub.changed();
                }
            }
        });
    }

    fn allowed(&self, whom: fn(&UserPreferences) -> bool) -> bool {
        let preferences = self.0.preferences.lock().unwrap_or_else(|e| e.into_inner());
        preferences.as_ref().is_some_and(|p| p.read(whom))
    }

    /// Tells the bus that what is shared changed.
    pub fn changed(&self) {
        self.0.changes.send_modify(|n| *n += 1);
    }

    /// Hands the question to the open session. Without one it is dropped here, and its answer's channel with it: the
    /// one who asks must not wait for an answer that cannot come.
    fn send(&self, question: Question) {
        if let Some((_, questions)) = &self.open().session {
            let _ = questions.send(question);
        }
    }

    async fn ask<T>(&self, question: impl FnOnce(Answer<T>) -> Question) -> Result<T, ShareError> {
        let (answer, answered) = oneshot::channel();
        self.send(question(answer));
        // Dropped unanswered: no session is open, or it closed meanwhile.
        answered.await.unwrap_or(Err(ShareError::SignedOut))
    }
}

async fn answer(share: CalendarShare, shows: mpsc::UnboundedSender<Show>, question: Question) {
    let show = |what: Result<Shown, ShareError>, token: String| {
        what.and_then(|what| shows.send(Show { what, token: Some(token).filter(|t| !t.is_empty()) }).map_err(|_| ShareError::SignedOut))
    };
    match question {
        Question::List { start, end, answer } => {
            let _ = answer.send(share.list(&start, &end).await);
        }
        Question::Detail { id, answer } => {
            let _ = answer.send(share.detail(&id).await);
        }
        Question::ShowEvent { id, token, answer } => {
            let _ = answer.send(show(share.shown_event(&id), token));
        }
        Question::ShowDay { day, token, answer } => {
            let _ = answer.send(show(share.shown_day(&day), token));
        }
    }
}

/// An open session's calendar on the bus; dropping it takes the calendar off.
pub struct Attached {
    hub: Hub,
    number: u64,
    task: tokio::task::JoinHandle<()>,
}

impl Drop for Attached {
    fn drop(&mut self) {
        self.task.abort();
        {
            let mut open = self.hub.open();
            // Not when another session opened meanwhile.
            if open.session.as_ref().is_some_and(|(number, _)| *number == self.number) {
                open.session = None;
            }
        }
        self.hub.changed();
    }
}

#[derive(Debug, zbus::DBusError)]
#[zbus(prefix = "io.github.ordaolmayanadam.Postaci.Error")]
pub enum BusError {
    #[zbus(error)]
    ZBus(zbus::Error),
    Disabled(String),
    SignedOut(String),
    Offline(String),
    InvalidRange(String),
    NotFound(String),
}

impl From<ShareError> for BusError {
    fn from(e: ShareError) -> BusError {
        let message = e.message().to_owned();
        match e {
            ShareError::Disabled => BusError::Disabled(message),
            ShareError::SignedOut => BusError::SignedOut(message),
            ShareError::Offline => BusError::Offline(message),
            ShareError::InvalidRange => BusError::InvalidRange(message),
            ShareError::NotFound => BusError::NotFound(message),
        }
    }
}

/// The object at [`PATH`].
pub struct Calendar(pub Hub);

#[zbus::interface(name = "io.github.ordaolmayanadam.Postaci.Calendar1")]
impl Calendar {
    async fn list_events(&self, start: String, end: String) -> Result<String, BusError> {
        Ok(self.0.ask(|answer| Question::List { start, end, answer }).await?)
    }

    async fn get_event(&self, id: String) -> Result<String, BusError> {
        Ok(self.0.ask(|answer| Question::Detail { id, answer }).await?)
    }

    /// Shows a listed event in the app's window, raised with `token` (may be empty).
    async fn show_event(&self, id: String, token: String) -> Result<(), BusError> {
        Ok(self.0.ask(|answer| Question::ShowEvent { id, token, answer }).await?)
    }

    /// Shows a day ("2026-12-22") in the app's window, raised with `token` (may be empty).
    async fn show_day(&self, day: String, token: String) -> Result<(), BusError> {
        Ok(self.0.ask(|answer| Question::ShowDay { day, token, answer }).await?)
    }

    /// Whether the user lets local agents read the calendar; `postaci mcp` asks before every call.
    #[zbus(property(emits_changed_signal = "false"))]
    fn agents_allowed(&self) -> bool {
        self.0.allowed(|p| p.share_calendar_agents)
    }

    /// Whether the panel may show the calendar; the widget asks before every list, which is given to agents alone too.
    #[zbus(property(emits_changed_signal = "false"))]
    fn panel_allowed(&self) -> bool {
        self.0.allowed(|p| p.share_calendar_panel)
    }

    #[zbus(signal)]
    async fn changed(emitter: &SignalEmitter<'_>) -> zbus::Result<()>;
}

#[zbus::proxy(
    interface = "io.github.ordaolmayanadam.Postaci.Calendar1",
    default_path = "/io/github/ordaolmayanadam/Postaci/Calendar",
    gen_blocking = false
)]
pub trait CalendarBus {
    fn list_events(&self, start: &str, end: &str) -> zbus::Result<String>;
    fn get_event(&self, id: &str) -> zbus::Result<String>;
    /// Never cached: it is asked again before every call.
    #[zbus(property(emits_changed_signal = "false"))]
    fn agents_allowed(&self) -> zbus::Result<bool>;
    #[zbus(property(emits_changed_signal = "false"))]
    fn panel_allowed(&self) -> zbus::Result<bool>;
    fn show_event(&self, id: &str, token: &str) -> zbus::Result<()>;
    fn show_day(&self, day: &str, token: &str) -> zbus::Result<()>;
    #[zbus(signal)]
    fn changed(&self) -> zbus::Result<()>;
}

/// Sends `Changed` on `connection` whenever the hub tells of a change, for as long as it runs.
pub fn tell_changes(connection: zbus::Connection, hub: Hub) -> impl Future<Output = ()> {
    let mut changes = hub.0.changes.subscribe();
    async move {
        let Ok(emitter) = SignalEmitter::new(&connection, PATH) else { return };
        while changes.changed().await.is_ok() {
            let _ = Calendar::changed(&emitter).await;
        }
    }
}

/// Serves the demo's calendar under its own name until the app ends; without a bus, or with another demo there, not.
pub async fn serve_demo() {
    let served = async {
        let connection = zbus::connection::Builder::session()?.serve_at(PATH, Calendar(hub().clone()))?.build().await?;
        connection.request_name_with_flags(DEMO_NAME, zbus::fdo::RequestNameFlags::DoNotQueue.into()).await?;
        zbus::Result::Ok(connection)
    };
    match served.await {
        Ok(connection) => tell_changes(connection, hub().clone()).await,
        Err(_) => postaci_core::diagnostics::log("Calendar on the bus", "the demo's name could not be taken"),
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use chrono::TimeZone;
    use futures_util::StreamExt;
    use postaci_core::clock::Clock;
    use postaci_core::session::MailSession;
    use postaci_core::settings::AccountSettings;
    use postaci_ews::fake::{ok_body, FakeEwsServer, FakeReply};
    use std::time::Duration;

    pub(crate) const DAY: (&str, &str) = ("2026-12-22", "2026-12-23");

    pub(crate) fn one_event() -> String {
        ok_body(
            "FindItem",
            r#"<m:RootFolder TotalItemsInView="1" IncludesLastItemInRange="true"><t:Items><t:CalendarItem><t:ItemId Id="E1" ChangeKey="c" />
              <t:Subject>Planlama</t:Subject><t:Sensitivity>Normal</t:Sensitivity>
              <t:Start>2026-12-22T11:00:00Z</t:Start><t:End>2026-12-22T12:00:00Z</t:End></t:CalendarItem></t:Items></m:RootFolder>"#,
        )
    }

    pub(crate) fn share(server: &FakeEwsServer, on: bool) -> CalendarShare {
        share_with(server, on).0
    }

    /// The calendar for agents (`on`), and the preferences it goes by.
    fn share_with(server: &FakeEwsServer, on: bool) -> (CalendarShare, Model<UserPreferences>) {
        let now = chrono::FixedOffset::east_opt(3 * 3600).unwrap().with_ymd_and_hms(2026, 12, 22, 9, 0, 0).unwrap();
        let preferences = UserPreferences { share_calendar_agents: on, ..UserPreferences::default() };
        let session = MailSession::new(server.client(), AccountSettings::default(), preferences, Clock::fixed(now));
        let preferences = session.preferences.clone();
        (CalendarShare::new(Arc::new(session)), preferences)
    }

    /// The object on one end of a socket and a program on the other.
    pub(crate) async fn bus(hub: &Hub) -> (zbus::Connection, CalendarBusProxy<'static>) {
        let (a, b) = tokio::net::UnixStream::pair().unwrap();
        let guid = zbus::Guid::generate();
        let (app, program) = tokio::join!(
            async {
                let builder = zbus::connection::Builder::unix_stream(a).server(guid).unwrap().p2p();
                builder.serve_at(PATH, Calendar(hub.clone())).unwrap().build().await.unwrap()
            },
            async { zbus::connection::Builder::unix_stream(b).p2p().build().await.unwrap() },
        );
        let proxy = CalendarBusProxy::new(&program, name(false)).await.unwrap();
        (app, proxy)
    }

    /// The error's name on the bus.
    fn error_name<T: std::fmt::Debug>(answer: zbus::Result<T>) -> String {
        match answer {
            Err(zbus::Error::MethodError(name, _, _)) => name.as_str().rsplit('.').next().unwrap().to_owned(),
            other => panic!("not an error of the calendar: {other:?}"),
        }
    }

    #[test]
    fn the_demo_has_a_name_of_its_own() {
        assert_eq!(name(false), "io.github.ordaolmayanadam.Postaci");
        assert_eq!(name(true), "io.github.ordaolmayanadam.Postaci.Demo");
        assert_eq!(super::super::instance::name(true), None, "the demo still leaves the app's own name alone");
    }

    #[tokio::test]
    async fn the_open_sessions_calendar_is_read_over_the_bus() {
        let server = FakeEwsServer::new();
        server.on("FindItem", &one_event());
        let hub = Hub::default();
        let (_app, calendar) = bus(&hub).await;
        assert_eq!(error_name(calendar.list_events(DAY.0, DAY.1).await), "SignedOut");

        let attached = hub.attach(share(&server, true), mpsc::unbounded_channel().0);
        assert!(calendar.list_events(DAY.0, DAY.1).await.unwrap().contains("Planlama"));
        assert_eq!(error_name(calendar.list_events(DAY.1, DAY.0).await), "InvalidRange");
        assert_eq!(error_name(calendar.get_event("AN-EMAIL").await), "NotFound");

        drop(attached);
        assert_eq!(error_name(calendar.list_events(DAY.0, DAY.1).await), "SignedOut", "nothing kept is given either");
    }

    #[tokio::test]
    async fn what_is_off_or_cannot_be_reached_says_so() {
        let server = FakeEwsServer::new();
        let hub = Hub::default();
        let (_app, calendar) = bus(&hub).await;
        let off = hub.attach(share(&server, false), mpsc::unbounded_channel().0);
        assert_eq!(error_name(calendar.list_events(DAY.0, DAY.1).await), "Disabled");
        drop(off);
        let _on = hub.attach(share(&server, true), mpsc::unbounded_channel().0); // no canned answer: an error of the server
        assert_eq!(error_name(calendar.list_events(DAY.0, DAY.1).await), "Offline");
    }

    #[tokio::test]
    async fn signing_out_ends_a_question_under_way() {
        let server = FakeEwsServer::new();
        server.on_reply("FindItem", FakeReply::Never);
        let hub = Hub::default();
        let (_app, calendar) = bus(&hub).await;
        let attached = hub.attach(share(&server, true), mpsc::unbounded_channel().0);
        let asked = tokio::spawn(async move { calendar.list_events(DAY.0, DAY.1).await });
        let sent = async {
            while server.operations().is_empty() {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        };
        tokio::time::timeout(Duration::from_secs(5), sent).await.expect("the question reaches the server");
        drop(attached);
        let answer = tokio::time::timeout(Duration::from_secs(5), asked).await.expect("answered at once").unwrap();
        assert_eq!(error_name(answer), "SignedOut");
    }

    #[tokio::test]
    async fn a_session_that_ends_late_does_not_take_the_next_ones_place() {
        let server = FakeEwsServer::new();
        server.on("FindItem", &one_event());
        let hub = Hub::default();
        let (_app, calendar) = bus(&hub).await;
        let first = hub.attach(share(&server, false), mpsc::unbounded_channel().0);
        let _second = hub.attach(share(&server, true), mpsc::unbounded_channel().0);
        drop(first);
        assert!(calendar.list_events(DAY.0, DAY.1).await.is_ok());
    }

    #[tokio::test]
    async fn the_panel_opens_a_listed_event_or_a_day_in_the_app() {
        let server = FakeEwsServer::new();
        server.on("FindItem", &one_event());
        let hub = Hub::default();
        let (_app, calendar) = bus(&hub).await;
        assert_eq!(error_name(calendar.show_day("2026-12-22", "").await), "SignedOut");
        let (shows, mut shown) = mpsc::unbounded_channel();
        let (share, preferences) = share_with(&server, true);
        let _attached = hub.attach(share, shows);
        assert_eq!(error_name(calendar.show_day("2026-12-22", "").await), "Disabled", "agents alone open nothing");
        preferences.update(|p| p.share_calendar_panel = true);
        assert_eq!(error_name(calendar.show_event("E1", "").await), "NotFound", "not listed yet");
        calendar.list_events(DAY.0, DAY.1).await.unwrap();
        calendar.show_event("E1", "belirteç").await.unwrap();
        let show = shown.recv().await.unwrap();
        assert!(matches!(&show.what, Shown::Event { id, .. } if id == "E1"), "{show:?}");
        assert_eq!(show.token.as_deref(), Some("belirteç"));
        calendar.show_day("2026-12-23", "").await.unwrap();
        assert_eq!(shown.recv().await, Some(Show { what: Shown::Day(chrono::NaiveDate::from_ymd_opt(2026, 12, 23).unwrap()), token: None }));
        assert_eq!(error_name(calendar.show_day("yarın", "").await), "InvalidRange");
    }

    #[tokio::test]
    async fn whether_agents_are_allowed_is_told_signed_in_or_not() {
        let hub = Hub::default();
        let (app, calendar) = bus(&hub).await;
        assert!(!calendar.agents_allowed().await.unwrap(), "nothing is known yet");
        let preferences = Model::new(UserPreferences::default());
        hub.follow(preferences.clone());
        assert!(!calendar.agents_allowed().await.unwrap());

        let mut changes = calendar.receive_changed().await.unwrap();
        tokio::spawn(tell_changes(app, hub.clone()));
        preferences.update(|p| p.reading_zoom = 125);
        assert!(tokio::time::timeout(Duration::from_millis(200), changes.next()).await.is_err(), "another preference");
        preferences.update(|p| p.share_calendar_agents = true);
        assert!(tokio::time::timeout(Duration::from_secs(5), changes.next()).await.is_ok_and(|c| c.is_some()));
        assert!(calendar.agents_allowed().await.unwrap());
        assert!(!calendar.panel_allowed().await.unwrap(), "each has its own");
        preferences.update(|p| p.share_calendar_panel = true);
        assert!(tokio::time::timeout(Duration::from_secs(5), changes.next()).await.is_ok_and(|c| c.is_some()));
        assert!(calendar.panel_allowed().await.unwrap());
    }

    #[tokio::test]
    async fn a_change_is_told_on_the_bus() {
        let server = FakeEwsServer::new();
        let hub = Hub::default();
        let (app, calendar) = bus(&hub).await;
        let mut changes = calendar.receive_changed().await.unwrap();
        tokio::spawn(tell_changes(app, hub.clone()));
        tokio::task::yield_now().await;
        let mut told = async || tokio::time::timeout(Duration::from_secs(5), changes.next()).await.is_ok_and(|c| c.is_some());
        hub.changed();
        assert!(told().await, "the calendar changed");
        let attached = hub.attach(share(&server, true), mpsc::unbounded_channel().0);
        assert!(told().await, "signed in");
        drop(attached);
        assert!(told().await, "signed out");
    }
}
