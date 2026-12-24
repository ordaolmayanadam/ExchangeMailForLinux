//! Drives the desktop side in the real web view (WebKitGTK) on the demo mailbox, with a new message every 5 seconds:
//! the notifications (new mail and its "Okundu yap", a reminder and its buttons, quiet hours), the tray icon (its
//! tooltip, closing to the tray with the one-time notice, a click bringing the window back) and printing offered for
//! an open message; and a local agent reading the calendar as long as its card is on. A notification server and a tray watcher of its own stand in for the desktop's on the session bus,
//! so run it on a private one, with its own settings folder (`POSTACI_HOME` in a temporary folder):
//! `dbus-run-session -- cargo run -q -p postaci-app --example desktop_probe`
//! Prints one line per check and exits with 0 when all pass.

use dioxus::prelude::*;
use postaci_app::args::Args;
use postaci_app::mail::protocol;
use postaci_app::shell::{App, Startup};
use postaci_core::preferences::AppTheme;
use postaci_core::strings::{fmt, text, S};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;
use zbus::object_server::SignalEmitter;

const NOTIFICATIONS: &str = "/org/freedesktop/Notifications";

/// A notification the app sent: its id, title, body and action keys.
#[derive(Debug, Clone)]
struct Sent {
    id: u32,
    title: String,
    body: String,
    actions: Vec<String>,
}

#[derive(Default)]
struct Desk {
    sent: Mutex<Vec<Sent>>,
    closed: Mutex<Vec<u32>>,
    /// What registered with the tray watcher (the item's bus name).
    items: Mutex<Vec<String>>,
}

static DESK: OnceLock<Arc<Desk>> = OnceLock::new();
static BUS: OnceLock<zbus::Connection> = OnceLock::new();
/// `GDK_BACKEND` and `WEBKIT_DISABLE_DMABUF_RENDERER` as the probe started with them.
static START_ENV: OnceLock<[Option<String>; 2]> = OnceLock::new();
const START_KEYS: [&str; 2] = ["GDK_BACKEND", "WEBKIT_DISABLE_DMABUF_RENDERER"];

fn desk() -> &'static Desk {
    DESK.get().expect("the fake desktop is up")
}

/// The desktop's notification server: keeps what it is sent.
struct Notifications(Arc<Desk>);

#[zbus::interface(name = "org.freedesktop.Notifications")]
impl Notifications {
    #[allow(clippy::too_many_arguments)]
    fn notify(
        &self,
        _app_name: String,
        _replaces_id: u32,
        _app_icon: String,
        summary: String,
        body: String,
        actions: Vec<String>,
        _hints: HashMap<String, zbus::zvariant::OwnedValue>,
        _expire_timeout: i32,
    ) -> u32 {
        let mut sent = self.0.sent.lock().unwrap();
        let id = sent.len() as u32 + 1;
        let actions = actions.chunks(2).map(|pair| pair[0].clone()).collect();
        sent.push(Sent { id, title: summary, body, actions });
        id
    }

    fn close_notification(&self, id: u32) {
        self.0.closed.lock().unwrap().push(id);
    }

    fn get_capabilities(&self) -> Vec<String> {
        vec!["actions".into(), "body".into()]
    }

    fn get_server_information(&self) -> (String, String, String, String) {
        ("probe".into(), "postaci".into(), "1".into(), "1.2".into())
    }

    #[zbus(signal)]
    async fn action_invoked(emitter: &SignalEmitter<'_>, id: u32, action_key: &str) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn notification_closed(emitter: &SignalEmitter<'_>, id: u32, reason: u32) -> zbus::Result<()>;
}

/// The panel's tray watcher, with a host registered: the app's icon registers here.
struct Watcher(Arc<Desk>);

#[zbus::interface(name = "org.kde.StatusNotifierWatcher")]
impl Watcher {
    fn register_status_notifier_item(&self, service: String, #[zbus(header)] header: zbus::message::Header<'_>) {
        // A name, or a path on the sender's connection.
        let name = if service.starts_with('/') { header.sender().map(|s| s.to_string()).unwrap_or_default() } else { service };
        self.0.items.lock().unwrap().push(name);
    }

