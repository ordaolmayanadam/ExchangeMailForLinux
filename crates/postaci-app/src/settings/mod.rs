//! The settings page (C# `SettingsPage`): the sections on the left with the search box, the chosen section's cards
//! on the right. Its structure comes from the core (`settings_page::layout`), so the search finds what is drawn.

pub mod about;
pub mod account;
pub mod application;
pub mod auto_replies;
pub mod calendar;
pub mod cards;
pub mod color_set;
pub mod controls;
pub mod extra;
pub mod fonts;
pub mod mail;
pub mod search;

use crate::bind::use_model;
use crate::icons::Icon;
use crate::pages::Shared;
use cards::{BarKind, InfoBar};
use dioxus::prelude::*;
use postaci_core::auto_reply::AutoReplyViewModel;
use postaci_core::preferences::UserPreferences;
use postaci_core::settings_page::layout::{section as section_entries, Card, CardId, CardKind, Entry, LinuxCards, Section};
use postaci_core::settings_view::SettingsViewModel;
use postaci_core::strings::{text, S};
use postaci_core::theme::editor::ColorSetEditor;
use std::collections::HashSet;
use std::rc::Rc;

/// What the page keeps while another page is shown (C# `NavigationCacheMode="Required"`): the section and the open
/// expanders.
#[derive(Clone, Copy, PartialEq)]
pub struct SettingsUi {
    pub section: Signal<Section>,
    pub open: Signal<HashSet<CardId>>,
}

impl SettingsUi {
    /// Needs a Dioxus runtime (a hook).
    pub fn starting_at(section: Section) -> SettingsUi {
        SettingsUi { section: Signal::new(section), open: Signal::new(HashSet::new()) }
    }
}

/// What the cards' controls work on, for one drawing.
#[derive(Clone)]
pub struct Ctx {
    pub settings: Shared<SettingsViewModel>,
    pub auto_reply: Shared<AutoReplyViewModel>,
    pub colors: Shared<ColorSetEditor>,
    pub prefs: Rc<UserPreferences>,
    pub ui: SettingsUi,
    /// The page is drawn dark (the sample and the set list's dots follow it).
    pub dark: bool,
}

/// The Linux cards this app has: starting at login only with its service (not in the demo).
pub fn linux_cards(settings: &SettingsViewModel) -> LinuxCards {
    LinuxCards { start_at_login: settings.can_start_at_login() }
}

