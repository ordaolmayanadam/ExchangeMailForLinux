//! Drives the compose window in the real web view (WebKitGTK) on the demo mailbox: recipient pills from suggestions,
//! `;` and Backspace, the automatic-reply warning, typing and Ctrl+B in the editor, Ctrl+S, the question on closing,
//! and sending into Sent Items. Prints one line per check and exits with 0 when all pass. Needs a display (WSLg).
//! `cargo run -q -p postaci-app --example compose_probe` — `-- reply`: the quoted original reaches the editor;
//! `-- drop`: waits for files dragged in from another program and says what the page sees of them;
//! `-- window`: a second window of its own opens and runs (`compose::window::open`); `-- keys`: real key presses in
//! the writing area (typing, Ctrl+A, Ctrl+B, Ctrl+S, Ctrl+Enter) and the desktop's close button through `tools/xkeys.c`, on X11:
//! `GDK_BACKEND=x11 POSTACI_XKEYS=~/.cache/postaci-target/xkeys cargo run -q -p postaci-app --example compose_probe -- keys`.
//! The frame's document is out of the page's reach (its origin is opaque): its HTML is asked for as the bridge does.

use dioxus::desktop::{LogicalSize, WindowBuilder};
use dioxus::prelude::*;
use postaci_app::compose::window::ComposeApp;
use postaci_app::pages::Shared;
use postaci_core::clock::Clock;
use postaci_core::compose::view_model::{ComposeEvent, ComposeTarget, ComposeViewModel};
use postaci_core::mail::main::MainViewModel;
use postaci_core::session::MailSession;
use postaci_core::settings::AccountSettings;
use postaci_core::strings::{text, S};
use postaci_demo::{DemoMailbox, DemoOptions, DemoTransport, EWS_URL};
use std::sync::Arc;
use std::time::Duration;

fn main() {
    // A settings folder of its own: the user's settings and log are never touched.
    let home = std::env::temp_dir().join(format!("postaci-compose-probe-{}", std::process::id()));
    std::fs::create_dir_all(&home).expect("a settings folder for the probe");
    // SAFETY: before any other thread runs; every path the app uses is read from here on.
    unsafe { std::env::set_var("POSTACI_HOME", &home) };
    postaci_app::window::tune_web_view();
    let (language, culture) = postaci_app::session::interface_locale("", Some("tr_TR.UTF-8"), None);
    postaci_core::strings::set_language(language);
    postaci_core::format::set_culture(culture);
    // The compose window's own settings (closing through its question), on a model only made to read them.
    let config = if mode() == "window" {
        postaci_app::window::web_config()
            .with_window(WindowBuilder::new().with_title("compose probe").with_inner_size(LogicalSize::new(400.0, 300.0)))
            .with_menu(None)
    } else {
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let demo = DemoTransport::new(DemoMailbox::new(postaci_core::strings::language(), chrono::Local::now()));
        let session = MailSession::new(demo.client_with(&DemoOptions::default()), AccountSettings::default(), Default::default(), Clock::system());
        runtime.block_on(async { postaci_app::compose::window::config(&ComposeViewModel::new(Arc::new(session), ComposeTarget::New)) })
    };
    dioxus::LaunchBuilder::desktop().with_cfg(config).launch(Probe);
}

fn mode() -> String {
    std::env::args().nth(1).unwrap_or_default()
}

#[derive(Clone)]
struct Setup {
    compose: Shared<ComposeViewModel>,
    demo: DemoTransport,
}

impl PartialEq for Setup {
    fn eq(&self, other: &Self) -> bool {
        self.compose == other.compose
    }
}

