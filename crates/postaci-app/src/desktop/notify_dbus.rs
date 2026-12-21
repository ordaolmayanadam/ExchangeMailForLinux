//! The desktop's notification server (`org.freedesktop.Notifications`, over the session bus): the core's
//! [`Notifier`]. Its signals (a click, a notification gone, an activation token) come out of [`DbusNotifier::connect`]
//! as [`NotifierEvent`]s.

use postaci_core::notifications::center::{Capabilities, NoticeFuture, Notifier, NotifierEvent};
use postaci_core::notifications::content::{ActionKey, Notice, Urgency};
use postaci_core::diagnostics;
use std::collections::HashMap;
use std::time::Duration;
use tokio::sync::mpsc;
use zbus::zvariant::Value;

/// The app's name on its notifications.
const APP_NAME: &str = "Postacı";
/// The icon of the installed app (its desktop file's `Icon`).
const APP_ICON: &str = "internet-mail";
/// The installed desktop file, without `.desktop`: the server finds the app's name and icon there.
pub(crate) const DESKTOP_ENTRY: &str = postaci_core::app_info::APP_ID;
/// How long the server has to say what it can do.
const ASK_WAIT: Duration = Duration::from_secs(3);

#[zbus::proxy(
    interface = "org.freedesktop.Notifications",
    default_service = "org.freedesktop.Notifications",
    default_path = "/org/freedesktop/Notifications",
    gen_blocking = false
)]
trait Notifications {
    #[allow(clippy::too_many_arguments)]
    fn notify(
        &self,
        app_name: &str,
        replaces_id: u32,
        app_icon: &str,
        summary: &str,
        body: &str,
        actions: &[&str],
        hints: HashMap<&str, Value<'_>>,
        expire_timeout: i32,
    ) -> zbus::Result<u32>;

    fn close_notification(&self, id: u32) -> zbus::Result<()>;

    fn get_capabilities(&self) -> zbus::Result<Vec<String>>;

    #[zbus(signal)]
    fn action_invoked(&self, id: u32, action_key: String) -> zbus::Result<()>;

    #[zbus(signal)]
    fn notification_closed(&self, id: u32, reason: u32) -> zbus::Result<()>;

    #[zbus(signal)]
    fn activation_token(&self, id: u32, activation_token: String) -> zbus::Result<()>;
}

/// What the server says it can do.
pub fn capabilities(names: &[String]) -> Capabilities {
    let has = |name: &str| names.iter().any(|n| n == name);
    Capabilities { actions: has("actions"), body_markup: has("body-markup") }
}

/// The notice's hints: the app's desktop file, how urgent it is, and its category.
pub fn hints(notice: &Notice) -> HashMap<&'static str, Value<'static>> {
    let mut hints = HashMap::new();
    hints.insert("desktop-entry", Value::from(DESKTOP_ENTRY));
    hints.insert("urgency", Value::U8(if notice.urgency == Urgency::Critical { 2 } else { 1 }));
    if let Some(category) = notice.category {
        hints.insert("category", Value::from(category));
    }
    hints
}

/// The buttons as key and label one after the other, the click on the notification (`default`) first.
pub fn actions(notice: &Notice) -> Vec<String> {
    let mut actions = vec![ActionKey::Default.name().to_owned(), String::new()];
    for (key, label) in &notice.actions {
        actions.push(key.name().to_owned());
        actions.push(label.clone());
    }
    actions
}

/// The notification server, connected.
pub struct DbusNotifier {
    proxy: NotificationsProxy<'static>,
    caps: Capabilities,
}

impl DbusNotifier {
    /// The session bus's notification server and its events; none without a session bus or a server that answers
    /// (the app then shows no notifications).
    pub async fn connect() -> Option<(DbusNotifier, mpsc::UnboundedReceiver<NotifierEvent>)> {
        let connected = async {
            let connection = zbus::Connection::session().await?;
            DbusNotifier::connect_to(&connection).await
        };
        match tokio::time::timeout(ASK_WAIT, connected).await {
            Ok(Ok(connected)) => Some(connected),
            Ok(Err(e)) => {
                diagnostics::log("Notifications unavailable", error_kind(&e));
                None
            }
            Err(_) => {
                diagnostics::log("Notifications unavailable", "no answer");
                None
            }
        }
    }

