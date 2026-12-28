//! Drives the Contacts page and the person card in the real web view (WebKitGTK) on the demo mailbox: Ctrl+3, the
//! letter headings, the directory searched as you type, a contact added, edited, deleted and brought back, then the
//! card from a sender's name in the reading pane, a manager's card from the chain, Esc with the focus back on the
//! name, and "Toplantı ayarla". Prints one line per check and exits with 0 when all pass. Needs a display (WSLg).
//! `cargo run -q -p postaci-app --example contacts_probe`

use dioxus::desktop::{LogicalSize, WindowBuilder};
use dioxus::prelude::*;
use postaci_app::args::Args;
use postaci_app::mail::protocol;
use postaci_app::shell::{App, Startup};
use postaci_core::preferences::AppTheme;
use postaci_core::strings::{text, S};
use std::time::Duration;

/// The contact the probe makes, and deletes at the end.
const PROBE_NAME: (&str, &str) = ("Sınama", "Kişisi");

fn main() {
    // A settings folder of its own: the user's settings and log are never touched.
    let home = std::env::temp_dir().join(format!("postaci-contacts-probe-{}", std::process::id()));
    std::fs::create_dir_all(&home).expect("a settings folder for the probe");
    // SAFETY: before any other thread runs; every path the app uses is read from here on.
    unsafe { std::env::set_var("POSTACI_HOME", &home) };
    postaci_app::window::tune_web_view();
    // A server that takes a moment to answer, as a real one does.
    let args = Args { demo: true, demo_language: Some("tr".into()), demo_latency: Duration::from_millis(120), ..Args::default() };
    let mut preferences = postaci_app::session::settings_store(&args).load_preferences();
    preferences.language = "tr".into();
    preferences.theme = AppTheme::Light;
    // The column as it comes, whatever an earlier demo run kept.
    preferences.contacts_list_pane_width = 0;
    postaci_app::session::apply_locale(&preferences.language);
    Startup::set(Startup::new(args, preferences, postaci_app::window::button_layout()));
    let config = postaci_app::window::web_config()
        .with_window(WindowBuilder::new().with_title("contacts probe").with_inner_size(LogicalSize::new(1440.0, 900.0)))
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

/// Clicks the button under `scope` whose text has `label`, asking again until the click is answered.
async fn click_button(scope: &str, label: &str) -> bool {
    let (scope, label) = (serde_json::to_string(scope).unwrap(), serde_json::to_string(label).unwrap());
    wait_js(
        &format!("const b = [...document.querySelectorAll({scope} + ' button')].find(b => !b.disabled && b.textContent.includes({label})); if (b) b.click(); return !!b;"),
        Duration::from_secs(5),
    )
    .await
}

/// Clicks the element `selector` finds, asking again until the click is answered.
async fn click(selector: &str) -> bool {
    let selector = serde_json::to_string(selector).unwrap();
    wait_js(&format!("const e = document.querySelector({selector}); if (e && !e.disabled) e.click(); return !!e && !e.disabled;"), Duration::from_secs(5)).await
}

/// Types `value` into the field as the page's handlers see typing.
async fn type_into(selector: &str, value: &str) {
    let (selector, value) = (serde_json::to_string(selector).unwrap(), serde_json::to_string(value).unwrap());
    js(&format!("const i = document.querySelector({selector}); if (i) {{ i.focus(); i.value = {value}; i.dispatchEvent(new Event('input', {{ bubbles: true }})); }} return !!i;")).await;
    tokio::time::sleep(Duration::from_millis(250)).await;
}

/// The list row whose name is `name`.
fn row_of(name: &str) -> String {
    let name = serde_json::to_string(name).unwrap();
    format!("[...document.querySelectorAll('.cl-row')].find(r => r.querySelector('.cl-name').textContent === {name})")
}

/// The name at the head of the floating card, or "" while none is open.
async fn card_name() -> String {
    js("const n = document.querySelector('#person-card .pc-name'); return n ? n.textContent : '';").await.as_str().unwrap_or_default().to_owned()
}

async fn run() -> bool {
    let mut all = true;
    all &= report("the_mail_page_opens", wait_js("return !!document.querySelector('.mail-page .it');", Duration::from_secs(15)).await, "");

    press(".rail-item", "3", true).await;
    all &= report("ctrl_3_opens_contacts", wait_js("return !!document.querySelector('.contacts-page .cl-row');", Duration::from_secs(10)).await, "");

    let letters = js(
        "const l = [...document.querySelectorAll('.cl-list > *')]; const first = l.findIndex(e => e.classList.contains('cl-row'));
         return document.querySelectorAll('.cl-letter').length > 1 && first > 0 && l[0].classList.contains('cl-letter') && l[0].textContent === 'A';",
    )
    .await;
    all &= report("letters_head_the_list", letters == serde_json::Value::Bool(true), "");

    // The directory: no letters, and what is typed is searched after a pause, without Enter.
    let directory = serde_json::to_string(text(S::Contacts_Directory)).unwrap();
    js(&format!("const r = [...document.querySelectorAll('.cl-source [role=radio]')].find(b => b.textContent === {directory}); if (r) r.click(); return !!r;")).await;
    let hinted = wait_js("return !!document.querySelector('.cl-hint');", Duration::from_secs(5)).await;
    type_into("#contacts-search", "bur").await;
    let found = wait_js(&format!("return !!{} && !document.querySelector('.cl-letter');", row_of("Burak Şahin")), Duration::from_secs(5)).await;
    all &= report("the_directory_is_searched_as_you_type", hinted && found, &format!("hint {hinted}, found {found}"));

    all &= writing().await;
    all &= card().await;
    all &= card_mail().await;
    all &= card_of_an_outsider().await;

    // The probe's own contact goes; nothing else is touched.
    press(".rail-item", "3", true).await;
    let probe = format!("{} {}", PROBE_NAME.0, PROBE_NAME.1);
    let row = row_of(&probe);
    let selected = wait_js(&format!("const r = {row}; if (r) r.click(); return !!r && r.classList.contains('on');"), Duration::from_secs(5)).await;
    let deleted = selected && click("#ct-delete").await;
    let gone = deleted && wait_js(&format!("return !{row} && !!document.querySelector('.cl-row');"), Duration::from_secs(5)).await;
    all &= report("the_probe_contact_is_deleted", gone, &format!("selected {selected}, deleted {deleted}"));
    all &= emptying_a_folder().await;
    all &= deleting_mail().await;
    all
}

/// Delete, and Delete again without a click in between: the focus goes on to the message selected next. The keys go to
/// the focused element, as real ones do.
async fn deleting_mail() -> bool {
    press(".rail-item", "1", true).await;
    let first = wait_js(
        "const r = document.querySelector('.mail-page .it[id^=row-]'); if (r) { r.focus(); r.click(); } return !!r && r.getAttribute('aria-selected') === 'true';",
        Duration::from_secs(8),
    )
    .await;
    let mut steps = Vec::new();
    for _ in 0..3 {
        let id = js("return document.querySelector('.mail-page .it[aria-selected=true]')?.id || '';").await.as_str().unwrap_or_default().to_owned();
        press("", "Delete", false).await;
        let gone = !id.is_empty()
            && wait_js(&format!("return !document.getElementById({});", serde_json::to_string(&id).unwrap()), Duration::from_secs(4)).await;
        let focused = wait_js("const a = document.activeElement; return !!a && a.getAttribute('aria-selected') === 'true' && a.id.startsWith('row-');", Duration::from_secs(2)).await;
        steps.push((gone, focused));
    }
    let mut all = report("delete_goes_on_down_the_list_without_a_click", first && steps == [(true, true); 3], &format!("first {first}, (gone, focused) {steps:?}"));
    // Without the status line under it (as in a loaded list; taken away here, the probe's last step) the Undo bar is as
    // far from the pane's bottom as from its sides.
    let gaps = js(
        "const u = document.querySelector('.list-pane .undo'), p = document.querySelector('.list-pane'); if (!u || !p) return [];
         u.nextElementSibling?.remove();
         const a = u.getBoundingClientRect(), b = p.getBoundingClientRect();
         return [a.left - b.left, b.right - a.right, b.bottom - a.bottom].map(Math.round);",
    )
    .await;
    let gaps: Vec<i64> = gaps.as_array().map(|a| a.iter().filter_map(serde_json::Value::as_i64).collect()).unwrap_or_default();
    let even = gaps.len() == 3 && gaps[0] == gaps[1] && gaps[2] == gaps[0];
    all &= report("the_undo_bar_has_even_gaps", even, &format!("left, right, bottom: {gaps:?}"));
    all
}

/// Sent Items from its menu: asked first, then its mail is in Deleted Items. The inbox's menu does not offer it.
async fn emptying_a_folder() -> bool {
    let menu = |id: &str| {
        format!(
            "const f = document.getElementById('folder-{id}'); if (!f) return null;
             document.querySelector('.menu-scrim')?.click();
             f.dispatchEvent(new MouseEvent('contextmenu', {{ bubbles: true, cancelable: true, clientX: 90, clientY: 200 }}));
             await new Promise(r => setTimeout(r, 400));
             return [...document.querySelectorAll('.folders .menu button')].map(b => b.textContent.trim() + (b.disabled ? ' (kapalı)' : ''));"
        )
    };
    let open = |id: &str| format!("document.getElementById('folder-{id}')?.click(); return true;");
    let count = "return document.querySelectorAll('.mail-page .it[id^=row-]').length;";
    let label = text(S::Folder_Empty);
    let has = |v: &serde_json::Value, label: &str| v.as_array().is_some_and(|a| a.iter().any(|b| b == label));
    press(".rail-item", "1", true).await;
    wait_js("return !!document.querySelector('.mail-page .it[id^=row-]');", Duration::from_secs(8)).await;
    let inbox = js(&menu("inbox")).await;
    let drafts = js(&menu("drafts")).await;
    let mut all = report("the_inbox_and_drafts_are_not_emptied", inbox.is_array() && drafts.is_array() && !has(&inbox, label) && !has(&drafts, label), &format!("{inbox} {drafts}"));

    js(&open("sentitems")).await;
    let had = wait_js("return document.querySelectorAll('.mail-page .it[id^=row-]').length > 0 && document.getElementById('folder-sentitems').getAttribute('aria-selected') === 'true';", Duration::from_secs(5)).await;
    let sent = js(&menu("sentitems")).await;
    let asked = click_button(".folders .menu", label).await
        && wait_js(&format!("return document.body.textContent.includes({});", serde_json::to_string(text(S::Folder_LinuxEmptyMoves)).unwrap()), Duration::from_secs(3)).await;
    let still = js(count).await.as_u64().unwrap_or_default();
    let confirmed = click_button("[role=dialog], [role=alertdialog]", text(S::Folder_EmptyConfirm)).await;
    let empty = wait_js("return document.querySelectorAll('.mail-page .it[id^=row-]').length === 0;", Duration::from_secs(5)).await;
    all &= report("sent_items_is_emptied_after_asking", had && has(&sent, label) && asked && still > 0 && confirmed && empty, &format!("{sent}, asked {asked}, {still} rows before, confirmed {confirmed}, empty {empty}"));
    let again = js(&menu("sentitems")).await;
    all &= report("an_empty_folder_has_nothing_to_empty", has(&again, &format!("{label} (kapalı)")), &again.to_string());
    js("document.querySelector('.menu-scrim')?.click(); document.getElementById('folder-inbox')?.click(); return true;").await;
    wait_js("return !!document.querySelector('.mail-page .it[id^=row-]');", Duration::from_secs(8)).await;
    all
}

/// Adding, editing, deleting and Undo on Kişilerim.
async fn writing() -> bool {
    let mut all = true;
    let mine = serde_json::to_string(text(S::Contacts_Mine)).unwrap();
    js(&format!("const r = [...document.querySelectorAll('.cl-source [role=radio]')].find(b => b.textContent === {mine}); if (r) r.click(); return !!r;")).await;
    // The search typed in the directory stays (as in C#): cleared and searched again with Enter.
    type_into("#contacts-search", "").await;
    press("#contacts-search", "Enter", false).await;
    wait_js("return !!document.querySelector('.cl-letter');", Duration::from_secs(5)).await;

    // Ctrl+N: the dialog, the focus in Ad, Kaydet off until a name.
    press(".cl-list", "n", true).await;
    let opened = wait_js("return !!document.getElementById('contact-dialog') && document.activeElement && document.activeElement.id === 'ctd-given';", Duration::from_secs(5)).await;
    let save = serde_json::to_string(text(S::Common_Save)).unwrap();
    let save_button = format!("[...document.querySelectorAll('#contact-dialog .dialog-buttons button')].find(b => b.textContent === {save})");
    let off = js(&format!("const b = {save_button}; return !!b && b.disabled;")).await == serde_json::Value::Bool(true);
    type_into("#ctd-given", PROBE_NAME.0).await;
    type_into("#ctd-surname", PROBE_NAME.1).await;
    type_into("#ctd-email", "sinama.kisisi@ornek.example").await;
    // A lost answer to the click is asked again; by then the dialog may have saved and closed.
    let saved = click_button("#contact-dialog .dialog-buttons", text(S::Common_Save)).await
        || js("return !document.getElementById('contact-dialog');").await == serde_json::Value::Bool(true);
    let probe = format!("{} {}", PROBE_NAME.0, PROBE_NAME.1);
    let row = row_of(&probe);
    // The focus is back in the list, so its keys (Ctrl+Z, arrows) work without a click.
    let listed = wait_js(
        &format!("return !document.getElementById('contact-dialog') && !!{row} && !!document.activeElement && document.activeElement.id === 'contact-list';"),
        Duration::from_secs(8),
    )
    .await;
    let seen = js(
        "const d = document.getElementById('contact-dialog'); const e = document.querySelector('#contact-dialog .bar.error, .contacts-list .bar.error');
         return (d ? 'dialog open' : 'dialog closed') + ', ' + (e ? e.textContent : 'no error') + ', ' + document.querySelectorAll('.cl-row').length + ' rows';",
    )
    .await;
    all &= report(
        "a_new_contact_is_saved_and_listed",
        opened && off && saved && listed,
        &format!("opened {opened}, off {off}, saved {saved}, listed {listed}, {}", seen.as_str().unwrap_or_default()),
    );

    // Düzenle: the fields filled, Kaydet writes, the same contact stays selected.
    wait_js(&format!("const r = {row}; if (r) r.click(); return !!r && r.classList.contains('on');"), Duration::from_secs(5)).await;
    let editing = click("#ct-edit").await
        && wait_js("const g = document.getElementById('ctd-given'); return !!g && g.value === 'Sınama';", Duration::from_secs(5)).await;
    type_into("#ctd-title-field", "Sınama Unvanı").await;
    click_button("#contact-dialog .dialog-buttons", text(S::Common_Save)).await;
    let updated = serde_json::to_string(text(S::Contacts_Updated)).unwrap();
    let changed = wait_js(
        &format!(
            "const t = document.querySelector('.ct-title'); const s = document.querySelector('.contacts-list .status');
             return !document.getElementById('contact-dialog') && !!t && t.textContent === 'Sınama Unvanı' && !!s && s.textContent === {updated}
               && !!{row} && {row}.classList.contains('on');"
        ),
        Duration::from_secs(8),
    )
    .await;
    all &= report("edit_changes_the_contact", editing && changed, &format!("editing {editing}"));

    // Sil asks nothing; Geri al brings it back selected.
    click("#ct-delete").await;
    let gone = wait_js(&format!("return !{row} && !!document.querySelector('.contacts-list .undo');"), Duration::from_secs(5)).await;
    let undone = click_button(".contacts-list .undo", text(S::Mail_Undo)).await;
    let back = wait_js(&format!("const r = {row}; return !!r && r.classList.contains('on');"), Duration::from_secs(8)).await;
    all &= report("delete_and_undo_bring_it_back", gone && undone && back, &format!("gone {gone}, undone {undone}"));
    all
}

/// The subjects a card lists under "Son yazışmalar", in `scope`.
async fn card_subjects(scope: &str) -> Vec<String> {
    let rows = js(&format!("return [...document.querySelectorAll({} + ' .pc-mail-row .pc-link-name')].map(e => e.textContent);", serde_json::to_string(scope).unwrap())).await;
    rows.as_array().map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_owned)).collect()).unwrap_or_default()
}