    fn register_status_notifier_host(&self, _service: String) {}

    #[zbus(property)]
    fn is_status_notifier_host_registered(&self) -> bool {
        true
    }

    #[zbus(property)]
    fn registered_status_notifier_items(&self) -> Vec<String> {
        self.0.items.lock().unwrap().clone()
    }

    #[zbus(property)]
    fn protocol_version(&self) -> i32 {
        0
    }
}

/// Takes the notification server's and the tray watcher's names on the (private) session bus, on a thread of its own.
fn fake_desktop() {
    let desk = Arc::new(Desk::default());
    let _ = DESK.set(desk.clone());
    let (ready, up) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().expect("a runtime");
        runtime.block_on(async move {
            let built = async {
                zbus::connection::Builder::session()?
                    .name("org.freedesktop.Notifications")?
                    .name("org.kde.StatusNotifierWatcher")?
                    .serve_at(NOTIFICATIONS, Notifications(desk.clone()))?
                    .serve_at("/StatusNotifierWatcher", Watcher(desk))?
                    .build()
                    .await
            };
            match built.await {
                Ok(connection) => {
                    let _ = BUS.set(connection);
                    let _ = ready.send(true);
                    std::future::pending::<()>().await;
                }
                Err(e) => {
                    eprintln!("the fake desktop could not start: {e}");
                    let _ = ready.send(false);
                }
            }
        });
    });
    if !up.recv().unwrap_or(false) {
        std::process::exit(2);
    }
}

fn main() {
    let home = std::env::temp_dir().join(format!("postaci-desktop-probe-{}", std::process::id()));
    std::fs::create_dir_all(&home).expect("a settings folder for the probe");
    // SAFETY: before any other thread runs; every path the app uses is read from here on.
    unsafe { std::env::set_var("POSTACI_HOME", &home) };
    postaci_app::window::tune_web_view();
    START_ENV.set(START_KEYS.map(|k| std::env::var(k).ok())).unwrap();
    fake_desktop();
    let args = Args {
        demo: true,
        demo_language: Some("tr".into()),
        demo_latency: Duration::from_millis(60),
        demo_incoming: Some(Duration::from_secs(5)),
        ..Args::default()
    };
    let mut preferences = postaci_app::session::settings_store(&args).load_preferences();
    preferences.language = "tr".into();
    preferences.theme = AppTheme::Light;
    postaci_app::session::apply_locale(&preferences.language);
    let tray = postaci_app::tray::host_available();
    let window = postaci_app::window::main_window(&preferences);
    Startup::set(Startup::new(args, preferences, postaci_app::window::button_layout()).with_tray_host(tray));
    let config = postaci_app::window::web_config()
        // The app's own window, as `main` makes it (hidden until the app shows it).
        .with_window(window.with_title("desktop probe"))
        .with_menu(None)
        .with_custom_head(format!("<style>{}{}</style>", postaci_app::font::font_face_css(), postaci_app::APP_CSS))
        .with_asynchronous_custom_protocol("postaci", |_id, request, responder| protocol::handle(request, responder))
        .with_navigation_handler(protocol::allow_navigation);
    dioxus::LaunchBuilder::desktop().with_cfg(config).launch(Probe);
}

#[component]
fn Probe() -> Element {
    use_hook(|| {
        spawn(async {
            let ok = run().await;
            // What the app logged (operation names and counts only: the demo's).
            if !ok {
                let log = postaci_core::paths::state_dir().join("postaci.log");
                println!("--- log ---\n{}", std::fs::read_to_string(log).unwrap_or_default());
            }
            let _ = std::fs::remove_dir_all(std::env::var("POSTACI_HOME").unwrap_or_default());
            std::process::exit(if ok { 0 } else { 1 });
        })
    });
    rsx! { App {} }
}

async fn js(code: &str) -> serde_json::Value {
    document::eval(code).await.unwrap_or(serde_json::Value::Null)
}