    /// The notification server on this connection.
    pub async fn connect_to(connection: &zbus::Connection) -> zbus::Result<(DbusNotifier, mpsc::UnboundedReceiver<NotifierEvent>)> {
        let proxy = NotificationsProxy::new(connection).await?;
        // One stream for the three signals, so that a token comes out before the action it is for.
        let rule = zbus::MatchRule::builder()
            .msg_type(zbus::message::Type::Signal)
            .interface("org.freedesktop.Notifications")?
            .path("/org/freedesktop/Notifications")?
            .build();
        let mut stream = zbus::MessageStream::for_match_rule(rule, connection, None).await?;
        let caps = capabilities(&proxy.get_capabilities().await?);
        let (tx, rx) = mpsc::unbounded_channel();
        let connection = connection.clone();
        tokio::spawn(async move {
            use futures_util::StreamExt;
            // The server's unique name, asked again when a signal comes from another (the server may have restarted).
            let mut owner: Option<String> = None;
            while let Some(message) = stream.next().await {
                let Ok(message) = message else { continue };
                let sender = message.header().sender().map(|s| s.to_string());
                if let Some(sender) = &sender
                    && owner.as_ref() != Some(sender)
                {
                    owner = server_name(&connection).await;
                }
                if !from_server(sender.as_deref(), owner.as_deref()) {
                    continue;
                }
                if let Some(event) = event_of(&message)
                    && tx.send(event).is_err()
                {
                    break;
                }
            }
        });
        Ok((DbusNotifier { proxy, caps }, rx))
    }
}

impl Notifier for DbusNotifier {
    fn capabilities(&self) -> Capabilities {
        self.caps
    }

    fn show(&self, notice: &Notice) -> NoticeFuture<'_, Option<u32>> {
        let body = notice.body.join("\n");
        let title = notice.title.clone();
        let actions = actions(notice);
        let hints = hints(notice);
        Box::pin(async move {
            let actions: Vec<&str> = actions.iter().map(String::as_str).collect();
            match self.proxy.notify(APP_NAME, 0, APP_ICON, &title, &body, &actions, hints, -1).await {
                Ok(id) => Some(id),
                Err(e) => {
                    diagnostics::log("Notification", error_kind(&e));
                    None
                }
            }
        })
    }

    fn close(&self, id: u32) -> NoticeFuture<'_, ()> {
        Box::pin(async move {
            if let Err(e) = self.proxy.close_notification(id).await {
                diagnostics::log("Closing a notification", error_kind(&e));
            }
        })
    }
}

/// Whether a signal is the notification server's own: on a bus, sent by the owner of its name, so another program
/// cannot press a notice's "Sil"; a direct connection (no sender) has only the server at its other end.
fn from_server(sender: Option<&str>, owner: Option<&str>) -> bool {
    match sender {
        None => true,
        Some(sender) => owner == Some(sender),
    }
}

/// The unique name owning `org.freedesktop.Notifications` on the bus now.
async fn server_name(connection: &zbus::Connection) -> Option<String> {
    let bus = zbus::fdo::DBusProxy::new(connection).await.ok()?;
    let name = zbus::names::BusName::try_from("org.freedesktop.Notifications").ok()?;
    bus.get_name_owner(name).await.ok().map(|owner| owner.to_string())
}

/// A signal of the notification server, as an event.
fn event_of(message: &zbus::Message) -> Option<NotifierEvent> {
    let header = message.header();
    let body = message.body();
    match header.member()?.as_str() {
        "ActionInvoked" => body.deserialize::<(u32, String)>().ok().map(|(id, key)| NotifierEvent::Action { id, key }),
        "ActivationToken" => body.deserialize::<(u32, String)>().ok().map(|(id, token)| NotifierEvent::Token { id, token }),
        "NotificationClosed" => body.deserialize::<(u32, u32)>().ok().map(|(id, _)| NotifierEvent::Closed { id }),
        _ => None,
    }
}