/// Searches the mail for `words` and opens the first result's sender's card.
async fn card_of_first(words: &str) -> bool {
    press(".rail-item", "1", true).await;
    type_into("#mail-search", words).await;
    press("#mail-search", "Enter", false).await;
    let person = serde_json::to_string(words.trim_start_matches("from:")).unwrap();
    wait_js(
        &format!(
            "const rows = [...document.querySelectorAll('.mail-page .it[id^=row-]')]; const all = rows.length > 0 && rows.every(r => r.textContent.includes({person}));
             if (all && rows[0].getAttribute('aria-selected') !== 'true') rows[0].click(); return all;"
        ),
        Duration::from_secs(8),
    )
    .await
        && wait_js(&format!("const f = document.getElementById('card-from'); return !!f && f.textContent.includes({person});"), Duration::from_secs(5)).await
        && click("#card-from").await
        && wait_js(
            &format!("const c = document.getElementById('person-card'); return !!c && c.style.visibility === 'visible' && c.dataset.ready === '1' && c.textContent.includes({person});"),
            Duration::from_secs(5),
        )
        .await
}

/// The day's strip and the person's latest messages: one opens in the list, "Tümünü göster" shows all of them.
async fn card_mail() -> bool {
    press(".rail-item", "1", true).await;
    let row = "[...document.querySelectorAll('.mail-page .it')].find(r => r.textContent.includes('Burak Şahin'))";
    wait_js(&format!("const r = {row}; if (r) r.click(); return !!r;"), Duration::from_secs(8)).await;
    wait_js("const f = document.getElementById('card-from'); return !!f && f.textContent.includes('Burak Şahin');", Duration::from_secs(5)).await;
    click("#card-from").await;
    let listed = wait_js("const c = document.getElementById('person-card'); return !!c && c.dataset.ready === '1' && c.querySelectorAll('.pc-mail-row').length > 0;", Duration::from_secs(8)).await;
    // The strip is there until the day ends at 18.
    let strip = js(
        "const s = document.querySelector('#person-card .pc-strip-track'), h = new Date().getHours();
         if (h >= 18) return !s; if (!s) return false;
         const r = s.getBoundingClientRect(); return r.width > 200 && !!s.querySelector('.pc-strip-now') === (h >= 8);",
    )
    .await;
    let mut all = report("the_card_shows_the_day_as_a_strip", strip == serde_json::Value::Bool(true), "");

    let subjects = card_subjects("#person-card").await;
    let first = serde_json::to_string(subjects.first().map(String::as_str).unwrap_or("?")).unwrap();
    click("#person-card .pc-mail-row").await;
    let opened = wait_js(
        &format!(
            "const r = document.querySelector('.mail-page .it[aria-selected=true]'), h = document.querySelector('.msg-head .subject'), p = document.getElementById('mail-items');
             if (document.getElementById('person-card') || !r || !h || !h.textContent.includes({first})) return false;
             const a = r.getBoundingClientRect(), b = p.getBoundingClientRect();
             return document.activeElement === r && a.top >= b.top - 1 && a.bottom <= b.bottom + 1;"
        ),
        Duration::from_secs(8),
    )
    .await;
    all &= report("a_message_on_the_card_opens_in_the_list", listed && opened, &format!("{subjects:?}"));

    click("#card-from").await;
    let asked = click_button("#person-card .pc-mail", text(S::Person_ShowAllMail)).await;
    let shown = wait_js(
        "const rows = [...document.querySelectorAll('.mail-page .it[id^=row-]')], q = document.getElementById('mail-search');
         return !document.getElementById('person-card') && !!q && q.value.startsWith('from:') && rows.length > 0 && rows.every(r => r.textContent.includes('Burak Şahin'));",
        Duration::from_secs(8),
    )
    .await;
    all &= report("show_all_lists_the_persons_messages", asked && shown, &format!("asked {asked}"));
    press("#mail-search", "Escape", false).await;
    wait_js("return document.getElementById('mail-search').value === '';", Duration::from_secs(5)).await;

    // On the Contacts page, whose messages open on the mail page.
    press(".rail-item", "3", true).await;
    let burak = row_of("Burak Şahin");
    let found = wait_js(&format!("const r = {burak}; if (r) r.click(); return !!r;"), Duration::from_secs(8)).await
        && wait_js("return document.querySelectorAll('.contacts-detail .pc-mail-row').length === 3;", Duration::from_secs(8)).await;
    let subjects = card_subjects(".contacts-detail").await;
    let last = serde_json::to_string(subjects.last().map(String::as_str).unwrap_or("?")).unwrap();
    js("[...document.querySelectorAll('.contacts-detail .pc-mail-row')].pop()?.click(); return true;").await;
    let opened = wait_js(
        &format!("const h = document.querySelector('.mail-page .msg-head .subject'), r = document.querySelector('.mail-page .it[aria-selected=true]'); return !!r && !!h && h.textContent.includes({last});"),
        Duration::from_secs(8),
    )
    .await;
    all &= report("the_contacts_page_opens_a_message_too", found && opened, &format!("{subjects:?}"));
    press("#mail-search", "Escape", false).await;
    wait_js("return document.getElementById('mail-search').value === '';", Duration::from_secs(5)).await;
    all & far_down_the_list().await
}