/// The demo mailbox signed in, and a compose window's model: a new message, or a reply to an open message.
async fn setup() -> Setup {
    let demo = DemoTransport::new(DemoMailbox::new(postaci_core::strings::language(), chrono::Local::now()));
    let options = DemoOptions::default();
    let me = demo.mailbox().me.address.clone();
    let account = AccountSettings { email: me, ews_url: EWS_URL.into(), ..AccountSettings::default() };
    let session = Arc::new(MailSession::new(demo.client_with(&options), account, Default::default(), Clock::system()));
    let mail = MainViewModel::new(session.clone());
    mail.initialize().await;
    settle(&mail).await;
    let compose = if mode() == "reply" {
        let key = mail.state().read(|s| s.messages.get(1).map(|m| m.key()));
        mail.select_message(key.as_deref());
        settle(&mail).await;
        mail.reply().expect("an open message")
    } else {
        ComposeViewModel::new(session, ComposeTarget::New)
    };
    Setup { compose: Shared(Arc::new(compose)), demo }
}

async fn settle(mail: &MainViewModel) {
    for _ in 0..300 {
        tokio::time::sleep(Duration::from_millis(10)).await;
        if mail.state().read(|s| !s.is_loading_list && !s.is_loading_message) {
            tokio::time::sleep(Duration::from_millis(100)).await;
            return;
        }
    }
}

#[component]
fn Probe() -> Element {
    let setup = use_resource(setup);
    let ready = setup.read().clone();
    match ready {
        None => rsx! { "…" },
        Some(s) if mode() == "window" => rsx! { Opener { setup: s } },
        Some(s) => rsx! {
            ComposeApp { compose: s.compose.clone() }
            Driver { setup: s }
        },
    }
}

/// `-- window`: the real second window; the main window stays empty. The compose window asks Exchange for
/// MailTips once it runs, so the warning reaching the model shows it opened and its page started.
#[component]
fn Opener(setup: Setup) -> Element {
    use_hook(move || {
        let compose = setup.compose.0.as_ref().clone();
        let away = setup.demo.mailbox().auto_replies[0].0.clone();
        compose.set_to(&format!("{} <{}>", away.name, away.address));
        postaci_app::compose::window::open(compose.clone());
        spawn(async move {
            let mut ok = false;
            for _ in 0..100 {
                tokio::time::sleep(Duration::from_millis(100)).await;
                if compose.state().read(|s| !s.mail_tips.is_empty()) {
                    ok = true;
                    break;
                }
            }
            report("second_window_opens_and_runs", ok, "");
            let _ = std::fs::remove_dir_all(std::env::var("POSTACI_HOME").unwrap_or_default());
            std::process::exit(if ok { 0 } else { 1 });
        });
    });
    rsx! {}
}

/// Runs `code` in the page and returns what it returns.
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

fn report(name: &str, ok: bool, detail: &str) -> bool {
    println!("{name}: {}{}", if ok { "ok" } else { "FAIL" }, if detail.is_empty() { String::new() } else { format!(" ({detail})") });
    ok
}