async fn wait_js(code: &str, wait: Duration) -> bool {
    let until = tokio::time::Instant::now() + wait;
    loop {
        if js(code).await == serde_json::Value::Bool(true) {
            return true;
        }
        if tokio::time::Instant::now() > until {
            return false;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

/// Waits until `test` holds.
async fn wait_for(wait: Duration, mut test: impl FnMut() -> bool) -> bool {
    let until = tokio::time::Instant::now() + wait;
    loop {
        if test() {
            return true;
        }
        if tokio::time::Instant::now() > until {
            return false;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

fn report(name: &str, ok: bool, detail: &str) -> bool {
    println!("{name}: {}{}", if ok { "ok" } else { "FAIL" }, if detail.is_empty() { String::new() } else { format!(" ({detail})") });
    ok
}

fn q(s: &str) -> String {
    serde_json::to_string(s).unwrap()
}

/// Clicks what `selector` finds once it is there. Waiting and clicking are apart: an answer from the page can get
/// lost, and asking again must not click twice.
async fn click(selector: &str) -> bool {
    let there = wait_js(&format!("const e = document.querySelector({}); return !!e && !e.disabled;", q(selector)), Duration::from_secs(5)).await;
    if there {
        document::eval(&format!("document.querySelector({})?.click();", q(selector)));
    }
    tokio::time::sleep(Duration::from_millis(300)).await;
    there
}

/// The first notification sent after `after` that `test` accepts.
async fn notice(after: usize, wait: Duration, test: impl Fn(&Sent) -> bool) -> Option<Sent> {
    let mut found = None;
    wait_for(wait, || {
        found = desk().sent.lock().unwrap().iter().skip(after).find(|s| test(s)).cloned();
        found.is_some()
    })
    .await;
    found
}

fn sent_count() -> usize {
    desk().sent.lock().unwrap().len()
}

/// The desktop reports a click on a notification's button.
async fn invoke(id: u32, key: &str) {
    let emitter = SignalEmitter::new(BUS.get().unwrap(), NOTIFICATIONS).unwrap();
    let _ = Notifications::action_invoked(&emitter, id, key).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
}

/// Another program on the session bus sends the notification server's signal as if it were the server.
async fn forge(id: u32, key: &str) {
    let Ok(other) = zbus::Connection::session().await else { return };
    let emitter = SignalEmitter::new(&other, NOTIFICATIONS).unwrap();
    let _ = Notifications::action_invoked(&emitter, id, key).await;
    tokio::time::sleep(Duration::from_millis(1500)).await;
}

/// The tray item's tooltip title, and a click on it.
async fn tray_item() -> Option<zbus::Proxy<'static>> {
    let name = desk().items.lock().unwrap().first().cloned()?;
    zbus::Proxy::new(BUS.get().unwrap(), name, "/StatusNotifierItem", "org.kde.StatusNotifierItem").await.ok()
}

/// A tool's answer as an agent gets it: whether it is an error, and its text.
async fn call<T: postaci_app::mcp::protocol::Tools>(agent: &mut postaci_app::mcp::protocol::Server<T>, tool: &str, arguments: serde_json::Value) -> (bool, String) {
    let request = serde_json::json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": tool, "arguments": arguments, "_meta": {
        "io.modelcontextprotocol/protocolVersion": postaci_app::mcp::protocol::MODERN, "io.modelcontextprotocol/clientCapabilities": {} } } });
    let answer = agent.handle(&request.to_string()).await.unwrap_or_default();
    let answer: serde_json::Value = serde_json::from_str(&answer).unwrap_or_default();
    let result = &answer["result"];
    (result["isError"] != false, result["content"][0]["text"].as_str().unwrap_or_default().to_owned())
}

async fn run() -> bool {
    let mut all = true;

    // The app stays on Wayland and leaves its environment as it found it: what it starts (itself again on a restart,
    // the browser) inherits it, and dioxus' own default puts `GDK_BACKEND=x11` there.
    let now = START_KEYS.map(|k| std::env::var(k).ok());
    let before = START_ENV.get().unwrap();
    all &= report("the_environment_is_left_alone", &now == before, &format!("{before:?} -> {now:?}"));
    if !report("the_mail_page_opens", wait_js("return !!document.querySelector('.mail-page .it');", Duration::from_secs(15)).await, "") {
        return false;
    }

    // The window keeps its size: telling the desktop of the shadow must not set the window resizing itself. The
    // window is made as the main window is (1440 x 900, as large as the probe's screen), which the desktop fits.
    // The window's own size (GTK's, without the frame's shadow), in logical pixels.
    let mut sizes = Vec::new();
    for _ in 0..10 {
        use dioxus::desktop::tao::platform::unix::WindowExtUnix;
        use gtk::prelude::GtkWindowExt;
        sizes.push(dioxus::desktop::window().window.gtk_window().size());
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    sizes.dedup();
    all &= report("the_window_keeps_its_size", sizes == [(1440, 900)], &format!("{sizes:?}"));

    // The app's own title bar sits in GTK's client-side frame: its surface holds the theme's shadow around the window.
    let frame = {
        use dioxus::desktop::tao::platform::unix::WindowExtUnix;
        use gtk::prelude::{GtkWindowExt, WidgetExt};
        let gtk_window = dioxus::desktop::window().window.gtk_window().clone();
        let surface = gtk_window.window().map(|w| (w.width(), w.height()));
        (gtk_window.titlebar().is_some(), gtk_window.size(), surface)
    };
    let shadowed = frame.0 && frame.2.is_some_and(|(w, h)| w > frame.1.0 && h > frame.1.1);
    all &= report("the_own_frame_is_gtks_with_its_shadow_outside", shadowed, &format!("{frame:?}"));

    // New mail: the sender as the title, the subject first in the body, "Okundu yap" and "Sil".
    let mail = notice(0, Duration::from_secs(15), |s| s.actions.iter().any(|a| a == "read")).await;
    let shown = mail.as_ref().is_some_and(|m| {
        m.actions == ["default", "read", "delete"] && m.title.ends_with(text(S::Notification_LinuxDemo)) && !m.body.is_empty()
    });
    all &= report("new_mail_is_notified", shown, &format!("{mail:?}"));

    // "Okundu yap": its row in the list is no longer unread, and the notice goes.
    if let Some(m) = &mail {
        let subject = m.body.lines().next().unwrap_or_default().to_owned();
        let row = format!("[...document.querySelectorAll('.mail-page .it')].find(r => r.textContent.includes({}))", q(&subject));
        wait_js(&format!("return !!{row};"), Duration::from_secs(10)).await;
        // Only the notification server's own signals count: a forged "Okundu yap" from another program does nothing.
        forge(m.id, "read").await;
        let still = js(&format!("const r = {row}; return !!r && r.classList.contains('u');")).await == serde_json::Value::Bool(true);
        all &= report("a_forged_notice_action_is_ignored", still, &subject);
        invoke(m.id, "read").await;
        let read = wait_js(&format!("const r = {row}; return !!r && !r.classList.contains('u');"), Duration::from_secs(10)).await;
        let closed = wait_for(Duration::from_secs(5), || desk().closed.lock().unwrap().contains(&m.id)).await;
        all &= report("read_on_the_notice_marks_the_row_read", read && closed, &subject);
    } else {
        all &= report("read_on_the_notice_marks_the_row_read", false, "no notice");
    }

    // The quick sync's reminder: Katıl, Ertele, Kapat, Hazırlan; it stays on screen.
    let reminder = notice(0, Duration::from_secs(15), |s| s.title.starts_with("Hızlı görüşme")).await;
    let buttons = reminder.as_ref().is_some_and(|r| r.actions == ["default", "join", "snooze", "dismiss", "prepare"] && r.body.contains(" sonra · "));
    all &= report("the_reminder_is_notified_with_its_buttons", buttons, &format!("{reminder:?}"));

    // A click on it opens the calendar; the notice stays.
    if let Some(r) = &reminder {
        invoke(r.id, "default").await;
        let calendar = wait_js("return !!document.querySelector('.calendar-page');", Duration::from_secs(10)).await;
        all &= report("the_reminder_opens_the_calendar", calendar && !desk().closed.lock().unwrap().contains(&r.id), "");
        // "Kapat": the notice goes.
        invoke(r.id, "dismiss").await;
        let closed = wait_for(Duration::from_secs(5), || desk().closed.lock().unwrap().contains(&r.id)).await;
        all &= report("dismiss_on_the_reminder_closes_it", closed, "");
    } else {
        all &= report("the_reminder_opens_the_calendar", false, "no reminder");
        all &= report("dismiss_on_the_reminder_closes_it", false, "no reminder");
    }

    // Quiet hours around now: the next arrivals are not notified.
    let now = chrono::Local::now();
    let hhmm = |t: chrono::DateTime<chrono::Local>| t.format("%H:%M").to_string();
    Startup::get().live.update(|p| {
        p.quiet_hours_enabled = true;
        p.quiet_start = hhmm(now - chrono::Duration::hours(1));
        p.quiet_end = hhmm(now + chrono::Duration::hours(1));
    });
    // The demo keeps only the last arrivals: their numbers ("Kısa bir soru (3)") say that new ones came.
    let newest = "return Math.max(0, ...[...document.querySelectorAll('.mail-page .it')].map(r => +((r.textContent.match(/\\((\\d+)\\)/) || [0, 0])[1])));";
    let mail_page = click(&format!(".rail-item[title={}]", q(text(S::Nav_Mail)))).await;
    tokio::time::sleep(Duration::from_millis(500)).await;
    let before_newest = js(newest).await.as_u64().unwrap_or(0);
    let before = sent_count();
    tokio::time::sleep(Duration::from_secs(12)).await;
    let after_newest = js(newest).await.as_u64().unwrap_or(0);
    let quiet = !desk().sent.lock().unwrap().iter().skip(before).any(|s| s.actions.iter().any(|a| a == "read"));
    all &= report("quiet_hours_hold_back_new_mail", mail_page && quiet && after_newest > before_newest, &format!("newest {before_newest} → {after_newest}"));
    Startup::get().live.update(|p| p.quiet_hours_enabled = false);

    // Printing is offered for an open message (the dialog is not opened).
    let opened = click(".mail-page .it:not(.ph)").await && wait_js("return !!document.querySelector('.message-frame');", Duration::from_secs(10)).await;
    let more = click(&format!(".reading [aria-label={}]", q(text(S::Common_MoreOptions)))).await;
    let print = wait_js(
        &format!("const b = [...document.querySelectorAll('[role=menuitem]')].find(b => b.textContent.includes({})); return !!b && !b.disabled;", q(text(S::Mail_Print))),
        Duration::from_secs(5),
    )
    .await;
    js("document.querySelector('.menu-scrim')?.click(); return true;").await;
    all &= report("print_is_enabled_for_an_open_message", opened && more && print, "");

    // A local agent reads the demo's calendar over the real session bus: the list, an event's details, and of the
    // private event only its time.
    let mut agent = postaci_app::mcp::protocol::Server::new(postaci_app::mcp::tools::CalendarTools::new(postaci_app::mcp::bus::BusCalendar::new(true)));
    let day = |days: i64| (chrono::Local::now().date_naive() + chrono::Duration::days(days)).to_string();
    let range = serde_json::json!({ "start": day(-14), "end": day(14) });
    let (refused, listed) = call(&mut agent, "list_events", range.clone()).await;
    let events: serde_json::Value = serde_json::from_str(&listed).unwrap_or_default();
    let events = events["events"].as_array().cloned().unwrap_or_default();
    let mut texts = listed.clone();
    let mut detailed = 0;
    for event in &events {
        let (refused, detail) = call(&mut agent, "get_event", serde_json::json!({ "id": event["id"] })).await;
        detailed += usize::from(!refused);
        texts.push_str(&detail);
    }
    let private = texts.contains(text(S::Calendar_LinuxPrivateEvent)) && !texts.contains("Tedarikçi görüşmesi");
    all &= report(
        "an_agent_reads_the_demo_calendar",
        !refused && !events.is_empty() && detailed == events.len() && private,
        &format!("{} events, {detailed} with details, private only as such: {private}", events.len()),
    );

    // The panel's click: the calendar at that event, selected; and a day.
    let bus = async {
        let connection = zbus::Connection::session().await?;
        postaci_app::desktop::calendar_dbus::CalendarBusProxy::new(&connection, postaci_app::desktop::calendar_dbus::DEMO_NAME).await
    };
    let opened = match bus.await {
        Ok(panel) => {
            let event = events.iter().find(|e| e["is_private"] == false && e["is_cancelled"] == false).cloned().unwrap_or_default();
            let asked = panel.show_event(event["id"].as_str().unwrap_or_default(), "").await;
            let title = event["title"].as_str().unwrap_or_default();
            let selected = wait_js(&format!("const d = document.querySelector('.calendar-page .cal-detail, .calendar-page [data-pane=detail]'); return !!d && d.textContent.includes({});", q(title)), Duration::from_secs(10)).await;
            let unknown = panel.show_event("AN-EMAIL", "").await.is_err();
            (asked.is_ok(), selected, unknown, panel.show_day(&day(0), "").await.is_ok())
        }
        Err(_) => (false, false, false, false),
    };
    all &= report("a_click_in_the_panel_opens_the_event", opened == (true, true, true, true), &format!("(asked, selected, unknown refused, day) {opened:?}"));

    // The card's own switch, off: the next question is refused, though the answer is still at hand.
    let opened = click(&format!(".rail-item[title={}]", q(text(S::Nav_Settings)))).await && click("#section-1").await;
    let command = wait_js("return (document.querySelector('#agent-command')?.textContent || '').includes('claude mcp add');", Duration::from_secs(5)).await;
    let switched = click("#card-Agents .sw").await;
    let (refused, answer) = call(&mut agent, "list_events", range).await;
    let off = refused && answer == postaci_core::calendar_share::ShareError::Disabled.message();
    let gone = wait_js("return !document.querySelector('#agent-command');", Duration::from_secs(5)).await;
    all &= report("turning_the_card_off_ends_the_access", opened && command && switched && off && gone, &format!("command {command}, refused {off}, closed {gone}"));
    click(&format!(".rail-item[title={}]", q(text(S::Nav_Mail)))).await;

    // The tray: the icon registered, its tooltip says it is the demo.
    let registered = wait_for(Duration::from_secs(10), || !desk().items.lock().unwrap().is_empty()).await;
    let item = tray_item().await;
    let tooltip = match &item {
        Some(item) => item.get_property::<(String, Vec<(i32, i32, Vec<u8>)>, String, String)>("ToolTip").await.map(|t| t.2).unwrap_or_default(),
        None => String::new(),
    };
    all &= report("the_tray_shows_the_icon", registered && tooltip.contains(text(S::Notification_LinuxDemo)), &tooltip);

    // The icon is the symbolic envelope, in a folder the panel can find it in.
    let (name, theme) = match &item {
        Some(item) => (
            item.get_property::<String>("IconName").await.unwrap_or_default(),
            item.get_property::<String>("IconThemePath").await.unwrap_or_default(),
        ),
        None => (String::new(), String::new()),
    };
    let file = std::path::Path::new(&theme).join("hicolor/22x22/status").join(format!("{name}.svg"));
    // The demo has unread mail: the envelope with its dot.
    all &= report("the_tray_icon_is_symbolic", name == "postacitray-unread-symbolic" && file.is_file(), &format!("{name} in {theme}"));

    // The window buttons take no focus (Windows' caption buttons are not in the tab order, and a click leaves the
    // focus where it was): no ring is left on them after minimizing and coming back.
    let unfocusable = wait_js(
        "const bs = [...document.querySelectorAll('.wc')]; if (!bs.length) return false; \
         const e = new MouseEvent('mousedown', { bubbles: true, cancelable: true, button: 0 }); bs[0].dispatchEvent(e); \
         return bs.every(b => b.tabIndex === -1) && e.defaultPrevented && !document.activeElement?.classList.contains('wc');",
        Duration::from_secs(5),
    )
    .await;
    all &= report("the_window_buttons_take_no_focus", unfocusable, "");

    // No room is kept for window buttons a side does not have, so the title bar's logo stands over the rail's icons.
    let aligned = js(
        "const center = e => { const r = e.getBoundingClientRect(); return r.left + r.width / 2; }; \
         const logo = document.querySelector('.tb .logo'), icon = document.querySelector('.rail-item svg'); \
         return [[...document.querySelectorAll('.tb .wcs')].every(w => w.children.length > 0), \
                 logo && icon ? Math.round(center(logo) - center(icon)) : null];",
    )
    .await;
    all &= report("the_title_bar_logo_stands_over_the_rail", aligned[0] == true && aligned[1].as_f64().is_some_and(|d| d.abs() <= 2.0), &aligned.to_string());

    // The window's corners are round, and square while it is maximized.
    let radius = "return getComputedStyle(document.querySelector('.win')).borderTopLeftRadius";
    let round = wait_js(&format!("{radius} === '8px';"), Duration::from_secs(5)).await;
    dioxus::desktop::window().set_maximized(true);
    let square = wait_js(&format!("{radius} === '0px';"), Duration::from_secs(5)).await;
    dioxus::desktop::window().set_maximized(false);
    let round_again = wait_js(&format!("{radius} === '8px';"), Duration::from_secs(5)).await;
    all &= report("the_window_corners_are_round_unless_maximized", round && square && round_again, &format!("{round} {square} {round_again}"));

    // The window's size is kept for the next start, in the file too.
    let kept = || postaci_app::session::settings_store(&Startup::get().args).load_preferences();
    dioxus::desktop::window().set_inner_size(dioxus::desktop::LogicalSize::new(1210.0, 770.0));
    let sized = wait_for(Duration::from_secs(5), || (kept().window_width, kept().window_height) == (1210, 770)).await;
    all &= report("the_window_size_is_kept", sized, &format!("{} x {}", kept().window_width, kept().window_height));
    dioxus::desktop::window().set_maximized(true);
    let maximized = wait_for(Duration::from_secs(5), || kept().window_maximized && kept().window_width == 1210).await;
    dioxus::desktop::window().set_maximized(false);
    let normal = wait_for(Duration::from_secs(5), || !kept().window_maximized && kept().window_width == 1210).await;
    all &= report("a_maximized_window_keeps_the_size_it_goes_back_to", maximized && normal, &format!("{maximized} {normal}"));

    // Closing the window hides it in the tray, the first time with a notice.
    let before = sent_count();
    let closed = click(".wc.x").await;
    let hidden = wait_for(Duration::from_secs(5), || !dioxus::desktop::window().is_visible()).await;
    let title = fmt(S::Tray_StillRunningTitle, &[&postaci_core::app_info::NAME]);
    let hint = notice(before, Duration::from_secs(5), |s| s.title.starts_with(&title)).await;
    all &= report("closing_hides_to_the_tray_with_a_notice", closed && hidden && hint.is_some(), &format!("{hint:?}"));

    // A click on the icon brings the window back.
    if let Some(item) = &item {
        let _ = item.call_method("Activate", &(0i32, 0i32)).await;
    }
    let back = wait_for(Duration::from_secs(5), || dioxus::desktop::window().is_visible()).await;
    all &= report("the_tray_click_shows_the_window", back, "");

    // The second close: no second notice.
    let before = sent_count();
    click(".wc.x").await;
    wait_for(Duration::from_secs(5), || !dioxus::desktop::window().is_visible()).await;
    tokio::time::sleep(Duration::from_millis(500)).await;
    let again = desk().sent.lock().unwrap().iter().skip(before).any(|s| s.title.starts_with(&title));
    all &= report("the_tray_notice_comes_once", !again, "");

    // One session's notifications, however the window was closed, shown and clicked: more would each ask Exchange
    // the same, and each tell the same new mail.
    let sessions = postaci_app::notices::open_sessions();
    all &= report("one_notice_session_runs", sessions == 1, &format!("{sessions}"));
    all
}