#[component]
pub fn SettingsPage(
    settings: Shared<SettingsViewModel>,
    auto_reply: Shared<AutoReplyViewModel>,
    colors: Shared<ColorSetEditor>,
    /// The section shown first when the shell keeps none (tests, previews).
    #[props(default)]
    section: Option<Section>,
    /// Typed in the search box at the start (previews).
    #[props(default)]
    search: Option<String>,
) -> Element {
    let own = use_hook(|| SettingsUi::starting_at(section.unwrap_or(Section::Mail)));
    let ui = try_use_context::<SettingsUi>().unwrap_or(own);
    // The desktop's startup settings can turn starting at login off outside the app: read when the page opens.
    let reread = settings.clone();
    use_hook(move || reread.load_startup());
    let prefs = use_model(settings.preferences());
    let state = use_model(settings.state());
    let saver_error = use_model(settings.saver_error());
    let _reply = use_model(auto_reply.state());
    let _colors = use_model(colors.state());
    let _sets = use_model(colors.library().state());
    let current = (ui.section)();
    // A new section starts at the top.
    use_effect(use_reactive!(|current| {
        let _ = current;
        document::eval("const b = document.getElementById('settings-scroll'); if (b) b.scrollTop = 0;");
    }));
    let system_dark = try_use_context::<crate::theme::SystemDark>().map(|d| (d.0)()).unwrap_or(false);
    let dark = crate::theme::is_dark(prefs.theme, system_dark);
    let ctx = Ctx { settings: settings.clone(), auto_reply: auto_reply.clone(), colors: colors.clone(), prefs: prefs.clone(), ui, dark };
    let account = (settings.account_email(), settings.account_description());
    let on_key = move |e: KeyboardEvent| {
        let mods = e.modifiers();
        let key = e.key().to_string();
        let press = crate::shortcuts::KeyPress { key: &key, ctrl: mods.ctrl(), shift: mods.shift(), alt: mods.alt() };
        if crate::shortcuts::settings(press) == Some(crate::shortcuts::SettingsCommand::FocusSearch) {
            e.prevent_default();
            document::eval("const s = document.getElementById('settings-search'); if (s) { s.focus(); s.select(); }");
        }
    };
    let list_key = move |e: KeyboardEvent| {
        let at = Section::ALL.iter().position(|s| *s == (ui.section)()).unwrap_or(0);
        let next = match e.key() {
            Key::ArrowDown => Some((at + 1).min(Section::ALL.len() - 1)),
            Key::ArrowUp => Some(at.saturating_sub(1)),
            Key::Home => Some(0),
            Key::End => Some(Section::ALL.len() - 1),
            _ => None,
        };
        if let Some(n) = next {
            e.prevent_default();
            let mut s = ui.section;
            s.set(Section::ALL[n]);
            document::eval(&format!("const o = document.getElementById('section-{n}'); if (o) o.focus();"));
        }
    };
    let linux = linux_cards(&settings);
    let entries = section_entries(current, linux);
    let first_group = matches!(entries.first(), Some(Entry::Group(_)));
    let dismiss = settings.clone();
    let closing = settings.clone();
    rsx! {
        div { class: "settings-page", onkeydown: on_key,
            section { class: "set-nav", "data-pane": "sections", "aria-label": text(S::Nav_Settings),
                h1 { {text(S::Nav_Settings)} }
                search::SearchBox { ui, linux, account, initial_query: search }
                div { class: "set-list", role: "listbox", "aria-label": text(S::Nav_Settings), onkeydown: list_key,
                    for (n, s) in Section::ALL.into_iter().enumerate() {
                        button { id: "section-{n}", class: if s == current { "sli on" } else { "sli" }, role: "option",
                            "aria-selected": "{s == current}", tabindex: if s == current { "0" } else { "-1" },
                            onclick: move |_| { let mut sec = ui.section; sec.set(s); },
                            Icon { name: s.icon(), size: 17 }
                            span { {s.list_name()} }
                        }
                    }
                }
            }
            section { class: "pane set-body", "data-pane": "settings", "aria-label": current.title(),
                div { id: "settings-scroll", class: "sc",
                    div { class: "sc-inner",
                        h2 { "aria-live": "polite", {current.title()} }
                        if let Some(error) = saver_error.as_ref() {
                            InfoBar { kind: BarKind::Error, message: error.clone() }
                        }
                        if let Some(error) = state.error_message.clone() {
                            InfoBar { kind: BarKind::Error, message: error, on_close: move |_| closing.dismiss_error() }
                        }
                        if let Some(info) = state.info_message.clone() {
                            InfoBar { kind: BarKind::Info, message: info, on_close: move |_| dismiss.dismiss_info() }
                        }
                        {extra::section_top(current, &ctx)}
                        for (i, entry) in entries.into_iter().enumerate() {
                            {draw_entry(entry, i == 0 && first_group, &ctx)}
                        }
                        {extra::section_bottom(current, &ctx)}
                    }
                }
            }
        }
    }
}

fn draw_entry(entry: Entry, first: bool, ctx: &Ctx) -> Element {
    match entry {
        Entry::Group(title) => rsx! {
            h3 { class: if first { "sg f" } else { "sg" }, {text(title)} }
        },
        Entry::Restart(id) => restart_bar(id, ctx),
        Entry::Card(card) => draw_card(&card, ctx),
    }
}

fn restart_bar(id: CardId, ctx: &Ctx) -> Element {
    let vm = &ctx.settings;
    let message = match id {
        CardId::TitleBar if vm.is_title_bar_restart_needed() => S::Settings_LinuxTitleBarRestartNeeded,
        CardId::Language if vm.is_language_restart_needed() => S::Settings_LanguageRestartNeeded,
        CardId::Interface if vm.is_restart_needed() => S::Settings_FontRestartNeeded,
        _ => return rsx! {},
    };
    let restart = vm.clone();
    rsx! {
        InfoBar { kind: BarKind::Info, message: text(message).to_owned(),
            action: (text(S::Settings_RestartNow).to_owned(), EventHandler::new(move |_| restart.restart())) }
    }
}

fn header_text(card: &Card) -> Option<&'static str> {
    card.header.map(text)
}