/// `-- drop`: files dragged in by someone else (a file manager, or a drag source under a script): says when the drop area
/// comes and goes and which events the page sees, and passes when the files are attached.
async fn real_drop(setup: &Setup) -> bool {
    let compose = setup.compose.0.clone();
    js("window.seen = []; for (const n of ['dragenter', 'dragover', 'dragleave', 'drop']) window.addEventListener(n, e => { const l = n + ' ' + (e.target.className || e.target.tagName) + ' [' + Array.from(e.dataTransfer.types) + ']'; if (seen.last !== l) seen.push(Math.round(performance.now()) + ' ' + l + ' at ' + e.clientX + ',' + e.clientY); seen.last = l; }, true); window.addEventListener('message', e => { if (e.data && e.data.drag) seen.push(Math.round(performance.now()) + ' the frame says ' + e.data.drag); }); return true;").await;
    let (start, mut shown) = (std::time::Instant::now(), false);
    while start.elapsed() < Duration::from_secs(12) {
        let now = js("return document.querySelectorAll('.drop-overlay').length == 1;").await == serde_json::Value::Bool(true);
        if now != shown {
            shown = now;
            println!("  {:>5} ms: drop area {}", start.elapsed().as_millis(), if shown { "shown" } else { "gone" });
        }
        if compose.state().read(|s| !s.attachments.is_empty()) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    tokio::time::sleep(Duration::from_millis(500)).await;
    println!("  {}", js("return innerWidth + 'x' + innerHeight + '\\n  ' + seen.join('\\n  ');").await.as_str().unwrap_or_default());
    let names: Vec<String> = compose.state().read(|s| s.attachments.iter().map(|a| a.name.clone()).collect());
    let gone = js("return document.querySelectorAll('.drop-overlay').length == 0;").await == serde_json::Value::Bool(true);
    report("dropped_files_are_attached", !names.is_empty() && gone, &format!("{names:?}"))
}

/// `-- keys`: real key presses in the writing area through tools/xkeys.c.
async fn keys(setup: &Setup) -> bool {
    let mut all = true;
    let compose = setup.compose.0.clone();
    let demo = setup.demo.clone();
    let colleague = demo.mailbox().people[0].clone();
    compose.set_to(&format!("{} <{}>", colleague.name, colleague.address));
    compose.set_subject("Plan");
    tokio::time::sleep(Duration::from_millis(300)).await;
    let title = compose.state().read(|s| s.window_title());
    let xkeys = std::env::var("POSTACI_XKEYS").unwrap_or_else(|_| "xkeys".into());
    let press = |args: &[&str]| {
        let status = std::process::Command::new(&xkeys).arg(&title).args(args).status();
        status.map(|s| s.success()).unwrap_or(false)
    };
    // The caret in the writing area, as a click there would put it.
    js("const f = document.getElementById('compose-editor'); f.focus(); f.contentWindow.postMessage({ cmd: 'focus_start' }, '*'); return true;").await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    let pressed = press(&["type", "merhaba dunya", "key", "ctrl+a", "key", "ctrl+b"]);
    tokio::time::sleep(Duration::from_millis(400)).await;
    let html = frame_html().await;
    all &= report("typing_ctrl_a_ctrl_b", pressed && html.contains("merhaba dunya") && (html.contains("<b>") || html.contains("bold")), &html);

    // The desktop's close button with something typed: the window stays, shown, and asks.
    let closed = press(&["close", "now"]);
    let title_text = serde_json::to_string(text(S::Compose_DiscardTitle)).unwrap();
    let asked = wait_js(&format!("const t = document.getElementById('choice-title'); return !!t && t.textContent === {title_text} && document.visibilityState === 'visible';"), Duration::from_secs(3)).await;
    all &= report("desktop_close_asks_and_stays_shown", closed && asked, &format!("{}", js("return document.visibilityState;").await));
    js("const b = document.querySelectorAll('.dialog-buttons button'); b[b.length - 1].click(); return true;").await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    js("const f = document.getElementById('compose-editor'); f.focus(); f.contentWindow.postMessage({ cmd: 'focus_start' }, '*'); return true;").await;
    tokio::time::sleep(Duration::from_millis(200)).await;

    let drafts = || demo.mailbox().messages.iter().filter(|m| m.folder_id == "drafts").count();
    let before = drafts();
    press(&["key", "End", "key", "ctrl+s"]);
    let saved = wait_js("return !!document.querySelector('.compose-info');", Duration::from_secs(5)).await;
    all &= report("ctrl_s_in_the_editor_saves", saved && drafts() == before + 1, "");

    let sent_before = demo.mailbox().messages.iter().filter(|m| m.folder_id == "sentitems").count();
    let mut events = compose.events();
    press(&["key", "ctrl+Return"]);
    let sent = tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            match events.recv().await {
                Ok(ComposeEvent::Sent) => return true,
                Ok(_) => {}
                Err(_) => return false,
            }
        }
    })
    .await
    .unwrap_or(false);
    let in_sent = demo.mailbox().messages.iter().filter(|m| m.folder_id == "sentitems").count() == sent_before + 1;
    all &= report("ctrl_enter_in_the_editor_sends", sent && in_sent, "");
    all
}

