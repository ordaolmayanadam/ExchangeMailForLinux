//! Drives the calendar page in the real web view (WebKitGTK) on the demo mailbox: Ctrl+2, the grid scrolled to 07:30,
//! a block at its time, the "now" line, F6 through the panes, Esc, and "Takvimde göster" from an invitation in the
//! reading pane. Prints one line per check and exits with 0 when all pass. Needs a display (WSLg).
//! `cargo run -q -p postaci-app --example calendar_probe`

use dioxus::desktop::{LogicalSize, WindowBuilder};
use dioxus::prelude::*;
use postaci_app::args::Args;
use postaci_app::mail::protocol;
use postaci_app::shell::{App, Startup};
use postaci_core::preferences::AppTheme;
use postaci_core::strings::{text, S};
use std::time::Duration;

fn main() {
    // A settings folder of its own: the user's settings and log are never touched.
    let home = std::env::temp_dir().join(format!("postaci-calendar-probe-{}", std::process::id()));
    std::fs::create_dir_all(&home).expect("a settings folder for the probe");
    // SAFETY: before any other thread runs; every path the app uses is read from here on.
    unsafe { std::env::set_var("POSTACI_HOME", &home) };
    postaci_app::window::tune_web_view();
    // A server that takes a moment to answer, as a real one does: writes must not hang on the block that started them.
    let args = Args { demo: true, demo_language: Some("tr".into()), demo_latency: Duration::from_millis(120), ..Args::default() };
    let mut preferences = postaci_app::session::settings_store(&args).load_preferences();
    preferences.language = "tr".into();
    preferences.theme = AppTheme::Light;
    // The columns as they come, whatever an earlier demo run kept.
    preferences.calendar_sidebar_width = 0;
    preferences.calendar_detail_pane_width = 0;
    postaci_app::session::apply_locale(&preferences.language);
    Startup::set(Startup::new(args, preferences, postaci_app::window::button_layout()));
    let config = postaci_app::window::web_config()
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
            let _ = std::fs::remove_dir_all(std::env::var("POSTACI_HOME").unwrap_or_default());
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
    let found = js(&format!("const b = [...document.querySelectorAll('.blk')].find(b => (b.getAttribute('aria-label') || '').startsWith({call})); if (b) b.click(); return !!b;")).await;
    let join = serde_json::to_string(text(S::Meeting_Join)).unwrap();
    let offered = wait_js(&format!("return [...document.querySelectorAll('.cd-tools button')].some(b => b.textContent.includes({join}));"), Duration::from_secs(5)).await;
    let shown = js("const d = document.querySelector('.cal-detail'); return d ? [...d.querySelectorAll('.cd-subject, .cd-tools button')].map(e => e.textContent.trim()).join(' | ') : 'no details';").await;
    all &= report("the_quick_call_offers_join", offered, &format!("found {found}, {shown}"));

    // A recurring event asks first: this occurrence or the series; Cancel deletes nothing.
    let series = serde_json::to_string("Haftalık özet").unwrap();
    let series_block = format!("[...document.querySelectorAll('.blk')].find(b => (b.getAttribute('aria-label') || '').startsWith({series}))");
    // The click is repeated until its answer arrives: an eval answer can be lost while the page is busy.
    let found = wait_js(&format!("const b = {series_block}; if (b) b.click(); return !!b;"), Duration::from_secs(5)).await;
    // Its own details first: a button of the event shown before must not be the one pressed.
    wait_js("const s = document.querySelector('.cal-detail .cd-subject'); return !!s && s.textContent === 'Haftalık özet' && ![...document.querySelectorAll('.cd-tools button')].some(b => b.disabled);", Duration::from_secs(5)).await;
    let delete = serde_json::to_string(text(S::Calendar_DeleteOrCancel)).unwrap();
    wait_js(&format!("const d = [...document.querySelectorAll('.cd-tools button')].find(b => b.textContent.includes({delete})); if (d) d.click(); return !!d;"), Duration::from_secs(5)).await;
    let asked = wait_js("return !!document.getElementById('scope-title');", Duration::from_secs(5)).await;
    press(".dialog", "Escape", false).await;
    let kept = wait_js(&format!("return !document.getElementById('scope-title') && !!{series_block};"), Duration::from_secs(3)).await;
    all &= report("deleting_a_recurring_event_asks_the_scope", found && asked && kept, &format!("found {found}, asked {asked}"));
    press(".ag-tools .btn", "Escape", false).await;

    all &= writing(series_block.as_str()).await;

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

/// The block whose name starts with `subject`, as a JS expression.
fn block_of(subject: &str) -> String {
    let subject = serde_json::to_string(subject).unwrap();
    format!("[...document.querySelectorAll('.blk')].find(b => (b.getAttribute('aria-label') || '').startsWith({subject}))")
}

/// Clicks the button under `scope` whose text has `label`, asking again until the click is answered.
async fn click_button(scope: &str, label: &str) -> bool {
    let (scope, label) = (serde_json::to_string(scope).unwrap(), serde_json::to_string(label).unwrap());
    wait_js(
        &format!("const b = [...document.querySelectorAll({scope} + ' button')].find(b => !b.disabled && b.textContent.includes({label})); if (b) b.click(); return !!b;"),
        Duration::from_secs(5),
    )
    .await
}

/// Types `value` into the field as the page's handlers see typing.
async fn type_into(selector: &str, value: &str) {
    let (selector, value) = (serde_json::to_string(selector).unwrap(), serde_json::to_string(value).unwrap());
    js(&format!("const i = document.querySelector({selector}); if (i) {{ i.focus(); i.value = {value}; i.dispatchEvent(new Event('input', {{ bubbles: true }})); }} return !!i;")).await;
    tokio::time::sleep(Duration::from_millis(250)).await;
}

/// Picks `value` in the n-th time list of the dialog.
async fn choose_time(n: usize, value: &str) {
    let value = serde_json::to_string(value).unwrap();
    js(&format!("const s = document.querySelectorAll('#appt .appt-times .timeselect')[{n}]; if (s) {{ s.value = {value}; s.dispatchEvent(new Event('change', {{ bubbles: true }})); }} return !!s;")).await;
    tokio::time::sleep(Duration::from_millis(250)).await;
}

/// The top of the block, or -1.
async fn top_of(block: &str) -> i64 {
    js(&format!("const b = {block}; return b ? b.offsetTop : -1;")).await.as_i64().unwrap_or(-1)
}

/// Drags the block by `dy` pixels with pointer events, as a mouse does: press, two moves, release.
async fn drag(block: &str, dy: f64) {
    drag_by(block, "0", dy).await;
}

/// Drags the block `dx` (a JS expression, read at the press) across and `dy` down.
async fn drag_by(block: &str, dx: &str, dy: f64) {
    drag_ending(block, dx, dy, None).await;
}

/// [`drag_by`], ended by `end` instead of the release: "pointercancel", or "blur" (the window lost the focus).
async fn drag_ending(block: &str, dx: &str, dy: f64, end: Option<&str>) {
    js(&format!(
        "const b = {block}; if (!b) return false; const r = b.getBoundingClientRect(); window.__drag = {{ x: r.left + r.width / 2, y: r.top + 8, dx: ({dx}) }};
         b.dispatchEvent(new PointerEvent('pointerdown', {{ pointerId: 1, pointerType: 'mouse', isPrimary: true, button: 0, buttons: 1, clientX: __drag.x, clientY: __drag.y, bubbles: true, cancelable: true }}));
         return true;"
    ))
    .await;
    tokio::time::sleep(Duration::from_millis(200)).await;
    for (part, step) in [(0.5, dy / 2.0), (1.0, dy)] {
        js(&format!(
            "const b = {block}; if (b) b.dispatchEvent(new PointerEvent('pointermove', {{ pointerId: 1, pointerType: 'mouse', isPrimary: true, button: -1, buttons: 1, clientX: __drag.x + __drag.dx * {part}, clientY: __drag.y + {step}, bubbles: true }})); return true;"
        ))
        .await;
        tokio::time::sleep(Duration::from_millis(150)).await;
    }
    match end {
        Some("blur") => js(&format!("const b = {block}; if (b) b.dispatchEvent(new FocusEvent('blur')); return true;")).await,
        Some(event) => js(&format!("const b = {block}; if (b) b.dispatchEvent(new PointerEvent('{event}', {{ pointerId: 1, pointerType: 'mouse', isPrimary: true, bubbles: true }})); return true;")).await,
        None => js(&format!(
            "const b = {block}; if (b) {{ b.dispatchEvent(new PointerEvent('pointerup', {{ pointerId: 1, pointerType: 'mouse', isPrimary: true, button: 0, buttons: 0, clientX: __drag.x + __drag.dx, clientY: __drag.y + {dy}, bubbles: true }})); b.click(); }} return true;"
        ))
        .await,
    };
    tokio::time::sleep(Duration::from_millis(200)).await;
}

/// Creating, editing, the series, the availability, dragging and the double click; the event it made is deleted at
/// the end.
async fn writing(series_block: &str) -> bool {
    let mut all = true;
    let dialog_gone = "return !document.getElementById('appt');";

    // Ctrl+N: the new event, the focus on its subject.
    press(".ag-tools .btn", "n", true).await;
    let title = serde_json::to_string(text(S::Calendar_NewEvent)).unwrap();
    let opened = wait_js(&format!("const t = document.getElementById('appt-title'); return !!t && t.textContent === {title};"), Duration::from_secs(5)).await;
    let focused = wait_js("return !!document.activeElement && document.activeElement.id === 'appt-subject';", Duration::from_secs(3)).await;
    all &= report("ctrl_n_opens_a_new_event", opened && focused, &format!("opened {opened}, focused {focused}"));

    // At 10:00 on the day it suggests, whatever the time of the run.
    type_into("#appt-subject", "Sınama etkinliği").await;
    choose_time(0, "10:00").await;
    choose_time(1, "11:00").await;
    click_button("#appt .dialog-buttons", text(S::Common_Save)).await;
    let made = block_of("Sınama etkinliği");
    let shown = wait_js(&format!("return !document.getElementById('appt') && !!{made};"), Duration::from_secs(8)).await;
    all &= report("a_new_event_shows_in_the_grid", shown, "");

    // Edit: the subject changes.
    js(&format!("const b = {made}; if (b) b.click(); return !!b;")).await;
    wait_js("const s = document.querySelector('.cal-detail .cd-subject'); return !!s && s.textContent === 'Sınama etkinliği' && ![...document.querySelectorAll('.cd-tools button')].some(b => b.disabled);", Duration::from_secs(5)).await;
    let edit = click_button(".cd-tools", text(S::Common_Edit)).await;
    let editing = wait_js("return !!document.getElementById('appt-title');", Duration::from_secs(5)).await;
    type_into("#appt-subject", "Sınama etkinliği 2").await;
    click_button("#appt .dialog-buttons", text(S::Common_Save)).await;
    let renamed = block_of("Sınama etkinliği 2");
    let changed = wait_js(&format!("return !document.getElementById('appt') && !!{renamed};"), Duration::from_secs(8)).await;
    all &= report("edit_changes_the_event", edit && editing && changed, &format!("edit {edit}, editing {editing}"));

    // The series: asked first; the series' editor has its dates locked.
    let found = wait_js(&format!("const b = {series_block}; if (b) b.click(); return !!b;"), Duration::from_secs(5)).await;
    // Its own details first: a button of the event shown before must not be the one pressed.
    wait_js("const s = document.querySelector('.cal-detail .cd-subject'); return !!s && s.textContent === 'Haftalık özet' && ![...document.querySelectorAll('.cd-tools button')].some(b => b.disabled);", Duration::from_secs(5)).await;
    wait_js("return !!document.querySelector('.cal-detail .cd-subject');", Duration::from_secs(5)).await;
    click_button(".cd-tools", text(S::Common_Edit)).await;
    let asked = wait_js("return !!document.getElementById('scope-title');", Duration::from_secs(5)).await;
    click_button(".dialog", text(S::Calendar_WholeSeries)).await;
    let series_title = serde_json::to_string(text(S::Appointment_EditSeries)).unwrap();
    let locked = wait_js(
        &format!("const t = document.getElementById('appt-title'); const d = [...document.querySelectorAll('#appt .appt-times .datebox-input')]; return !!t && t.textContent === {series_title} && d.length === 2 && d.every(i => i.disabled);"),
        Duration::from_secs(8),
    )
    .await;
    click_button("#appt .dialog-buttons", text(S::Common_Cancel)).await;
    let closed = wait_js(dialog_gone, Duration::from_secs(3)).await;
    all &= report("editing_a_series_asks_the_scope", found && asked && locked && closed, &format!("found {found}, asked {asked}, locked {locked}"));

    // Enter on a date that is no date does not save: the box goes back to its date and the dialog stays.
    press(".ag-tools .btn", "n", true).await;
    wait_js("return !!document.getElementById('appt-subject');", Duration::from_secs(5)).await;
    type_into("#appt-subject", "Yanlış tarih").await;
    let date = js("const i = document.querySelector('#appt .appt-times .datebox-input'); return i ? i.value : '';").await;
    type_into("#appt .appt-times .datebox-input", "31.31.31").await;
    press("#appt .appt-times .datebox-input", "Enter", false).await;
    tokio::time::sleep(Duration::from_millis(500)).await;
    let stayed = js("return !!document.getElementById('appt');").await == serde_json::Value::Bool(true);
    let back = js("const i = document.querySelector('#appt .appt-times .datebox-input'); return i ? i.value : '';").await;
    click_button("#appt .dialog-buttons", text(S::Common_Cancel)).await;
    wait_js(dialog_gone, Duration::from_secs(3)).await;
    let saved = js(&format!("return !!{};", block_of("Yanlış tarih"))).await == serde_json::Value::Bool(true);
    all &= report("enter_on_a_mistyped_date_does_not_save", stayed && back == date && !saved, &format!("stayed {stayed}, {date} → {back}, saved {saved}"));

    // The availability with an attendee: the user first, with the event just made.
    press(".ag-tools .btn", "n", true).await;
    wait_js("return !!document.getElementById('appt-subject');", Duration::from_secs(5)).await;
    choose_time(0, "10:00").await;
    type_into("#recipients-attendees", "ayse.demir@kuzeylojistik.example; ").await;
    click_button("#appt .appt-availability", text(S::Appointment_ShowAvailability)).await;
    let you = serde_json::to_string(text(S::Availability_You)).unwrap();
    let rows = wait_js(
        &format!("const r = [...document.querySelectorAll('#appt .avl-row')]; return r.length === 2 && r[0].querySelector('.avl-label').textContent === {you} && r[0].querySelectorAll('.avl-track .blk').length >= 1;"),
        Duration::from_secs(8),
    )
    .await;
    let count = js("return document.querySelectorAll('#appt .avl-row').length;").await;
    click_button("#appt .dialog-buttons", text(S::Common_Cancel)).await;
    wait_js(dialog_gone, Duration::from_secs(3)).await;
    all &= report("availability_opens_with_you_first", rows, &format!("rows {count}"));

    // A drag the system cancels, or the window losing the focus mid-drag, puts the block back and moves nothing.
    let start = top_of(&renamed).await;
    let mut back = Vec::new();
    for end in ["pointercancel", "blur"] {
        drag_ending(&renamed, "0", 48.0, Some(end)).await;
        back.push(wait_js(&format!("const b = {renamed}; return !!b && b.offsetTop === {start} && getComputedStyle(b).transform === 'none';"), Duration::from_secs(3)).await);
    }
    tokio::time::sleep(Duration::from_millis(500)).await;
    let still = top_of(&renamed).await;
    all &= report("a_cancelled_drag_goes_back", back.iter().all(|b| *b) && still == start, &format!("{back:?}, {start} → {still}"));

    // Dragged an hour down, by its own write.
    let before = top_of(&renamed).await;
    drag(&renamed, 48.0).await;
    // Where it was laid out again, not held off by its drag.
    let moved = wait_js(&format!("const b = {renamed}; return !!b && b.offsetTop === {} && getComputedStyle(b).transform === 'none';", before + 48), Duration::from_secs(8)).await;
    let after = top_of(&renamed).await;
    all &= report("dragging_moves_an_event", before >= 0 && moved, &format!("{before} → {after}"));

    // The selected event dragged to another day, twice: first to an empty day, then from there (alone in its day) to
    // the next one. Each move finishes, says so, and the details show the new day.
    let moved_text = serde_json::to_string(text(S::Calendar_EventMoved)).unwrap();
    let column = format!("const b = {renamed}; const c = b.closest('.wg-col'); const cols = [...document.querySelectorAll('.wg-col')]; const i = cols.indexOf(c); const w = c.getBoundingClientRect().width;");
    let targets = [
        format!("(() => {{ {column} const e = cols.findIndex(k => !k.querySelector('.blk')); return (e >= 0 ? e - i : (i < cols.length - 1 ? 1 : -1)) * w; }})()"),
        format!("(() => {{ {column} return (i < cols.length - 1 ? 1 : -1) * w; }})()"),
    ];
    let mut finished = Vec::new();
    for across in &targets {
        // F5 first: the status says the count again, not the last move.
        press(".ag-tools .btn", "F5", false).await;
        wait_js(&format!("const s = document.querySelector('.calendar-page [role=status]'); return !s || !s.textContent.includes({moved_text});"), Duration::from_secs(5)).await;
        js(&format!("const b = {renamed}; if (b) b.click(); return !!b;")).await;
        wait_js("const s = document.querySelector('.cal-detail .cd-subject'); return !!s && s.textContent === 'Sınama etkinliği 2';", Duration::from_secs(5)).await;
        let when = js("const w = document.querySelector('.cal-detail .cd-when'); return w ? w.textContent : '';").await;
        let when_js = serde_json::to_string(when.as_str().unwrap_or_default()).unwrap();
        drag_by(&renamed, across, 0.0).await;
        finished.push(
            wait_js(
                &format!(
                    "const s = document.querySelector('.calendar-page [role=status]'); const w = document.querySelector('.cal-detail .cd-when'); const b = {renamed};
                     return !!s && s.textContent.includes({moved_text}) && !!w && w.textContent !== {when_js} && !!b && getComputedStyle(b).transform === 'none'
                         && [...document.querySelectorAll('.blk')].every(k => getComputedStyle(k).transform === 'none');"
                ),
                Duration::from_secs(8),
            )
            .await,
        );
    }
    let status = js("const s = document.querySelector('.calendar-page [role=status]'); return s ? s.textContent : '';").await;
    all &= report("a_selected_event_dragged_to_another_day_finishes_its_move", finished.iter().all(|f| *f), &format!("{finished:?}, status {status}"));

    // A meeting asks first, with the update on the button; Cancel puts it back.
    let meeting = block_of("Kampanya planlaması");
    let was = top_of(&meeting).await;
    drag(&meeting, 48.0).await;
    let update = serde_json::to_string(text(S::Appointment_SendUpdate)).unwrap();
    let question = wait_js(&format!("return [...document.querySelectorAll('[role=alertdialog] button')].some(b => b.textContent.includes({update}));"), Duration::from_secs(5)).await;
    click_button("[role=alertdialog]", text(S::Common_Cancel)).await;
    let back = wait_js(
        &format!("const b = {meeting}; return !document.querySelector('[role=alertdialog]') && !!b && b.offsetTop === {was} && !(b.getAttribute('style') || '').includes('translate');"),
        Duration::from_secs(5),
    )
    .await;
    let now = js(&format!("const b = {meeting}; return [b ? b.offsetTop : -1, b ? (b.getAttribute('style') || '') : '', !!document.querySelector('[role=alertdialog]')];")).await;
    all &= report("moving_a_meeting_asks_first", was >= 0 && question && back, &format!("asked {question}, back {back}, was {was}, now {now}"));

    // A double click on a free 14:00 opens a new event at 14:00.
    let clicked = js(
        "const cols = [...document.querySelectorAll('.wg-col')]; const free = cols.find(c => ![...c.querySelectorAll('.blk')].some(b => b.offsetTop < 720 && b.offsetTop + b.offsetHeight > 672));
         if (!free) return false; const h = free.querySelectorAll('.wg-hour')[14]; const r = h.getBoundingClientRect();
         h.dispatchEvent(new MouseEvent('dblclick', { clientX: r.left + 5, clientY: r.top + 5, bubbles: true, cancelable: true })); return true;",
    )
    .await
        == serde_json::Value::Bool(true);
    let at_two = wait_js("const s = document.querySelector('#appt .appt-times .timeselect'); return !!s && s.value === '14:00';", Duration::from_secs(5)).await;
    let start = js("const s = document.querySelector('#appt .appt-times .timeselect'); return s ? s.value : '';").await;
    click_button("#appt .dialog-buttons", text(S::Common_Cancel)).await;
    wait_js(dialog_gone, Duration::from_secs(3)).await;
    all &= report("a_double_click_on_an_empty_hour_opens_a_new_event", clicked && at_two, &format!("free {clicked}, start {start}"));

    // The event made here goes again.
    js(&format!("const b = {renamed}; if (b) b.click(); return !!b;")).await;
    // Only once its own details are open: nothing else is deleted.
    let own = wait_js("const s = document.querySelector('.cal-detail .cd-subject'); return !!s && s.textContent === 'Sınama etkinliği 2';", Duration::from_secs(5)).await;
    if own {
        click_button(".cd-tools", text(S::Calendar_DeleteOrCancel)).await;
        // Deleting may ask; the accent button goes ahead.
        tokio::time::sleep(Duration::from_millis(500)).await;
        js("const b = document.querySelector('[role=alertdialog] .btn.accent'); if (b) b.click(); return true;").await;
    }
    let gone = own && wait_js(&format!("return !{renamed};"), Duration::from_secs(8)).await;
    let left = js("const s = document.querySelector('.cal-detail .cd-subject'); return [s ? s.textContent : '', [...document.querySelectorAll('.cd-tools button')].map(b => b.textContent + (b.disabled ? ':off' : '')), [...document.querySelectorAll('.blk')].filter(b => (b.getAttribute('aria-label') || '').startsWith('Sınama')).length];").await;
    all &= report("the_probe_event_is_deleted", gone, &format!("own {own}, {left}"));
    press(".ag-tools .btn", "Escape", false).await;
    all
}