/// An older message opened from the Contacts page, in a list much lower than it first counts on: its row comes into
/// view, and the search box, where typing goes on meanwhile, keeps the keyboard.
async fn far_down_the_list() -> bool {
    press(".rail-item", "3", true).await;
    let kemal = row_of("Kemal Aksoy");
    let found = wait_js(&format!("const r = {kemal}; if (r) r.click(); return !!r;"), Duration::from_secs(8)).await
        && wait_js("return document.querySelectorAll('.contacts-detail .pc-mail-row').length === 2;", Duration::from_secs(8)).await;
    js("const low = document.createElement('style'); low.id = 'probe-low'; low.textContent = '#mail-items{flex:none!important;height:200px!important}'; document.head.append(low);
        new MutationObserver((_, o) => { const q = document.getElementById('mail-search'); if (q) { o.disconnect(); q.focus(); } }).observe(document.body, { childList: true, subtree: true });
        [...document.querySelectorAll('.contacts-detail .pc-mail-row')].pop()?.click(); return true;")
        .await;
    let selected = wait_js("const r = document.querySelector('.mail-page .msg-head .subject'), q = document.getElementById('mail-search'); return !!r && !!q && q.value === '' && r.textContent.includes('Yükleme');", Duration::from_secs(8)).await;
    let in_view = wait_js(
        "const r = document.querySelector('.mail-page .it[aria-selected=true]'), p = document.getElementById('mail-items'); if (!r || !p) return false;
         const a = r.getBoundingClientRect(), b = p.getBoundingClientRect(); return b.height === 200 && p.scrollTop > 0 && a.top >= b.top - 1 && a.bottom <= b.bottom + 1;",
        Duration::from_secs(3),
    )
    .await;
    tokio::time::sleep(Duration::from_millis(700)).await; // the row would have taken the keyboard by now
    let typing = js("return document.activeElement?.id || document.activeElement?.className || '';").await;
    js("document.getElementById('probe-low')?.remove(); return true;").await;
    let kept = typing == serde_json::Value::String("mail-search".into());
    report("a_row_far_down_comes_into_view_and_typing_goes_on", found && selected && in_view && kept, &format!("found {found}, selected {selected}, in view {in_view}, focus {typing}"))
}

/// Someone outside the company: filled in from your contacts, and added to them from the card.
async fn card_of_an_outsider() -> bool {
    const KEMAL: &str = "Kemal Aksoy";
    let quoted = |s: S| serde_json::to_string(text(s)).unwrap();
    let opened = card_of_first(&format!("from:{}", "Kemal")).await;
    let known = js(&format!(
        "const t = document.getElementById('person-card')?.textContent || ''; return t.includes('Satın Alma Müdürü') && t.includes('Denizyolu') && t.includes({}) && !t.includes({});",
        quoted(S::Person_InContacts),
        quoted(S::Contacts_AddToMine)
    ))
    .await;
    let mut all = report("your_contacts_fill_in_an_outsider", opened && known == serde_json::Value::Bool(true), "");
    press("", "Escape", false).await;

    // Taken off your contacts (only in this demo's memory), the card offers to add the person.
    press(".rail-item", "3", true).await;
    let row = row_of(KEMAL);
    wait_js(&format!("const r = {row}; if (r) r.click(); return !!r && r.classList.contains('on');"), Duration::from_secs(8)).await;
    click("#ct-delete").await;
    let gone = wait_js(&format!("return !{row} && !!document.querySelector('.cl-row');"), Duration::from_secs(5)).await;
    let offered = card_of_first("from:Kemal").await && click_button("#person-card .pc-outside", text(S::Contacts_AddToMine)).await;
    let filled = wait_js(
        "const v = (id) => document.getElementById(id)?.value; return !document.getElementById('person-card')
           && v('ctd-given') === 'Kemal' && v('ctd-surname') === 'Aksoy' && v('ctd-email') === 'kemal.aksoy@denizyolu.example' && document.activeElement.id === 'ctd-given';",
        Duration::from_secs(5),
    )
    .await;
    click_button("#contact-dialog .dialog-buttons", text(S::Common_Save)).await;
    let back = wait_js("return !document.getElementById('contact-dialog') && !!document.activeElement && document.activeElement.id === 'card-from';", Duration::from_secs(8)).await;
    click("#card-from").await;
    let added = wait_js(&format!("return (document.getElementById('person-card')?.textContent || '').includes({});", quoted(S::Person_InContacts)), Duration::from_secs(8)).await;
    press("", "Escape", false).await;
    press("#mail-search", "Escape", false).await;
    all &= report("an_outsider_is_added_from_the_card", gone && offered && filled && back && added, &format!("gone {gone}, offered {offered}, filled {filled}, back {back}, added {added}"));
    all
}

/// The floating card: from the reading pane, along the chain, Esc, and "Toplantı ayarla".
async fn card() -> bool {
    let mut all = true;
    press(".rail-item", "1", true).await;
    let row = "[...document.querySelectorAll('.mail-page .it')].find(r => r.textContent.includes('Burak Şahin'))";
    let shown = wait_js(&format!("const r = {row}; if (r) r.click(); return !!r;"), Duration::from_secs(8)).await
        && wait_js("const f = document.getElementById('card-from'); return !!f && f.textContent.includes('Burak Şahin');", Duration::from_secs(5)).await;
    click("#card-from").await;
    let opened = wait_js("const n = document.querySelector('#person-card .pc-name'); return !!n && n.textContent === 'Burak Şahin';", Duration::from_secs(8)).await;
    // Placed by the name, inside the window, and its three buttons on one line.
    let placed = wait_js(
        "const c = document.getElementById('person-card'), a = document.getElementById('card-from');
         if (!c || !a || getComputedStyle(c).visibility !== 'visible') return false;
         const r = c.getBoundingClientRect(), n = a.getBoundingClientRect();
         const tops = [...c.querySelectorAll('.pc-actions button')].map(b => b.offsetTop);
         return r.left >= 0 && r.top >= 0 && r.right <= innerWidth && r.bottom <= innerHeight
           && (r.top >= n.bottom - 1 || r.bottom <= n.top + 1) && Math.abs(r.left - n.left) < 40
           && tops.length === 3 && tops.every(t => t === tops[0]);",
        Duration::from_secs(5),
    )
    .await;
    all &= report("a_name_in_the_reading_pane_opens_its_card", shown && opened && placed, &format!("shown {shown}, opened {opened}, placed {placed}"));

    let manager = wait_js(
        // Asked again when the answer is lost: by then the card may already be Elif's, with no link to her.
        "const n = document.querySelector('#person-card .pc-name'); if (n && n.textContent === 'Elif Yıldız') return true;
         const l = [...document.querySelectorAll('#person-card .pc-link')].find(l => l.textContent.includes('Elif Yıldız')); if (l) { l.focus(); l.click(); } return !!l;",
        Duration::from_secs(5),
    )
    .await;
    let followed = wait_js("const n = document.querySelector('#person-card .pc-name'); return !!n && n.textContent === 'Elif Yıldız';", Duration::from_secs(8)).await;
    all &= report("a_manager_in_the_card_opens_their_card", manager && followed, &card_name().await);

    // To the focused element, as a real key goes: the card must keep the focus after following a name.
    press("", "Escape", false).await;
    let closed = wait_js("return !document.getElementById('person-card') && !!document.activeElement && document.activeElement.id === 'card-from';", Duration::from_secs(5)).await;
    all &= report("esc_closes_the_card_and_focus_returns", closed, "");

    // Opened again, the card never shows the last person (Elif) while the new one loads: every name it showed visible.
    js("window.__cardSeen = [];
        window.__cardObs = new MutationObserver(() => {
          const c = document.getElementById('person-card');
          if (c && c.style.visibility === 'visible') { const n = c.querySelector('.pc-name'); window.__cardSeen.push(n ? n.textContent : ''); }
        });
        window.__cardObs.observe(document.body, { subtree: true, childList: true, attributes: true, characterData: true });
        return true;").await;
    click("#card-from").await;
    wait_js(
        "const c = document.getElementById('person-card'), n = c && c.querySelector('.pc-name');
         return !!n && n.textContent === 'Burak Şahin' && c.style.visibility === 'visible';",
        Duration::from_secs(8),
    )
    .await;
    let seen = js("window.__cardObs.disconnect(); return window.__cardSeen;").await;
    let names: Vec<String> = seen.as_array().map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_owned)).collect()).unwrap_or_default();
    let clean = !names.is_empty() && names.iter().all(|n| n.is_empty() || n == "Burak Şahin");
    all &= report("a_card_opened_again_never_shows_the_last_person", clean, &format!("{names:?}"));
    // Asked again when the answer is lost: by then the card is closed and the dialog open.
    let label = serde_json::to_string(text(S::Person_ScheduleMeeting)).unwrap();
    let asked = wait_js(
        &format!(
            "if (document.getElementById('appt')) return true;
             const b = [...document.querySelectorAll('#person-card .pc-actions button')].find(b => !b.disabled && b.textContent.includes({label}));
             if (b) b.click(); return !!b;"
        ),
        Duration::from_secs(5),
    )
    .await;
    let invited = wait_js(
        "return !document.getElementById('person-card') && !!document.getElementById('appt')
           && [...document.querySelectorAll('#appt .rcp-name')].some(p => p.textContent.includes('Burak Şahin'));",
        Duration::from_secs(8),
    )
    .await;
    press("#appt", "Escape", false).await;
    let dismissed = wait_js("return !document.getElementById('appt');", Duration::from_secs(5)).await;
    all &= report("schedule_meeting_opens_the_event_dialog_with_the_person", asked && invited && dismissed, &format!("asked {asked}, invited {invited}"));
    all
}