/// Sets the To field's text as typing does.
fn type_to(value: &str) -> String {
    format!(
        "const i = document.getElementById('recipients-to'); i.focus(); i.value = {}; \
         i.dispatchEvent(new Event('input', {{ bubbles: true }})); return true;",
        serde_json::to_string(value).unwrap()
    )
}

fn key_to(key: &str) -> String {
    format!(
        "document.getElementById('recipients-to').dispatchEvent(new KeyboardEvent('keydown', {{ key: '{key}', bubbles: true, cancelable: true }})); return true;"
    )
}

const PILLS: &str = "return document.querySelectorAll('.compose-fields .rbox:first-child .rcp').length;";
/// Asks the frame for its HTML as the bridge does (`get_html` → `html`); null when it does not answer.
const FRAME_HTML: &str = "return await new Promise((done) => { \
    const f = document.getElementById('compose-editor'); \
    const h = (e) => { if (e.source === f.contentWindow && e.data && e.data.kind === 'html') { window.removeEventListener('message', h); done(e.data.html); } }; \
    window.addEventListener('message', h); f.contentWindow.postMessage({ cmd: 'get_html' }, '*'); setTimeout(() => done(null), 2000); });";

/// The frame says it is ready (it answers `hello` as it does the bridge).
const FRAME_READY: &str = "return await new Promise((done) => { \
    const f = document.getElementById('compose-editor'); if (!f || !f.contentWindow) return done(false); \
    const h = (e) => { if (e.source === f.contentWindow && e.data && e.data.kind === 'ready') { window.removeEventListener('message', h); done(true); } }; \
    window.addEventListener('message', h); f.contentWindow.postMessage({ cmd: 'hello' }, '*'); setTimeout(() => done(false), 500); });";

async fn frame_html() -> String {
    js(FRAME_HTML).await.as_str().unwrap_or_default().to_owned()
}

/// Clicks the toolbar button labelled `label`.
async fn tool(label: &str) {
    js(&format!("document.querySelector('.tool[aria-label=' + JSON.stringify({}) + ']').click(); return true;", serde_json::to_string(label).unwrap())).await;
    tokio::time::sleep(Duration::from_millis(250)).await;
}

fn count(v: serde_json::Value) -> i64 {
    v.as_i64().unwrap_or(-1)
}

#[component]
fn Driver(setup: Setup) -> Element {
    use_future(move || {
        let setup = setup.clone();
        async move {
            let ok = run(setup).await;
            let _ = std::fs::remove_dir_all(std::env::var("POSTACI_HOME").unwrap_or_default());
            std::process::exit(if ok { 0 } else { 1 });
        }
    });
    rsx! {}
}

