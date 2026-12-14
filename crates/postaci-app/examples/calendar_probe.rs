//! Drives the calendar page in the real web view (WebKitGTK) on the demo mailbox: Ctrl+2, the grid scrolled to 07:30,
//! a block at its time, the "now" line, F6 through the panes, Esc, and "Takvimde göster" from an invitation in the
//! reading pane. Prints one line per check and exits with 0 when all pass. Needs a display (WSLg).
//! `cargo run -q -p postaci-app --example calendar_probe`

use dioxus::desktop::{Config, LogicalSize, WindowBuilder};
use dioxus::prelude::*;
use postaci_app::args::Args;
use postaci_app::mail::protocol;
use postaci_app::shell::{App, Startup};
use postaci_core::preferences::AppTheme;
use postaci_core::strings::{text, S};
use std::time::Duration;

fn main() {
    postaci_app::window::tune_web_view();
    let args = Args { demo: true, demo_language: Some("tr".into()), ..Args::default() };
    let mut preferences = postaci_app::session::settings_store(&args).load_preferences();
    preferences.language = "tr".into();
    preferences.theme = AppTheme::Light;
    // The columns as they come, whatever an earlier demo run kept.
    preferences.calendar_sidebar_width = 0;
    preferences.calendar_detail_pane_width = 0;
    postaci_app::session::apply_locale(&preferences.language);
    Startup::set(Startup { args, preferences, layout: postaci_app::window::button_layout() });
    let config = Config::new()
        .with_window(WindowBuilder::new().with_title("calendar probe").with_inner_size(LogicalSize::new(1440.0, 900.0)))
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
            std::process::exit(if ok { 0 } else { 1 });
        })
    });
    rsx! { App {} }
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

/// A key press on `target` (a CSS selector, else the focused element), as the page's handlers receive one.
async fn press(target: &str, key: &str, ctrl: bool) {
    let target = serde_json::to_string(target).unwrap();
    let key = serde_json::to_string(key).unwrap();
    js(&format!(
        "const t = ({target} && document.querySelector({target})) || document.activeElement || document.body;
         t.dispatchEvent(new KeyboardEvent('keydown', {{ key: {key}, code: {key}, ctrlKey: {ctrl}, bubbles: true, cancelable: true }}));
         return true;"
    ))
    .await;
    tokio::time::sleep(Duration::from_millis(250)).await;
}

