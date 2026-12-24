//! "Ayar ara" (C# `SettingsPage.Sections.cs`): the results open under the box as one types; arrows move, Enter opens
//! the chosen one (or the first), Esc closes the list. Opening one shows its section, opens its expander, and
//! brings the card into view a fifth from the top with the focus on it.

use super::SettingsUi;
use crate::icons::Icon;
use dioxus::prelude::*;
use postaci_core::settings_page::layout::LinuxCards;
use postaci_core::settings_page::search::{search, SearchResult};
use postaci_core::strings::{text, S};

/// The element id of a card, which the search scrolls to.
pub fn card_anchor(id: postaci_core::settings_page::layout::CardId) -> String {
    format!("card-{id:?}")
}

/// The element id of a shortcut row.
pub fn shortcut_anchor(n: usize) -> String {
    format!("shortcut-{n}")
}

/// Shows the result's setting: its section, its expander, then the card in view with the focus on it.
pub fn open(ui: SettingsUi, result: &SearchResult) {
    let mut ui = ui;
    ui.section.set(result.section);
    if let Some(parent) = result.parent {
        ui.open.write().insert(parent);
    }
    let target = result.shortcut.map_or_else(|| card_anchor(result.card), shortcut_anchor);
    spawn(async move {
        // After the section is drawn.
        tokio::time::sleep(std::time::Duration::from_millis(30)).await;
        let script = format!(
            // From another page (the command palette) the page itself is still to be drawn: looked for during a second.
            "const go = (n) => {{
             const el = document.getElementById({target:?}); const box = document.getElementById('settings-scroll');
             if (!el || !box) {{ if (n > 0) setTimeout(() => go(n - 1), 50); return; }}
             {{
               const top = el.getBoundingClientRect().top - box.getBoundingClientRect().top + box.scrollTop;
               box.scrollTo({{ top: Math.max(0, top - box.clientHeight * 0.2), behavior: 'smooth' }});
               if (!el.hasAttribute('tabindex')) el.setAttribute('tabindex', '-1');
               el.focus({{ preventScroll: true }});
             }} }}; go(20);"
        );
        document::eval(&script);
    });
}

/// The words of the result's title, the searched parts marked.
pub(crate) fn marked(header: &str, marks: &[(usize, usize)]) -> Element {
    let chars: Vec<char> = header.chars().collect();
    let mut parts: Vec<(String, bool)> = Vec::new();
    let mut at = 0;
    for &(start, len) in marks {
        if start > at {
            parts.push((chars[at..start].iter().collect(), false));
        }
        let end = (start + len).min(chars.len());
        parts.push((chars[start.min(end)..end].iter().collect(), true));
        at = end;
    }
    if at < chars.len() {
        parts.push((chars[at..].iter().collect(), false));
    }
    rsx! {
        for (part, is_mark) in parts {
            if is_mark { mark { "{part}" } } else { span { "{part}" } }
        }
    }
}

#[component]
pub fn SearchBox(ui: SettingsUi, linux: LinuxCards, account: (String, String), #[props(default)] initial_query: Option<String>) -> Element {
    let mut query = use_signal(|| initial_query.unwrap_or_default());
    let mut chosen = use_signal(|| Option::<usize>::None);
    let q = query();
    let results = if q.trim().is_empty() { Vec::new() } else { search(&q, linux, (&account.0, &account.1)) };
    let open_list = !q.trim().is_empty();
    let count = results.len();
    let picked = results.clone();
    let mut pick = move |r: &SearchResult| {
        open(ui, r);
        query.set(String::new());
        chosen.set(None);
    };
    let on_key = move |e: KeyboardEvent| match e.key() {
        Key::ArrowDown if count > 0 => {
            e.prevent_default();
            chosen.set(Some(chosen().map_or(0, |i| (i + 1) % count)));
        }
        Key::ArrowUp if count > 0 => {
            e.prevent_default();
            chosen.set(Some(chosen().map_or(count - 1, |i| (i + count - 1) % count)));
        }
        Key::Enter => {
            e.prevent_default();
            if let Some(r) = picked.get(chosen().unwrap_or(0)) {
                pick(r);
            }
        }
        Key::Escape => {
            query.set(String::new());
            chosen.set(None);
        }
        _ => {}
    };
    let active = chosen().map(|i| format!("settings-result-{i}"));
    rsx! {
        div { class: "search set-search", role: "combobox", "aria-expanded": "{open_list}", "aria-owns": "settings-results",
            Icon { name: "search", size: 14 }
            input { id: "settings-search", r#type: "search", placeholder: text(S::Settings_Search), "aria-label": text(S::Settings_Search),
                "aria-controls": "settings-results", "aria-activedescendant": active, value: "{q}", autocomplete: "off",
                oninput: move |e| {
                    query.set(e.value());
                    chosen.set(None);
                },
                onkeydown: on_key }
            if open_list {
                div { id: "settings-results", class: "set-results", role: "listbox", "aria-label": text(S::Settings_Search),
                    if results.is_empty() {
                        div { class: "set-result empty", role: "option", "aria-disabled": "true", {text(S::Settings_SearchNoResults)} }
                    }
                    for (i, r) in results.into_iter().enumerate() {
                        {
                            let spoken = [r.header.clone(), r.path.clone(), r.keys.join("+")].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(", ");
                            let class = if chosen() == Some(i) { "set-result on" } else { "set-result" };
                            let this = r.clone();
                            rsx! {
                                div { id: "settings-result-{i}", class: "{class}", role: "option", "aria-selected": "{chosen() == Some(i)}", "aria-label": "{spoken}",
                                    onmousedown: move |e| {
                                        e.prevent_default();
                                        pick(&this);
                                    },
                                    Icon { name: r.icon, size: 16 }
                                    div { class: "set-result-text",
                                        div { class: "set-result-title", {marked(&r.header, &r.marks)} }
                                        if !r.path.is_empty() { div { class: "set-result-path", "{r.path}" } }
                                    }
                                    if !r.keys.is_empty() {
                                        span { class: "keys", for k in r.keys.iter() { kbd { "{k}" } } }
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