async fn run(setup: Setup) -> bool {
    let mut all = true;
    let compose = setup.compose.0.clone();
    let demo = setup.demo.clone();

    let editable = wait_js(FRAME_READY, Duration::from_secs(10)).await;
    all &= report("editor_loads", editable, "");
    tokio::time::sleep(Duration::from_secs(1)).await;
    all &= report("no_error_bar", count(js("return document.querySelectorAll('.compose-error').length;").await) == 0, "");

    if mode() == "reply" {
        let subject = compose.state().read(|s| s.original_summary.clone());
        let mut quoted = false;
        for _ in 0..50 {
            if frame_html().await.len() > 200 && count(js("return document.querySelectorAll('.original-line').length;").await) == 0 {
                quoted = true;
                break;
            }
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
        all &= report("reply_quote_reaches_the_editor", quoted, &format!("{} chars of summary", subject.chars().count()));
        tokio::time::sleep(Duration::from_millis(300)).await;
        js("const f = document.getElementById('compose-editor'); f.focus(); f.contentWindow.postMessage({ cmd: 'exec', name: 'insertText', value: 'tesekkurler' }, '*'); return true;").await;
        tokio::time::sleep(Duration::from_millis(300)).await;
        let html = frame_html().await;
        all &= report("the_reply_takes_typing_at_the_start_once_the_quote_is_in", html.find("tesekkurler").is_some_and(|at| at < 40), "");
        return all;
    }
    if mode() == "keys" {
        return all & keys(&setup).await;
    }
    if mode() == "drop" {
        return all & real_drop(&setup).await;
    }

    // The attachment area is there before there is a file: it says where files go.
    all &= report("a_new_message_has_the_attachment_area", count(js("return document.querySelectorAll('.compose-atts').length;").await) == 1, "");

    // Files dragged over the window, as WebKitGTK tells of them: `text/uri-list`, and nothing more while the pointer
    // rests. The drop area stays until they leave; a text drag brings none.
    let drag = |event: &str, kind: &str| {
        format!("const d = new DataTransfer(); d.setData('{kind}', 'file:///tmp/a.txt'); document.querySelector('.compose-bar').dispatchEvent(new DragEvent('{event}', {{ bubbles: true, cancelable: true, dataTransfer: d }})); return true;")
    };
    const AREA: &str = "return document.querySelectorAll('.drop-overlay').length == 1;";
    js(&drag("dragenter", "text/plain")).await;
    js(&drag("dragover", "text/plain")).await;
    let for_text = wait_js(AREA, Duration::from_millis(400)).await;
    js(&drag("dragleave", "text/plain")).await;
    all &= report("a_text_drag_brings_no_drop_area", !for_text, "");
    tokio::time::sleep(Duration::from_millis(500)).await;
    js(&drag("dragenter", "text/uri-list")).await;
    js(&drag("dragover", "text/uri-list")).await;
    let shown = wait_js(AREA, Duration::from_secs(2)).await;
    tokio::time::sleep(Duration::from_millis(1000)).await;
    let stays = js(AREA).await == serde_json::Value::Bool(true);
    all &= report("drop_area_stays_while_the_pointer_rests", shown && stays, if shown { "" } else { "never shown" });
    js(&drag("dragleave", "text/uri-list")).await;
    let gone = shown && wait_js("return document.querySelectorAll('.drop-overlay').length == 0;", Duration::from_secs(3)).await;
    all &= report("drop_area_goes_when_the_drag_does", gone, "");

    // While the quoted original is on its way the text takes no typing: the original replaces it when it comes.
    let typing = |word: &str| format!("const f = document.getElementById('compose-editor'); f.focus(); f.contentWindow.postMessage({{ cmd: 'focus_start' }}, '*'); f.contentWindow.postMessage({{ cmd: 'exec', name: 'insertText', value: '{word}' }}, '*'); return true;");
    compose.state().update(|s| s.is_loading_original = true);
    tokio::time::sleep(Duration::from_millis(300)).await;
    js(&typing("yazilmaz")).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    let held = !frame_html().await.contains("yazilmaz");
    compose.state().update(|s| s.is_loading_original = false);
    tokio::time::sleep(Duration::from_millis(300)).await;
    js(&typing("yazilir")).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    let back = frame_html().await.contains("yazilir");
    all &= report("the_text_waits_for_the_original", held && back, &format!("held {held}, back {back}"));
    js("document.getElementById('compose-editor').contentWindow.postMessage({ cmd: 'set_html', html: '' }, '*'); return true;").await;

    // Suggestions: two letters of a colleague's name, ↓ and Enter.
    let name = demo.mailbox().people[0].name.clone();
    let start: String = name.chars().take(3).collect();
    js(&type_to(&start)).await;
    let listed = wait_js("return document.querySelectorAll('#suggestions-to [role=option]').length > 0;", Duration::from_secs(3)).await;
    all &= report("suggestions_come", listed, "");
    js(&key_to("ArrowDown")).await;
    js(&key_to("Enter")).await;
    tokio::time::sleep(Duration::from_millis(400)).await;
    all &= report("enter_makes_a_pill", count(js(PILLS).await) == 1, "");
    let off = js("const mid = (s) => { const r = document.querySelector('.compose-fields .rcp' + s).getBoundingClientRect(); return r.top + r.height / 2; }; return Math.abs(mid('') - mid(' .rcp-name'));").await;
    all &= report("a_pills_name_is_in_its_middle", off.as_f64().is_some_and(|d| d <= 1.0), &format!("{off} px off"));

    js(&type_to("deneme@ornek.example;")).await;
    tokio::time::sleep(Duration::from_millis(400)).await;
    let typed_left = js("return document.getElementById('recipients-to').value;").await;
    all &= report("semicolon_makes_a_pill", count(js(PILLS).await) == 2 && typed_left == "", &format!("{typed_left}"));

    js(&type_to("")).await;
    js(&key_to("Backspace")).await;
    tokio::time::sleep(Duration::from_millis(400)).await;
    all &= report("backspace_removes_the_last_pill", count(js(PILLS).await) == 1, "");

    // Someone away: their pill takes the warning colors and the MailTips bar shows.
    let away = demo.mailbox().auto_replies[0].0.address.clone();
    js(&type_to(&format!("{away};"))).await;
    let warned = wait_js(
        "return !!document.querySelector('.compose-fields .rcp.warn') && !!document.querySelector('.compose-tips');",
        Duration::from_secs(4),
    )
    .await;
    all &= report("auto_reply_warns", warned, "");

    // The toolbar: a bulleted list, a link typed in its dialog, an emoji from the box, then a color on all of it.
    tool(text(S::Editor_BulletList)).await;
    tool(text(S::Editor_InsertLink)).await;
    js("const i = document.querySelector('.link-field input'); i.value = 'https://ornek.example/plan'; i.dispatchEvent(new Event('input', { bubbles: true })); return true;").await;
    tokio::time::sleep(Duration::from_millis(150)).await;
    js("document.querySelector('.dialog-buttons .btn.accent').click(); return true;").await;
    tokio::time::sleep(Duration::from_millis(250)).await;
    tool(text(S::Editor_Emoji)).await;
    // Read first, then click: an eval answer can be lost while the page is busy, and reading again is harmless.
    let mut emoji = serde_json::Value::Null;
    for _ in 0..20 {
        emoji = js("const b = document.querySelector('.emoji-grid button'); return b ? b.textContent : null;").await;
        if emoji.is_string() { break; }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    js("document.querySelector('.emoji-grid button').click(); return true;").await;
    tokio::time::sleep(Duration::from_millis(400)).await;
    // A color goes on selected text (on a bare caret it waits for the next typed letter).
    js("document.getElementById('compose-editor').contentWindow.postMessage({ cmd: 'exec', name: 'selectAll', value: null }, '*'); return true;").await;
    tokio::time::sleep(Duration::from_millis(150)).await;
    tool(text(S::Editor_TextColor)).await;
    js("document.querySelectorAll('.swatch')[1].click(); return true;").await;
    tokio::time::sleep(Duration::from_millis(250)).await;
    let html = frame_html().await;
    let emoji = emoji.as_str().unwrap_or("?");
    all &= report("toolbar_list_color_link_emoji",
        html.contains("<ul") && (html.contains("color") || html.contains("<font")) && html.contains("href=\"https://ornek.example/plan\"") && html.contains(emoji),
        &html);

    // Typing in the middle of the subject stays there, slowly and faster than the page is drawn again.
    for (name, pause) in [("slow_typing_in_the_middle_of_the_subject_stays_there", 150), ("fast_typing_in_the_middle_of_the_subject_stays_there", 0)] {
        js("const s = document.getElementById('compose-subject'); s.focus(); s.select(); document.execCommand('insertText', false, 'plan toplantisi'); return true;").await;
        tokio::time::sleep(Duration::from_millis(300)).await;
        let typed = js(&format!(
            "const s = document.getElementById('compose-subject'); s.setSelectionRange(5, 5); const at = [];
             for (const c of 'haftalik ') {{ document.execCommand('insertText', false, c); await new Promise(r => setTimeout(r, {pause})); at.push(s.selectionStart); }}
             await new Promise(r => setTimeout(r, 300)); return s.value + ' | ' + s.selectionStart + ' | ' + at.join(',');"
        ))
        .await;
        let typed = typed.as_str().unwrap_or_default().to_owned();
        let kept = compose.state().read(|s| s.subject.clone());
        all &= report(name, typed.starts_with("plan haftalik toplantisi | 14 |") && kept == "plan haftalik toplantisi", &format!("{typed}; model: {kept}"));
    }

    // A subject that does not come from the box still reaches it.
    compose.set_subject("Taslaktan gelen konu");
    let shown = wait_js("return document.getElementById('compose-subject').value === 'Taslaktan gelen konu';", Duration::from_secs(3)).await;
    all &= report("a_subject_from_elsewhere_fills_the_box", shown, "");

    // Ctrl+S: saved, and said so.
    let drafts = |demo: &DemoTransport| demo.mailbox().messages.iter().filter(|m| m.folder_id == "drafts").count();
    let drafts_before = drafts(&demo);
    js("document.getElementById('compose-subject').dispatchEvent(new KeyboardEvent('keydown', { key: 's', ctrlKey: true, bubbles: true, cancelable: true })); return true;").await;
    let saved_prefix = text(S::Compose_DraftSavedAt).split("{0}").next().unwrap_or_default().trim().to_owned();
    let said = wait_js(
        &format!("const i = document.querySelector('.compose-info'); return !!i && i.textContent.includes({});", serde_json::to_string(&saved_prefix).unwrap()),
        Duration::from_secs(5),
    )
    .await;
    all &= report("ctrl_s_saves_a_draft", said && drafts(&demo) == drafts_before + 1, "");

    // Closing with a change asks; Cancel keeps writing.
    js("const s = document.getElementById('compose-subject'); s.value = 'Haftalık plan'; s.dispatchEvent(new Event('input', { bubbles: true })); return true;").await;
    tokio::time::sleep(Duration::from_millis(200)).await;
    js("document.querySelector('.wc.x').click(); return true;").await;
    let title = serde_json::to_string(text(S::Compose_DiscardTitle)).unwrap();
    let asked = wait_js(&format!("const t = document.getElementById('choice-title'); return !!t && t.textContent === {title};"), Duration::from_secs(3)).await;
    all &= report("closing_asks", asked, "");
    js("const b = document.querySelectorAll('.dialog-buttons button'); b[b.length - 1].click(); return true;").await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    all &= report("cancel_keeps_writing", count(js("return document.querySelectorAll('.dialog').length;").await) == 0, "");

    // Send: the message lands in Sent Items and the window closes (here, the probe ends first).
    let sent_before = demo.mailbox().messages.iter().filter(|m| m.folder_id == "sentitems").count();
    let mut events = compose.events();
    js("document.querySelector('.compose-bar .btn.accent').click(); return true;").await;
    let sent = tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            match events.recv().await {
                Ok(ComposeEvent::Sent) => return true,
                Ok(_) => {}
                Err(_) => return false,
            }
        }
    })
    .await
    .unwrap_or(false);
    let in_sent = demo.mailbox().messages.iter().filter(|m| m.folder_id == "sentitems").count() == sent_before + 1;
    all &= report("send_lands_in_sent_items", sent && in_sent, "");
    all
}
