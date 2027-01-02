//! Drives the Settings page in the real web view (WebKitGTK) on the demo mailbox: the rail button, the sections, the
//! search (Ctrl+E), an expander, the theme, the color sets (choosing one, editing a built-in one), transparency, an
//! auto reply saved, the signature saved and the shortcut list. Runs with its own settings folder (`POSTACI_HOME` in a
//! temporary folder): the real settings are not touched. Prints one line per check and exits with 0 when all pass.
//! `cargo run -q -p postaci-app --example settings_probe`

use dioxus::desktop::{LogicalSize, WindowBuilder};
use dioxus::prelude::*;
use postaci_app::args::Args;
use postaci_app::mail::protocol;
use postaci_app::shell::{App, Startup};
use postaci_core::preferences::AppTheme;
use postaci_core::strings::{fmt, text, S};
use postaci_core::theme::builtin;
use std::time::Duration;

fn main() {
    let home = std::env::temp_dir().join(format!("postaci-settings-probe-{}", std::process::id()));
    std::fs::create_dir_all(&home).expect("a settings folder for the probe");
    // SAFETY: before any other thread runs; every path the app uses is read from here on.
    unsafe { std::env::set_var("POSTACI_HOME", &home) };
    // The browser links open in: a script that writes down the address it is given.
    let browser = home.join("browser");
    std::fs::write(&browser, format!("#!/bin/sh\nprintf '%s\\n' \"$1\" >> '{}'\n", home.join("opened").display())).expect("a browser for the probe");
    std::fs::set_permissions(&browser, std::os::unix::fs::PermissionsExt::from_mode(0o755)).expect("a browser that runs");
    // SAFETY: as above.
    unsafe { std::env::set_var("BROWSER", &browser) };
    postaci_app::window::tune_web_view();
    let args = Args { demo: true, demo_language: Some("tr".into()), demo_latency: Duration::from_millis(60), ..Args::default() };
    let mut preferences = postaci_app::session::settings_store(&args).load_preferences();
    preferences.language = "tr".into();
    preferences.theme = AppTheme::Light;
    postaci_app::session::apply_locale(&preferences.language);
    Startup::set(Startup::new(args, preferences, postaci_app::window::button_layout()));
    let config = postaci_app::window::web_config()
        .with_window(WindowBuilder::new().with_title("settings probe").with_inner_size(LogicalSize::new(1280.0, 860.0)))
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

fn q(s: &str) -> String {
    serde_json::to_string(s).unwrap()
}

/// Clicks what `selector` finds once it is there. Waiting and clicking are apart: an answer from the page can get
/// lost, and asking again must not click twice (a second click closes what the first opened).
async fn click(selector: &str) -> bool {
    let there = wait_js(&format!("const e = document.querySelector({}); return !!e && !e.disabled;", q(selector)), Duration::from_secs(5)).await;
    if there {
        document::eval(&format!("document.querySelector({})?.click();", q(selector)));
    }
    tokio::time::sleep(Duration::from_millis(300)).await;
    there
}

async fn press(target: &str, key: &str, ctrl: bool) {
    js(&format!(
        "const t = document.querySelector({}) || document.activeElement || document.body;
         t.dispatchEvent(new KeyboardEvent('keydown', {{ key: {k}, code: {k}, ctrlKey: {ctrl}, bubbles: true, cancelable: true }}));
         return true;",
        q(target),
        k = q(key)
    ))
    .await;
    tokio::time::sleep(Duration::from_millis(250)).await;
}

async fn type_into(selector: &str, value: &str) {
    js(&format!(
        "const i = document.querySelector({}); if (i) {{ i.focus(); i.value = {}; i.dispatchEvent(new Event('input', {{ bubbles: true }})); }} return !!i;",
        q(selector),
        q(value)
    ))
    .await;
    tokio::time::sleep(Duration::from_millis(250)).await;
}

/// Picks the `index`th choice of the list in `selector`, as a person does.
async fn choose(selector: &str, index: usize) {
    js(&format!(
        "const s = document.querySelector({}); if (s) {{ s.value = '{index}'; s.dispatchEvent(new Event('change', {{ bubbles: true }})); }} return !!s;",
        q(selector)
    ))
    .await;
    tokio::time::sleep(Duration::from_millis(300)).await;
}

async fn heading() -> String {
    js("const h = document.querySelector('.settings-page h2'); return h ? h.textContent : '';").await.as_str().unwrap_or_default().to_owned()
}

async fn section(n: usize, title: &str) -> bool {
    click(&format!("#section-{n}")).await && wait_js(&format!("const h = document.querySelector('.settings-page h2'); return !!h && h.textContent === {};", q(title)), Duration::from_secs(5)).await
}

const ACCENT: &str = "const w = document.querySelector('.win'); return w ? getComputedStyle(w).getPropertyValue('--accent').trim() : '';";

async fn run() -> bool {
    let mut all = true;
    if !report("the_mail_page_opens", wait_js("return !!document.querySelector('.mail-page .it');", Duration::from_secs(15)).await, "") {
        return false;
    }

    let rail = format!(".rail-item[title={}]", q(text(S::Nav_Settings)));
    let opened = click(&rail).await && wait_js("return !!document.querySelector('.settings-page');", Duration::from_secs(5)).await;
    all &= report("rail_opens_settings", opened && heading().await == text(S::Nav_Mail), &heading().await);

    let switched = section(3, text(S::Settings_Appearance)).await;
    let top = js("return document.getElementById('settings-scroll').scrollTop === 0;").await == serde_json::Value::Bool(true);
    all &= report("sections_switch", switched && top, &heading().await);

    // From another section: Ctrl+E, "gorunum", Enter.
    section(0, text(S::Nav_Mail)).await;
    press(".settings-page", "e", true).await;
    let focused = js("return document.activeElement && document.activeElement.id;").await;
    type_into("#settings-search", "gorunum").await;
    let results = wait_js("return document.querySelectorAll('#settings-results [role=option]').length > 0;", Duration::from_secs(3)).await;
    press("#settings-search", "Enter", false).await;
    let appearance = wait_js(&format!("return document.querySelector('.settings-page h2').textContent === {};", q(text(S::Settings_Appearance))), Duration::from_secs(5)).await;
    all &= report("ctrl_e_searches_and_opens_appearance", focused == "settings-search" && results && appearance, &format!("focus {focused}, results {results}"));

    section(0, text(S::Nav_Mail)).await;
    let quiet = click("#card-QuietHours").await && wait_js("return !!document.getElementById('card-QuietRange');", Duration::from_secs(3)).await;
    all &= report("quiet_hours_expander_opens", quiet, "");

    section(3, text(S::Settings_Appearance)).await;
    choose("#card-Theme select", 2).await;
    let dark = wait_js("return document.querySelector('.win').dataset.m === 'dark';", Duration::from_secs(3)).await;
    choose("#card-Theme select", 1).await;
    let light = wait_js("return document.querySelector('.win').dataset.m === 'light';", Duration::from_secs(3)).await;
    all &= report("dark_theme_darkens_the_window", dark && light, &format!("dark {dark}, light {light}"));

    let before = js(ACCENT).await;
    let lagoon = builtin()[1].name.clone();
    click("#color-set-button").await;
    let listed = wait_js(&format!("return [...document.querySelectorAll('.csb-option')].some(o => o.textContent.includes({}));", q(&lagoon)), Duration::from_secs(3)).await;
    document::eval(&format!("[...document.querySelectorAll('.csb-option')].find(o => o.textContent.includes({}))?.click();", q(&lagoon)));
    let named = wait_js(&format!("return document.getElementById('color-set-button').textContent.includes({});", q(&lagoon)), Duration::from_secs(3)).await;
    let changed = wait_js(&format!("const w = document.querySelector('.win'); return getComputedStyle(w).getPropertyValue('--accent').trim() !== {};", before), Duration::from_secs(3)).await;
    all &= report("choosing_a_set_changes_the_accent", listed && named && changed, &format!("listed {listed}, named {named}, {before} → {}", js(ACCENT).await));

    let copy = fmt(S::Settings_ColorSetCopy, &[&lagoon]);
    click("#card-ColorSet").await;
    let swatch = click("#swatch-statusBusy-false").await;
    type_into(".color-picker .hex", "#123456").await;
    let copied = wait_js(&format!("return document.getElementById('color-set-button').textContent.includes({});", q(&copy)), Duration::from_secs(4)).await;
    js("document.querySelector('.color-picker')?.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true })); return true;").await;
    all &= report("editing_a_built_in_selects_its_copy", swatch && copied, &js("return document.getElementById('color-set-button').textContent;").await.to_string());

    let solid = click("#card-TransparentPanels .sw").await && wait_js("return document.querySelector('.win').classList.contains('solid');", Duration::from_secs(3)).await;
    click("#card-TransparentPanels .sw").await;
    all &= report("transparency_off_makes_panels_solid", solid, "");

    section(2, text(S::Settings_AutoReplies)).await;
    click("#card-SendAutoReplies .sw").await;
    type_into("#card-InternalReply textarea", "Yıllık izindeyim.").await;
    let saved = click(".ar-save .btn.accent").await;
    let banner = wait_js("return !!document.querySelector('.page-area > .bar.warning');", Duration::from_secs(8)).await;
    all &= report("auto_reply_save_shows_the_banner", saved && banner, &format!("saved {saved}, banner {banner}"));

    section(0, text(S::Nav_Mail)).await;
    let ready = wait_js("const f = document.getElementById('compose-editor'); return !!f;", Duration::from_secs(5)).await;
    tokio::time::sleep(Duration::from_millis(800)).await;
    js("const f = document.getElementById('compose-editor'); f.focus(); f.contentWindow.postMessage({ cmd: 'focus_start' }, '*'); f.contentWindow.postMessage({ cmd: 'exec', name: 'insertText', value: 'Saygılarımla ' }, '*'); return true;").await;
    let said = wait_js(&format!("const s = document.querySelector('#card-Signature .saved'); return !!s && s.textContent.includes({});", q(text(S::Settings_Saved))), Duration::from_secs(5)).await;
    all &= report("the_signature_says_saved", ready && said, "");

    // The meeting hosts typed, then the page left at once (a shortcut, a rail click) without the box losing the focus:
    // what was typed is kept.
    section(1, text(S::Nav_Calendar)).await;
    type_into("#meeting-hosts", "toplanti.example").await;
    let left = click(&format!(".rail-item[title={}]", q(text(S::Nav_Mail)))).await && wait_js("return !document.querySelector('.settings-page');", Duration::from_secs(5)).await;
    click(&rail).await;
    wait_js("return !!document.querySelector('.settings-page');", Duration::from_secs(5)).await;
    section(1, text(S::Nav_Calendar)).await;
    let kept = js("const i = document.getElementById('meeting-hosts'); return i ? i.value : '';").await;
    all &= report("meeting_hosts_are_kept_when_the_page_is_left", left && kept == "toplanti.example", &format!("left {left}, {kept}"));

    section(5, text(S::Settings_Application)).await;
    let shortcuts = click("#card-Shortcuts").await && wait_js("return document.querySelectorAll('.shortcut-row').length > 20;", Duration::from_secs(3)).await;
    all &= report("the_shortcut_list_opens", shortcuts, "");
    all &= preview_lines().await;
    all & disarmed_links().await
}

/// "İleti önizlemesi": two lines make the rows higher by one line and show more of the message; the compact list has
/// none, and the choice is off there.
async fn preview_lines() -> bool {
    // The first row's height, its preview's height, and whether the rows follow each other without overlapping.
    const ROWS: &str = "const r = [...document.querySelectorAll('.mail-page .it[id^=row-]')]; if (r.length < 2) return '';
        const b = r.map(e => e.getBoundingClientRect()).sort((a, c) => a.top - c.top), p = r[0].querySelector('.pv'), t = r[0].querySelector('.txt').getBoundingClientRect();
        const apart = b.every((e, i) => i === 0 || e.top >= b[i - 1].bottom) && t.bottom <= r[0].getBoundingClientRect().bottom;
        return [Math.round(b[0].height), p ? Math.round(p.getBoundingClientRect().height) : 0, apart].join(' ');";
    let mail = format!(".rail-item[title={}]", q(text(S::Nav_Mail)));
    let settings = format!(".rail-item[title={}]", q(text(S::Nav_Settings)));
    let rows = async |expected: &str| {
        click(&mail).await;
        wait_js(&format!("return (() => {{ {ROWS} }})() === {};", q(expected)), Duration::from_secs(8)).await;
        js(ROWS).await.as_str().unwrap_or_default().to_owned()
    };
    let one = rows("75 18 true").await;
    click(&settings).await;
    section(3, text(S::Settings_Appearance)).await;
    choose("#card-PreviewLines select", 1).await;
    let two = rows("93 36 true").await;
    click(&settings).await;
    section(3, text(S::Settings_Appearance)).await;
    choose("#card-MessageDensity select", 0).await;
    let off = wait_js("return document.querySelector('#card-PreviewLines select').disabled;", Duration::from_secs(3)).await;
    choose("#card-MessageDensity select", 1).await;
    let on = wait_js("return !document.querySelector('#card-PreviewLines select').disabled;", Duration::from_secs(3)).await;
    // The largest text: the lines grow with it, and the preview is exactly two of them, with no room for a third.
    section(4, text(S::Settings_Fonts)).await;
    click("#card-Interface").await;
    choose("#card-InterfaceSize select", 3).await;
    let large = rows("115 46 true").await;
    // The card is still open from before.
    click(&settings).await;
    section(4, text(S::Settings_Fonts)).await;
    choose("#card-InterfaceSize select", 1).await;
    section(3, text(S::Settings_Appearance)).await;
    choose("#card-PreviewLines select", 0).await;
    let back = rows("75 18 true").await;
    report(
        "the_preview_shows_one_or_two_lines",
        one == "75 18 true" && two == "93 36 true" && large == "115 46 true" && off && on && back == one,
        &format!("one {one:?}, two {two:?}, large {large:?}, off when compact {off}, on again {on}, back {back:?}"),
    )
}

/// "Bağlantıları etkisizleştir": the open message's link carries the mark, and that is the address the browser gets.
async fn disarmed_links() -> bool {
    let mail = format!(".rail-item[title={}]", q(text(S::Nav_Mail)));
    let link = "return document.querySelector('.message-frame')?.srcdoc.match(/href=\"(https:[^\"]*)\"/)?.[1] ?? '';";
    click(&mail).await;
    click("#folder-newsletters").await;
    let listed = wait_js("const r = document.querySelector('.mail-page .it[id^=row-]'); return !!r && document.getElementById('folder-newsletters').getAttribute('aria-selected') === 'true' && r.textContent.includes('bülten');", Duration::from_secs(8)).await;
    click(".mail-page .it[id^=row-]").await;
    let before = wait_js("return !!document.querySelector('.message-frame')?.srcdoc.includes('href=\"https://example.com/\"');", Duration::from_secs(8)).await;

    click(&format!(".rail-item[title={}]", q(text(S::Nav_Settings)))).await;
    section(0, text(S::Nav_Mail)).await;
    let switched = click("#card-DisarmLinks .sw").await;
    click(&mail).await;
    let marked = wait_js("return !!document.querySelector('.message-frame')?.srcdoc.includes('href=\"https://example.noclick_com/\"');", Duration::from_secs(8)).await;
    let address = js(link).await;
    // The message's own frame lets no script in; another goes to the address the same way a clicked link does.
    js(&format!("const f = document.createElement('iframe'); f.setAttribute('sandbox', ''); f.src = {address}; document.body.append(f); return true;")).await;
    let opened = std::path::Path::new(&std::env::var("POSTACI_HOME").unwrap_or_default()).join("opened");
    let mut got = String::new();
    for _ in 0..50 {
        got = std::fs::read_to_string(&opened).unwrap_or_default();
        if !got.is_empty() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    let stayed = js("return !!document.querySelector('.mail-page .message-frame');").await == serde_json::Value::Bool(true);
    report(
        "a_disarmed_link_opens_with_the_mark",
        listed && before && switched && marked && stayed && got == "https://example.noclick_com/\n",
        &format!("listed {listed}, before {before}, switched {switched}, {address}, the browser got {got:?}"),
    )
}
