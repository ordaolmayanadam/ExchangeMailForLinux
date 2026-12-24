//! The command palette (Ctrl+K): a box over the page; what is typed finds commands, folders, settings and people
//! (`postaci_core::palette`). Arrows move, Enter does the chosen line, Esc or a click outside closes it. The shell
//! shows it and carries out what is picked.

use crate::bind::use_model;
use crate::icons::Icon;
use crate::mail::js_string;
use crate::pages::Shared;
use crate::settings::search::marked;
use crate::shortcuts::Page;
use dioxus::prelude::*;
use postaci_core::compose::recipients;
use postaci_core::mail::main::MainViewModel;
use postaci_core::palette::{results, Action, Context, People, Place};
use postaci_core::settings_page::layout::LinuxCards;
use postaci_core::strings::{text, S};
use std::time::Duration;

/// How long typing pauses before the directory is asked, as in the recipient box.
const PEOPLE_DELAY: Duration = Duration::from_millis(300);

/// Takes the keyboard, and remembers where it was.
const TAKE_FOCUS: &str = "window.__paletteBack = document.activeElement; document.getElementById('palette-input')?.focus();";
const GIVE_FOCUS_BACK: &str = "const b = window.__paletteBack; window.__paletteBack = null; if (b && b.isConnected && b !== document.body) b.focus({ preventScroll: true });";

pub fn place_of(page: Page) -> Place {
    match page {
        Page::Mail => Place::Mail,
        Page::Calendar => Place::Calendar,
        Page::Contacts => Place::Contacts,
        Page::Settings => Place::Settings,
    }
}

pub fn page_of(place: Place) -> Page {
    match place {
        Place::Mail => Page::Mail,
        Place::Calendar => Page::Calendar,
        Place::Contacts => Page::Contacts,
        Place::Settings => Page::Settings,
    }
}

/// The keyboard goes back to where it was when the palette opened.
pub fn give_focus_back() {
    document::eval(GIVE_FOCUS_BACK);
}

/// The keyboard goes to an element of the page being opened, once it is drawn (looked for during a second): with the
/// focus on nothing no key would reach the page.
pub fn focus_when_there(selector: &str) {
    let selector = js_string(selector);
    document::eval(&format!(
        "const go = (n) => {{ const e = document.querySelector({selector}); if (e) e.focus({{ preventScroll: true }}); else if (n > 0) setTimeout(() => go(n - 1), 50); }}; setTimeout(() => go(20), 50);"
    ));
}

#[component]
pub fn Palette(
    mail: Shared<MainViewModel>,
    page: Page,
    linux: LinuxCards,
    /// The account card's address and description, for the settings' search.
    account: (String, String),
    on_pick: EventHandler<Action>,
    on_close: EventHandler<()>,
    /// Typed at the start (previews).
    #[props(default)]
    initial_query: Option<String>,
) -> Element {
    let state = use_model(mail.state());
    let mut query = use_signal(|| initial_query.unwrap_or_default());
    // The line the arrows went to; the first one until then. By what it does: lines arriving late do not move it.
    let mut chosen = use_signal(|| Option::<Action>::None);
    let mut people = use_signal(People::default);
    let mut asked_at = use_signal(|| 0u64);

    let typed = query();
    let recent = mail.session().preferences.read(|p| p.recent_move_folders.clone());
    let groups = {
        let people = people.read();
        results(&typed, &Context { place: place_of(page), mail: &state, recent_moves: &recent, linux, account: (&account.0, &account.1), people: &people })
    };
    let all: Vec<Action> = groups.iter().flat_map(|g| &g.items).map(|i| i.action.clone()).collect();
    let count = all.len();
    let at = chosen.read().as_ref().and_then(|c| all.iter().position(|a| a == c)).unwrap_or(0);
    let picked = all.get(at).cloned();

    let ask_people = {
        let mail = mail.clone();
        move |words: String| {
            asked_at += 1;
            let asked = *asked_at.peek();
            let mail = mail.clone();
            spawn(async move {
                tokio::time::sleep(PEOPLE_DELAY).await;
                if *asked_at.peek() != asked {
                    return;
                }
                let words = words.trim().to_owned();
                let found = recipients::suggest(&mail.session().client, &words).await;
                if *asked_at.peek() == asked {
                    people.set(People { asked: words, found });
                }
            });
        }
    };
    let mut ask = ask_people;
    let mut go = {
        let all = all.clone();
        move |to: usize| {
            chosen.set(all.get(to).cloned());
            document::eval(&format!("document.getElementById('palette-item-{to}')?.scrollIntoView({{ block: 'nearest' }});"));
        }
    };
    let on_key = move |e: KeyboardEvent| {
        // Nothing reaches the page while the palette is open.
        e.stop_propagation();
        match e.key() {
            Key::ArrowDown if count > 0 => go((at + 1) % count),
            Key::ArrowUp if count > 0 => go((at + count - 1) % count),
            Key::Enter => {
                if let Some(action) = picked.clone() {
                    on_pick.call(action);
                }
            }
            Key::Escape => on_close.call(()),
            // The box is all there is to stop at.
            Key::Tab => {}
            Key::Character(c) if c.eq_ignore_ascii_case("k") && e.modifiers().ctrl() => on_close.call(()),
            _ => return,
        }
        e.prevent_default();
    };
    let mut n = 0;
    rsx! {
        div { class: "palette-scrim", onmousedown: move |_| on_close.call(()),
            div { class: "palette", role: "dialog", "aria-modal": "true", "aria-label": text(S::Palette_LinuxTitle),
                onmousedown: move |e: MouseEvent| e.stop_propagation(), onkeydown: on_key,
                div { class: "palette-box",
                    Icon { name: "search", size: 18 }
                    input { id: "palette-input", r#type: "text", role: "combobox", placeholder: text(S::Palette_LinuxPlaceholder),
                        "aria-label": text(S::Palette_LinuxPlaceholder), "aria-expanded": "true", "aria-controls": "palette-list",
                        "aria-autocomplete": "list", "aria-activedescendant": "palette-item-{at}", autocomplete: "off", spellcheck: "false",
                        value: "{typed}",
                        onmounted: move |_| { document::eval(TAKE_FOCUS); },
                        oninput: move |e| {
                            query.set(e.value());
                            chosen.set(None);
                            ask(e.value());
                            document::eval("const l = document.getElementById('palette-list'); if (l) l.scrollTop = 0;");
                        } }
                }
                div { id: "palette-list", class: "palette-list", role: "listbox", "aria-label": text(S::Palette_LinuxTitle),
                    for group in groups {
                        div { key: "{group.title:?}", role: "group", "aria-label": text(group.title),
                            div { class: "palette-head", "aria-hidden": "true", {text(group.title)} }
                            for item in group.items {
                                {
                                    let i = n;
                                    n += 1;
                                    let (hovered, clicked) = (item.action.clone(), item.action.clone());
                                    rsx! {
                                        div { key: "{i}", id: "palette-item-{i}", class: if i == at { "palette-item on" } else { "palette-item" }, role: "option",
                                            "aria-selected": "{i == at}",
                                            // The mouse chooses by moving, not by lying where a line scrolls under it.
                                            onmousemove: move |_| if i != at { chosen.set(Some(hovered.clone())) },
                                            onclick: move |_| on_pick.call(clicked.clone()),
                                            Icon { name: item.icon, size: 16 }
                                            span { class: "palette-title", {marked(&item.title, &item.marks)} }
                                            span { class: "palette-detail", "{item.detail}" }
                                            if !item.keys.is_empty() {
                                                span { class: "keys", for k in item.keys.iter() { kbd { "{k}" } } }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