/// The data-pane the focus is in.
async fn focused_pane() -> String {
    // Asked again when the answer is lost (no string at all) while the page is busy; reading is harmless.
    for _ in 0..20 {
        let pane = js("const p = document.activeElement && document.activeElement.closest('[data-pane]'); return p ? p.dataset.pane : '';").await;
        if let Some(pane) = pane.as_str() {
            return pane.to_owned();
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    String::new()
}

async fn run() -> bool {
    let mut all = true;
    // The shell, with the inbox loaded.
    all &= report("the_mail_page_opens", wait_js("return !!document.querySelector('.mail-page .it');", Duration::from_secs(15)).await, "");

    press(".rail-item", "2", true).await;
    all &= report("ctrl_2_opens_the_calendar", wait_js("return !!document.querySelector('.calendar-page .wg-body');", Duration::from_secs(10)).await, "");

    let morning = wait_js("const b = document.getElementById('wg-body'); return !!b && Math.abs(b.scrollTop - 360) <= 1;", Duration::from_secs(5)).await;
    let top = js("const b = document.getElementById('wg-body'); return b ? b.scrollTop : -1;").await;
    all &= report("the_grid_opens_at_half_past_seven", morning, &top.to_string());

    let subject = serde_json::to_string("Operasyon toplantısı").unwrap();
    let block = format!("[...document.querySelectorAll('.blk')].find(b => (b.getAttribute('aria-label') || '').startsWith({subject}))");
    let placed = wait_js(&format!("const b = {block}; return !!b && b.offsetTop === 432;"), Duration::from_secs(5)).await;
    let at = js(&format!("const b = {block}; return b ? b.offsetTop : -1;")).await;
    all &= report("a_block_sits_at_its_time", placed, &at.to_string());

    all &= report("the_now_line_is_on_today", js("return !!document.querySelector('.wg-col.today .now-line') && document.querySelectorAll('.now-line').length === 1;").await == serde_json::Value::Bool(true), "");

    // Week, Month, Week: the grid comes back where it was, not at midnight.
    js("document.querySelectorAll('.seg [role=radio]')[2].click(); return true;").await;
    let listed = wait_js("return !!document.querySelector('.al') && !document.getElementById('wg-body');", Duration::from_secs(5)).await;
    js("document.querySelectorAll('.seg [role=radio]')[1].click(); return true;").await;
    let back = wait_js("const b = document.getElementById('wg-body'); return !!b && Math.abs(b.scrollTop - 360) <= 1;", Duration::from_secs(5)).await;
    let now_top = js("const b = document.getElementById('wg-body'); return b ? b.scrollTop : -1;").await;
    all &= report("the_grid_keeps_its_place_after_the_month", listed && back, &format!("listed {listed}, top {now_top}"));

    // F6 from the small month: the agenda, the details, the navigation, and round to the month again.
    js(&format!("{block}.click(); return true;")).await;
    let opened = wait_js("return !!document.querySelector('.cal-detail .cd-subject');", Duration::from_secs(5)).await;
    js("document.querySelector('.mm-day.sel').focus(); return true;").await;
    let mut walk = vec![focused_pane().await];
    for _ in 0..4 {
        press("", "F6", false).await;
        walk.push(focused_pane().await);
    }
    all &= report("f6_walks_month_agenda_details", opened && walk == ["month", "agenda", "detail", "navigation", "month"], &walk.join(" → "));

    press(".ag-tools .btn", "Escape", false).await;
    all &= report("esc_closes_the_details", wait_js("return !document.querySelector('.cal-detail');", Duration::from_secs(3)).await, "");

    // The quick call links to its online meeting.
    let call = serde_json::to_string("Hızlı görüşme").unwrap();
    js(&format!("const b = [...document.querySelectorAll('.blk')].find(b => (b.getAttribute('aria-label') || '').startsWith({call})); if (b) b.click(); return !!b;")).await;
    let join = serde_json::to_string(text(S::Meeting_Join)).unwrap();
    all &= report("the_quick_call_offers_join", wait_js(&format!("return [...document.querySelectorAll('.cd-tools button')].some(b => b.textContent.includes({join}));"), Duration::from_secs(5)).await, "");

    // A recurring event asks first: this occurrence or the series; Cancel deletes nothing.
    let series = serde_json::to_string("Haftalık özet").unwrap();
    let series_block = format!("[...document.querySelectorAll('.blk')].find(b => (b.getAttribute('aria-label') || '').startsWith({series}))");
    // The click is repeated until its answer arrives: an eval answer can be lost while the page is busy.
    let found = wait_js(&format!("const b = {series_block}; if (b) b.click(); return !!b;"), Duration::from_secs(5)).await;
    let delete = serde_json::to_string(text(S::Calendar_DeleteOrCancel)).unwrap();
    wait_js(&format!("const d = [...document.querySelectorAll('.cd-tools button')].find(b => b.textContent.includes({delete})); if (d) d.click(); return !!d;"), Duration::from_secs(5)).await;
    let asked = wait_js("return !!document.getElementById('scope-title');", Duration::from_secs(3)).await;
    press(".dialog", "Escape", false).await;
    let kept = wait_js(&format!("return !document.getElementById('scope-title') && !!{series_block};"), Duration::from_secs(3)).await;
    all &= report("deleting_a_recurring_event_asks_the_scope", found && asked && kept, &format!("found {found}, asked {asked}"));
    press(".ag-tools .btn", "Escape", false).await;

    // From the invitation in the reading pane.
    press(".rail-item", "1", true).await;
    let message = serde_json::to_string("Müşteri ziyareti").unwrap();
    let invitation = serde_json::to_string("Müşteri hazırlığı").unwrap();
    let row = format!("[...document.querySelectorAll('.mail-page .it')].find(r => r.textContent.includes({message}))");
    let shown = wait_js(&format!("const r = {row}; if (r) r.click(); return !!r;"), Duration::from_secs(5)).await;
    let band = wait_js("return !!document.querySelector('.meeting-band');", Duration::from_secs(5)).await;
    let show = serde_json::to_string(text(S::Invite_ShowInCalendar)).unwrap();
    js(&format!("const l = [...document.querySelectorAll('.meeting-band .link')].find(l => l.textContent.includes({show})); if (l) l.click(); return !!l;")).await;
    let selected = wait_js(
        &format!("const b = document.querySelector('.calendar-page .blk.on, .calendar-page .al-row.on'); return !!b && (b.getAttribute('aria-label') || '').startsWith({invitation});"),
        Duration::from_secs(8),
    )
    .await;
    all &= report("show_in_calendar_selects_the_meeting", shown && band && selected, &format!("row {shown}, band {band}"));
    all
}
