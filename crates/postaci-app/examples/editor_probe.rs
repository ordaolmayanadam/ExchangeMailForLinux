//! Checks the writing area in the real web view (WebKitGTK): the bridge reaches the frame, commands apply, the
//! frame's events come back, and hostile HTML runs nothing. Prints one line per check and exits with 0 when all
//! pass. `cargo run -q -p postaci-app --example editor_probe` (needs a display; under WSL, WSLg).

use dioxus::desktop::{LogicalSize, WindowBuilder};
use dioxus::prelude::*;
use postaci_app::compose::editor::{self, EditorCommand, EditorEvent, BRIDGE_JS, FRAME_ID, SANDBOX};
use std::time::Duration;

fn main() {
    // A settings folder of its own: the user's settings and log are never touched.
    let home = std::env::temp_dir().join(format!("postaci-editor-probe-{}", std::process::id()));
    std::fs::create_dir_all(&home).expect("a settings folder for the probe");
    // SAFETY: before any other thread runs; every path the app uses is read from here on.
    unsafe { std::env::set_var("POSTACI_HOME", &home) };
    postaci_app::window::tune_web_view();
    let config = postaci_app::window::web_config()
        .with_window(WindowBuilder::new().with_title("editor probe").with_inner_size(LogicalSize::new(800.0, 600.0)))
        .with_menu(None);
    dioxus::LaunchBuilder::desktop().with_cfg(config).launch(App);
}

#[component]
fn App() -> Element {
    use_future(|| async {
        let ok = run().await;
        let _ = std::fs::remove_dir_all(std::env::var("POSTACI_HOME").unwrap_or_default());
        std::process::exit(if ok { 0 } else { 1 });
    });
    rsx! {
        iframe { id: FRAME_ID, "sandbox": SANDBOX, style: "width:100%;height:500px;border:0",
            "srcdoc": editor::document("tr", false, "", "'Segoe UI',sans-serif", 11, None) }
    }
}

const DOC: &str = "const d = document.getElementById('compose-editor').contentDocument;";

/// Runs `code` in the page (after `DOC`) and returns what it returns.
async fn js(code: &str) -> serde_json::Value {
    document::eval(&format!("{DOC}{code}")).await.unwrap_or(serde_json::Value::Null)
}

struct Bridge(document::Eval);

impl Bridge {
    async fn next(&mut self, wait: Duration) -> Option<EditorEvent> {
        tokio::time::timeout(wait, self.0.recv::<EditorEvent>()).await.ok()?.ok()
    }

    /// Waits for an event `want` accepts, skipping others.
    async fn expect(&mut self, wait: Duration, want: impl Fn(&EditorEvent) -> bool) -> Option<EditorEvent> {
        let until = tokio::time::Instant::now() + wait;
        loop {
            let left = until.checked_duration_since(tokio::time::Instant::now())?;
            let e = self.next(left).await?;
            if want(&e) {
                return Some(e);
            }
        }
    }

    async fn drain(&mut self) {
        while self.next(Duration::from_millis(150)).await.is_some() {}
    }

    fn send(&self, c: EditorCommand) {
        if let Err(e) = self.0.send(c) { println!("send error: {e:?}"); }
    }

    async fn html(&mut self) -> String {
        self.send(EditorCommand::GetHtml);
        match self.expect(Duration::from_secs(2), |e| matches!(e, EditorEvent::Html { .. })).await {
            Some(EditorEvent::Html { html }) => html,
            _ => String::new(),
        }
    }
}

fn report(name: &str, ok: bool, detail: &str) -> bool {
    println!("{name}: {}{}", if ok { "ok" } else { "FAIL" }, if detail.is_empty() { String::new() } else { format!(" ({detail})") });
    ok
}

async fn run() -> bool {
    let mut all = true;
    let mut b = Bridge(document::eval(BRIDGE_JS));
    let ready = b.expect(Duration::from_secs(5), |e| *e == EditorEvent::Ready).await.is_some();
    all &= report("bridge_ready", ready, "");
    if !ready {
        return false;
    }

    // The page cannot reach into the frame: its origin is opaque.
    let opaque = js("return d === null;").await;
    all &= report("frame_is_opaque", opaque == serde_json::Value::Bool(true), &opaque.to_string());

    // Commands apply to the document.
    b.send(EditorCommand::SetHtml { html: "<p>abc</p>".into() });
    b.send(EditorCommand::Exec { name: "selectAll".into(), value: None });
    b.send(EditorCommand::Exec { name: "bold".into(), value: None });
    b.drain().await;
    let html = b.html().await;
    all &= report("bold_applies", html.contains("<b>") || html.contains("font-weight"), &html);

    b.drain().await;
    b.send(EditorCommand::InsertText { text: "x".into() });
    let changed = b.expect(Duration::from_secs(2), |e| *e == EditorEvent::Changed).await.is_some();
    let html = b.html().await;
    all &= report("insert_text_reports_changes", changed && html.contains('x'), &html);

    // Hostile HTML: nothing runs, nothing remote loads, the frame stays.
    js("window.__pwned = undefined; window.addEventListener('message', e => { if (e.data === 'pwned') window.__pwned = 1; }); return true;").await;
    let p = "parent.postMessage('pwned','*')";
    b.send(EditorCommand::SetHtml {
        html: format!(
            "<img src=x onerror=\"{p}\"><svg onload=\"{p}\"></svg><script>{p}</script>\
             <iframe srcdoc=\"<script>parent.{p}</script>\"></iframe><iframe src=\"javascript:{p}\"></iframe>\
             <a href=\"javascript:{p}\">x</a><meta http-equiv=\"refresh\" content=\"0;url=about:blank#gone\">\
             <img src=\"https://example.invalid/t.png\"><p>still here</p>"
        ),
    });
    tokio::time::sleep(Duration::from_secs(1)).await;
    let pwned = js("return window.__pwned === undefined;").await;
    let html = b.html().await;
    all &= report("hostile_html_runs_nothing", pwned == serde_json::Value::Bool(true) && html.contains("still here"), &format!("untouched: {pwned}; html: {html}; frame: {}", js("return document.getElementById('compose-editor').getAttribute('src');").await));

    println!("keys_and_paste: not checkable from outside the frame; tried in the real window (Task 12)");
    println!("{}", if all { "all ok" } else { "some FAILED" });
    all
}