/// The kind of a D-Bus failure, for the log (its text can name the bus address).
fn error_kind(e: &zbus::Error) -> &'static str {
    match e {
        zbus::Error::MethodError(..) | zbus::Error::FDO(_) => "server error",
        zbus::Error::InputOutput(_) => "connection",
        zbus::Error::Address(_) => "no session bus",
        _ => "D-Bus",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use postaci_ews::model::MeetingResponse;
    use std::sync::{Arc, Mutex};
    use zbus::object_server::SignalEmitter;

    fn notice(urgency: Urgency, category: Option<&'static str>) -> Notice {
        Notice {
            title: "Elif".into(),
            body: vec!["Gündem".into(), "Yarın 10:00".into()],
            actions: vec![(ActionKey::MarkRead, "Okundu yap".into()), (ActionKey::Respond(MeetingResponse::Decline), "Reddet".into())],
            urgency,
            category,
        }
    }

    #[test]
    fn hints_carry_urgency_category_and_desktop_entry() {
        let h = hints(&notice(Urgency::Normal, Some("email.arrived")));
        assert_eq!(h.get("desktop-entry"), Some(&Value::from(postaci_core::app_info::APP_ID)));
        assert_eq!(h.get("urgency"), Some(&Value::U8(1)));
        assert_eq!(h.get("category"), Some(&Value::from("email.arrived")));
        let h = hints(&notice(Urgency::Critical, None));
        assert_eq!(h.get("urgency"), Some(&Value::U8(2)));
        assert!(!h.contains_key("category"));
    }

    #[test]
    fn actions_go_as_key_label_pairs_default_first() {
        assert_eq!(actions(&notice(Urgency::Normal, None)), ["default", "", "read", "Okundu yap", "decline", "Reddet"]);
    }

    #[test]
    fn capabilities_are_read_from_the_servers_list() {
        let names = |l: &[&str]| l.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(capabilities(&names(&["body", "actions", "body-markup"])), Capabilities { actions: true, body_markup: true });
        assert_eq!(capabilities(&names(&["body"])), Capabilities::default());
    }

    /// What a notification asked for: app name, icon, title, actions, timeout.
    type Sent = (String, String, String, Vec<String>, i32);

    /// A notification server that keeps what it was sent.
    #[derive(Clone, Default)]
    struct FakeServer {
        sent: Arc<Mutex<Vec<Sent>>>,
        closed: Arc<Mutex<Vec<u32>>>,
    }

    #[zbus::interface(name = "org.freedesktop.Notifications")]
    impl FakeServer {
        #[allow(clippy::too_many_arguments)]
        fn notify(
            &self,
            app_name: String,
            _replaces_id: u32,
            app_icon: String,
            summary: String,
            _body: String,
            actions: Vec<String>,
            _hints: HashMap<String, zbus::zvariant::OwnedValue>,
            expire_timeout: i32,
        ) -> u32 {
            let mut sent = self.sent.lock().unwrap();
            sent.push((app_name, app_icon, summary, actions, expire_timeout));
            sent.len() as u32 + 6
        }

        fn close_notification(&self, id: u32) {
            self.closed.lock().unwrap().push(id);
        }

        fn get_capabilities(&self) -> Vec<String> {
            vec!["actions".into(), "body".into()]
        }

        #[zbus(signal)]
        async fn action_invoked(emitter: &SignalEmitter<'_>, id: u32, action_key: &str) -> zbus::Result<()>;

        #[zbus(signal)]
        async fn activation_token(emitter: &SignalEmitter<'_>, id: u32, activation_token: &str) -> zbus::Result<()>;

        #[zbus(signal)]
        async fn notification_closed(emitter: &SignalEmitter<'_>, id: u32, reason: u32) -> zbus::Result<()>;
    }

    #[test]
    fn only_the_servers_own_signals_count() {
        assert!(from_server(Some(":1.7"), Some(":1.7")));
        assert!(!from_server(Some(":1.9"), Some(":1.7")), "another program");
        assert!(!from_server(Some(":1.9"), None), "no server on the bus");
        assert!(from_server(None, None), "a direct connection: only the server is there");
    }

    #[tokio::test]
    async fn a_notice_reaches_the_server_and_its_action_comes_back() {
        let (a, b) = tokio::net::UnixStream::pair().unwrap();
        let server = FakeServer::default();
        let guid = zbus::Guid::generate();
        let (server_conn, client_conn) = tokio::join!(
            async {
                zbus::connection::Builder::unix_stream(a)
                    .server(guid)
                    .unwrap()
                    .p2p()
                    .serve_at("/org/freedesktop/Notifications", server.clone())
                    .unwrap()
                    .build()
                    .await
                    .unwrap()
            },
            async { zbus::connection::Builder::unix_stream(b).p2p().build().await.unwrap() },
        );
        let (notifier, mut events) = DbusNotifier::connect_to(&client_conn).await.unwrap();
        assert_eq!(notifier.capabilities(), Capabilities { actions: true, body_markup: false });

        let id = notifier.show(&notice(Urgency::Normal, None)).await;
        assert_eq!(id, Some(7));
        let sent = server.sent.lock().unwrap().clone();
        assert_eq!(sent[0].0, "Postacı");
        assert_eq!(sent[0].1, "internet-mail");
        assert_eq!(sent[0].2, "Elif");
        assert_eq!(sent[0].3[..2], ["default".to_owned(), String::new()]);
        assert_eq!(sent[0].4, -1, "the server decides how long it stays");

        let emitter = SignalEmitter::new(&server_conn, "/org/freedesktop/Notifications").unwrap();
        FakeServer::activation_token(&emitter, 7, "tok").await.unwrap();
        FakeServer::action_invoked(&emitter, 7, "read").await.unwrap();
        FakeServer::notification_closed(&emitter, 7, 2).await.unwrap();
        let mut got = Vec::new();
        while got.len() < 3 {
            got.push(tokio::time::timeout(Duration::from_secs(5), events.recv()).await.unwrap().unwrap());
        }
        assert!(got.contains(&NotifierEvent::Token { id: 7, token: "tok".into() }));
        assert!(got.contains(&NotifierEvent::Action { id: 7, key: "read".into() }));
        assert!(got.contains(&NotifierEvent::Closed { id: 7 }));
        // The token comes before its action.
        let at = |e: &NotifierEvent| got.iter().position(|g| g == e).unwrap();
        assert!(at(&NotifierEvent::Token { id: 7, token: "tok".into() }) < at(&NotifierEvent::Action { id: 7, key: "read".into() }));

        notifier.close(7).await;
        assert_eq!(*server.closed.lock().unwrap(), [7]);
    }
}
