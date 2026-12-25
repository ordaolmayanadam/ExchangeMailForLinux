//! Drives the command palette in the real web view (WebKitGTK) on the demo mailbox: opened with Ctrl+K from a row, from
//! the message's text and with the focus on nothing, closed with Esc, and its lines carried out: a folder, a setting, a
//! person from the directory, a search, a move, a new event, a new contact. Runs with its own settings folder
//! (`POSTACI_HOME` in a temporary folder). Prints one line per check and exits with 0 when all pass.
//! `cargo run -q -p postaci-app --example palette_probe`

use dioxus::desktop::{LogicalSize, WindowBuilder};
use dioxus::prelude::*;
use postaci_app::args::Args;
use postaci_app::mail::protocol;
use postaci_app::shell::{App, Startup};
use postaci_core::preferences::AppTheme;
use postaci_core::strings::{fmt, text, S};
use gtk::gdk::keys::constants;
use std::time::Duration;

fn main() {
    let home = std::env::temp_dir().join(format!("postaci-palette-probe-{}", std::process::id()));
    std::fs::create_dir_all(&home).expect("a settings folder for the probe");
    // SAFETY: before any other thread runs; every path the app uses is read from here on.
    unsafe { std::env::set_var("POSTACI_HOME", &home) };
    postaci_app::window::tune_web_view();
    let args = Args { demo: true, demo_language: Some("tr".into()), demo_latency: Duration::from_millis(60), ..Args::default() };
    let mut preferences = postaci_app::session::settings_store(&args).load_preferences();
    preferences.language = "tr".into();
    preferences.theme = AppTheme::Light;
    postaci_app::session::apply_locale(&preferences.language);
    Startup::set(Startup::new(args, preferences, postaci_app::window::button_layout()));
    let config = postaci_app::window::web_config()
        .with_window(WindowBuilder::new().with_title("palette probe").with_inner_size(LogicalSize::new(1280.0, 860.0)))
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

/// Asks until the answer is true (an answer can get lost).
async fn wait_js(code: &str) -> bool {
    let until = tokio::time::Instant::now() + Duration::from_secs(6);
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

/// A key pressed where the focus is.
async fn press(key: &str, ctrl: bool) {
    document::eval(&format!(
        "(document.activeElement || document.body).dispatchEvent(new KeyboardEvent('keydown', {{ key: {k}, ctrlKey: {ctrl}, bubbles: true, cancelable: true }}));",
        k = q(key)
    ));
    tokio::time::sleep(Duration::from_millis(250)).await;
}

/// A key as the desktop sends it: to GTK's window, which hands it to the web view.
async fn press_in_gtk(keyval: gtk::gdk::keys::Key, held: gtk::gdk::ModifierType) {
    use dioxus::desktop::tao::platform::unix::WindowExtUnix;
    use gtk::glib::translate::ToGlibPtr;
    use gtk::prelude::WidgetExt;
    let gtk_window = dioxus::desktop::window().window.gtk_window().clone();
    let event = gtk::gdk::Event::new(gtk::gdk::EventType::KeyPress);
    // SAFETY: a new event of the key type, filled before anything reads it; the window it holds is released with it.
    unsafe {
        let pointer: *const gtk::gdk::ffi::GdkEvent = event.to_glib_none().0;
        let key = pointer as *mut gtk::gdk::ffi::GdkEventKey;
        (*key).window = gtk_window.window().expect("the window is shown").to_glib_full();
        (*key).state = held.bits();
        (*key).keyval = *keyval;
    }
    gtk_window.event(&event);
    tokio::time::sleep(Duration::from_millis(400)).await;
}

const CTRL: gtk::gdk::ModifierType = gtk::gdk::ModifierType::CONTROL_MASK;
const NONE: gtk::gdk::ModifierType = gtk::gdk::ModifierType::empty();

const OPEN: &str = "return !!document.getElementById('palette-input') && document.activeElement.id === 'palette-input';";
const CLOSED: &str = "return !document.querySelector('.palette');";

async fn type_words(words: &str) {
    document::eval(&format!(
        "const i = document.getElementById('palette-input'); if (i) {{ i.focus(); i.value = {}; i.dispatchEvent(new Event('input', {{ bubbles: true }})); }}",
        q(words)
    ));
    tokio::time::sleep(Duration::from_millis(250)).await;
}

/// Opens the palette, types, waits for a line that says `line`, goes to it with the arrows and presses Enter.
async fn pick(words: &str, line: &str) -> bool {
    press("k", true).await;
    if !wait_js(OPEN).await {
        return false;
    }
    type_words(words).await;
    let titles = "[...document.querySelectorAll('.palette-item .palette-title')].map(t => t.textContent)";
    if !wait_js(&format!("return {titles}.includes({});", q(line))).await {
        println!("  no line {line:?}: {}", js(&format!("return {titles};")).await);
        return false;
    }
    for _ in 0..30 {
        if js(&format!("return document.querySelector('.palette-item.on .palette-title')?.textContent === {};", q(line))).await == serde_json::Value::Bool(true) {
            press("Enter", false).await;
            return wait_js(CLOSED).await;
        }
        press("ArrowDown", false).await;
    }
    false
}

async fn click(selector: &str) -> bool {
    let there = wait_js(&format!("return !!document.querySelector({});", q(selector))).await;
    document::eval(&format!("const e = document.querySelector({}); if (e) {{ e.focus(); e.click(); }}", q(selector)));
    tokio::time::sleep(Duration::from_millis(300)).await;
    there
}

async fn run() -> bool {
    let mut all = true;
    if !report("the_mail_page_opens", wait_js("return !!document.querySelector('.mail-page .it');").await, "") {
        return false;
    }

    // From a row: the commands, the page's own first; Esc gives the row its focus back.
    click(".mail-page .it:not(.ph)").await;
    wait_js("return !!document.querySelector('.message-frame');").await;
    let row = js("return document.activeElement.id;").await;
    press("k", true).await;
    let opened = wait_js(OPEN).await;
    let first = js("return document.querySelector('.palette-item.on .palette-title')?.textContent;").await;
    all &= report("ctrl_k_opens_it_with_the_pages_commands", opened && first == text(S::Mail_New), &format!("{first}"));
    let reply = wait_js(&format!("return [...document.querySelectorAll('.palette-title')].some(t => t.textContent === {});", q(text(S::Mail_ReplyAll)))).await;
    all &= report("the_open_message_can_be_answered", reply, "");
    press("Escape", false).await;
    let back = wait_js(CLOSED).await && wait_js(&format!("return document.activeElement.id === {row};")).await;
    all &= report("escape_closes_it_and_gives_the_focus_back", back && row.as_str().is_some_and(|r| r.starts_with("row-")), &format!("{row}"));

    // Ctrl+K as the desktop sends it, from the message's text (a frame the page hears no key from), and with no focus.
    for (name, focus) in [
        ("ctrl_k_works_in_the_messages_text", "document.querySelector('.message-frame').focus();"),
        ("ctrl_k_works_with_the_focus_on_nothing", "document.activeElement.blur();"),
        ("ctrl_k_on_a_row_opens_it_once", "document.querySelector('.mail-page .it.on, .mail-page .it').focus();"),
    ] {
        document::eval(focus);
        tokio::time::sleep(Duration::from_millis(200)).await;
        let at = js("return document.activeElement.tagName;").await;
        press_in_gtk(constants::k, CTRL).await;
        // On a row the page hears the key as well: still one palette, and it stays.
        let one = wait_js(OPEN).await && js("return document.querySelectorAll('.palette').length === 1;").await == serde_json::Value::Bool(true);
        all &= report(name, one, &format!("focus {at}"));
        press("Escape", false).await;
        wait_js(CLOSED).await;
    }

    // The page's other keys from the message's text, too.
    let in_text = "const f = document.querySelector('.message-frame'); f?.focus(); return !!f && document.activeElement === f;";
    let there = wait_js(in_text).await;
    press_in_gtk(constants::e, CTRL).await;
    let search = there && wait_js("return document.activeElement.id === 'mail-search';").await;
    all &= report("ctrl_e_in_the_messages_text_goes_to_the_search", search, &format!("{}", js("return document.activeElement.tagName;").await));

    let there = wait_js(in_text).await;
    press_in_gtk(constants::F6, NONE).await;
    let left = there && wait_js("return document.activeElement.tagName !== 'IFRAME' && !!document.activeElement.closest('[data-pane]');").await;
    all &= report("f6_in_the_messages_text_goes_to_the_next_pane", left, "");

    let selected = "document.querySelector('.mail-page .it.on')?.id";
    for (name, focus) in [("delete_in_the_messages_text_deletes_that_message", in_text), ("delete_on_a_row_deletes_one", "const r = document.querySelector('.mail-page .it.on'); r?.focus(); return !!r && document.activeElement === r;")] {
        let there = wait_js(focus).await;
        let shown = js(&format!("return {selected};")).await;
        let below = js("return document.querySelector('.mail-page .it.on ~ .it')?.id;").await;
        press_in_gtk(constants::Delete, NONE).await;
        let gone = there && wait_js(&format!("return !document.getElementById({shown}) && {selected} === {below};")).await;
        tokio::time::sleep(Duration::from_millis(400)).await;
        let one = js(&format!("return !!document.getElementById({below});")).await == serde_json::Value::Bool(true);
        all &= report(name, gone && one, &format!("{shown} then {below}"));
        wait_js("return !!document.querySelector('.message-frame');").await;
    }

    // Ctrl+K again closes it, and the mouse does as well.
    click(".mail-page .it:not(.ph)").await;
    press("k", true).await;
    let there = wait_js(OPEN).await;
    press("k", true).await;
    let toggled = there && wait_js(CLOSED).await;
    press("k", true).await;
    let again = wait_js(OPEN).await;
    document::eval("document.querySelector('.palette-scrim')?.dispatchEvent(new MouseEvent('mousedown', { bubbles: true }));");
    all &= report("ctrl_k_again_or_a_click_outside_closes_it", toggled && again && wait_js(CLOSED).await, "");

    // The rail's button.
    let clicked = click(&format!(".rail-item[aria-label={}]", q(text(S::Palette_LinuxTitle)))).await && wait_js(OPEN).await;
    press("Escape", false).await;
    all &= report("the_rails_button_opens_it", clicked && wait_js(CLOSED).await, "");

    // A folder, typed without Turkish letters.
    let went = pick("gonderilmis", text(S::Folder_SentItems)).await
        && wait_js(&format!("return document.querySelector('[role=treeitem][aria-selected=true]')?.textContent.includes({}) && document.activeElement.id.startsWith('folder-');", q(text(S::Folder_SentItems)))).await;
    all &= report("a_folder_opens_and_takes_the_focus", went, "");

    // Moving the open message: it leaves the list and Undo is offered.
    let inbox = pick("gelen", text(S::Folder_Inbox)).await;
    click(".mail-page .it:not(.ph)").await;
    wait_js("return !!document.querySelector('.message-frame');").await;
    press("k", true).await;
    wait_js(OPEN).await;
    type_words("tasi").await;
    let target = js("return [...document.querySelectorAll('.palette-title')].map(t => t.textContent).find(t => t.endsWith('klasörüne taşı')) || '';").await;
    let target = target.as_str().unwrap_or_default().to_owned();
    press("Escape", false).await;
    wait_js(CLOSED).await;
    let moved = !target.is_empty() && pick("tasi", &target).await && wait_js("return !!document.querySelector('.list-foot .undo, .list-foot button');").await;
    all &= report("the_open_message_moves", inbox && moved, &target);

    // The words are searched for in the messages.
    let line = fmt(S::Palette_LinuxSearchMail, &[&"rapor"]);
    let searched = pick("rapor", &line).await && wait_js("const s = document.getElementById('mail-search'); return !!s && s.value === 'rapor' && document.activeElement === s;").await;
    all &= report("the_words_are_searched_for_in_the_mail", searched, "");

    // A setting, from the mail page: its section, its card with the focus.
    let set = pick("tema", text(S::Settings_Theme)).await && wait_js("return document.activeElement.id === 'card-Theme';").await;
    all &= report("a_setting_opens_with_its_card", set, &format!("{}", js("return document.activeElement.id;").await));

    // The calendar, from there today; the keyboard stays in the window's page.
    let calendar = pick("takvime", text(S::Shortcuts_GoToCalendar)).await;
    let calendar = calendar && wait_js("return !!document.querySelector('.calendar-page') && !!document.activeElement.closest('.shell');").await;
    all &= report("a_page_opens_and_keys_still_reach_it", calendar, &format!("{}", js("return document.activeElement.className;").await));

    // A new event, and no palette over its dialog.
    let event = pick("yeni etk", text(S::Calendar_NewEvent)).await && wait_js("return !!document.getElementById('appt');").await;
    press("k", true).await;
    press_in_gtk(constants::k, CTRL).await;
    let alone = js(CLOSED).await == serde_json::Value::Bool(true);
    all &= report("a_new_event_opens_and_no_palette_over_it", event && alone, &format!("event {event}, alone {alone}"));
    press("Escape", false).await;
    wait_js("return !document.getElementById('appt');").await;

    // A new contact, from another page.
    document::eval("document.querySelector('.rail-item[aria-current=page]')?.focus();");
    let contact = pick("yeni kisi", text(S::Contacts_New)).await && wait_js("return !!document.getElementById('contact-dialog');").await;
    press("Escape", false).await;
    let once = wait_js("return !document.getElementById('contact-dialog');").await;
    all &= report("a_new_contact_opens_on_its_page", contact && once, "");

    // Someone from the directory.
    press("k", true).await;
    wait_js(OPEN).await;
    type_words("kaya").await;
    let person = wait_js(&format!("return [...document.querySelectorAll('.palette-list [role=group]')].some(g => g.getAttribute('aria-label') === {} && g.querySelectorAll('.palette-item').length > 0);", q(text(S::Palette_LinuxPeople)))).await;
    press("Escape", false).await;
    all &= report("people_come_from_the_directory", person && wait_js(CLOSED).await, "");
    all
}