fn draw_card(card: &Card, ctx: &Ctx) -> Element {
    if let Some(custom) = extra::custom_card(card, ctx) {
        return custom;
    }
    let title = header_text(card).unwrap_or_default();
    let description = controls::description(card.id, ctx).or_else(|| card.description.map(|d| text(d).to_owned()));
    let control = controls::control(card.id, title, ctx);
    let disabled = controls::disabled(card.id, ctx);
    let anchor = search::card_anchor(card.id);
    let icon = card.icon;
    match card.kind {
        CardKind::Expander => {
            let mut open = ctx.ui.open;
            let id = card.id;
            // The range and the outside reply open with their switch, and a click opens them to look first.
            let is_open = open.read().contains(&id) || extra::opened_by_switch(id, ctx).unwrap_or(false);
            let summary = if is_open { None } else { controls::summary(id, ctx) };
            let class = match (is_open, disabled) {
                (true, _) => "scard exp open",
                (false, true) => "scard exp disabled",
                (false, false) => "scard exp",
            };
            let toggle = move || {
                if disabled {
                    return;
                }
                let mut set = open.write();
                if !set.remove(&id) {
                    set.insert(id);
                }
            };
            let mut click = toggle;
            let mut key = toggle;
            let children: Vec<Card> = card.children.clone();
            let inner = extra::expander_body(id, ctx);
            rsx! {
                div { id: "{anchor}", class: "{class}", role: "button", tabindex: "0", "aria-expanded": "{is_open}", "aria-disabled": "{disabled}",
                    "aria-label": "{title}",
                    onclick: move |_| click(),
                    onkeydown: move |e: KeyboardEvent| {
                        if matches!(e.key(), Key::Enter) || e.key() == Key::Character(" ".into()) {
                            e.prevent_default();
                            key();
                        }
                    },
                    Icon { name: icon, size: 18 }
                    div { class: "sct",
                        b { "{title}" }
                        if let Some(d) = description { small { "{d}" } }
                    }
                    div { class: "sctl",
                        if let Some(s) = summary { span { class: "sum", "{s}" } }
                        // A control in the header works by itself: its clicks and keys do not open or close the card.
                        if let Some(c) = control {
                            span { class: "sctl-own", onclick: move |e| e.stop_propagation(), onkeydown: move |e| e.stop_propagation(), {c} }
                        }
                        span { class: "chev2", Icon { name: "chevron-down", size: 14 } }
                    }
                }
                if is_open {
                    div { class: "sub",
                        for child in children {
                            {draw_row(&child, ctx)}
                        }
                        if let Some(body) = inner { {body} }
                    }
                }
            }
        }
        CardKind::Vertical => rsx! {
            div { id: "{anchor}", class: "scard vertical",
                Icon { name: icon, size: 18 }
                div { class: "sct",
                    b { "{title}" }
                    if let Some(d) = description { small { "{d}" } }
                }
                div { class: "sbody", if let Some(c) = control { {c} } }
            }
        },
        CardKind::Clickable => {
            let act = extra::click(card.id, ctx);
            rsx! {
                button { id: "{anchor}", class: "scard click", onclick: move |_| { if let Some(a) = &act { a.call(()); } },
                    Icon { name: icon, size: 18 }
                    div { class: "sct",
                        b { "{title}" }
                        if let Some(d) = description { small { "{d}" } }
                    }
                    div { class: "sctl", span { class: "chev2", Icon { name: "chevron-right", size: 14 } } }
                }
            }
        }
        CardKind::Plain => rsx! {
            div { id: "{anchor}", class: if disabled { "scard disabled" } else { "scard" },
                Icon { name: icon, size: 18 }
                div { class: "sct",
                    b { "{title}" }
                    if let Some(d) = description { small { "{d}" } }
                }
                div { class: "sctl", if let Some(c) = control { {c} } }
            }
        },
    }
}

/// An inner card of an open expander: its title and control on one row, or (without a title) its content across.
fn draw_row(card: &Card, ctx: &Ctx) -> Element {
    let anchor = search::card_anchor(card.id);
    match header_text(card) {
        Some(title) => {
            let control = controls::control(card.id, title, ctx);
            let description = card.description.map(text);
            rsx! {
                div { id: "{anchor}", class: "srow",
                    div {
                        span { "{title}" }
                        if let Some(d) = description { small { "{d}" } }
                    }
                    div { class: "sctl", if let Some(c) = control { {c} } }
                }
            }
        }
        None => {
            let control = controls::control(card.id, "", ctx);
            rsx! {
                div { id: "{anchor}", class: "srow1", if let Some(c) = control { {c} } }
            }
        }
    }
}
