//! The color set (C# `SettingsPage.ColorSet.cs`, `ColorSetSwatches.cs`): the set list with each set's four dots,
//! and the panel under it: a sample in this page's theme, a light and a dark swatch for every color (each opens a
//! picker with a readability note), and Import, Export, Delete. While the picker moves only the swatch and the sample
//! change; the set, and with it every window, follows once the picker rests or closes.

use super::cards::{BarKind, InfoBar};
use crate::bind::use_model;
use crate::compose::dialogs::{Choice, ChoiceDialog};
use crate::icons::Icon;
use crate::pages::Shared;
use dioxus::prelude::*;
use postaci_core::strings::{fmt, text, S};
use postaci_core::theme::editor::{label, ColorSetEditor};
use postaci_core::theme::{default_palette, Palette, KEYS, KEY_GROUPS, SHARED};
use std::time::Duration;

/// How long the picker rests before the set takes the color.
const PICKER_REST: Duration = Duration::from_millis(300);

/// A color typed as hex: `#RRGGBB`, or `#RRGGBBAA` where transparency is allowed; uppercase, a fully opaque alpha
/// left out. None for anything else, which the picker does not apply.
pub fn parse_hex(typed: &str, alpha: bool) -> Option<String> {
    let t = typed.trim();
    let digits = t.strip_prefix('#').unwrap_or(t);
    if !digits.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let digits = digits.to_ascii_uppercase();
    match digits.len() {
        6 => Some(format!("#{digits}")),
        8 if alpha && digits.ends_with("FF") => Some(format!("#{}", &digits[..6])),
        8 if alpha => Some(format!("#{digits}")),
        _ => None,
    }
}

/// The picker's color not yet given to the set. The color it opened with is no change: the desktop's picker may
/// report it, and an unset accent must not become set by opening and closing the picker.
#[derive(Debug, Clone, PartialEq)]
pub struct PickerState {
    /// The set's color as last applied (None: the default accent).
    applied: Option<String>,
    pending: Option<Option<String>>,
}

impl PickerState {
    pub fn new(applied: Option<String>) -> PickerState {
        PickerState { applied, pending: None }
    }

    /// A color shown in the picker; false when it is the applied one and nothing is pending (nothing to show).
    pub fn preview(&mut self, value: Option<String>) -> bool {
        if self.pending.is_none() && value == self.applied {
            return false;
        }
        self.pending = Some(value);
        true
    }

    /// The color to give the set, if any; it becomes the applied one.
    pub fn take(&mut self) -> Option<Option<String>> {
        let value = self.pending.take()?;
        self.applied = value.clone();
        Some(value)
    }
}

/// The alpha of `#RRGGBBAA` as a percentage; 100 for `#RRGGBB`.
fn opacity(hex: &str) -> u32 {
    hex.get(7..9).and_then(|a| u32::from_str_radix(a, 16).ok()).map_or(100, |a| (a * 100 + 127) / 255)
}

fn with_opacity(hex: &str, percent: u32) -> String {
    let base = &hex[..7.min(hex.len())];
    match percent.min(100) {
        100 => base.to_owned(),
        p => format!("{base}{:02X}", (p * 255 + 50) / 100),
    }
}

/// A color being picked: shown in its swatch and in the sample before the set has it.
pub type Preview = Option<(&'static str, bool, Option<String>)>;

/// The color a swatch shows: the one being picked, the set's, or for an unset accent the default one.
fn shown(set: &Palette, preview: &Preview, key: &str, dark: bool) -> String {
    if let Some((k, d, value)) = preview
        && *k == key
        && *d == dark
    {
        return value.clone().unwrap_or_else(|| default_palette().values(dark)[key].clone());
    }
    set.values(dark).get(key).cloned().unwrap_or_default()
}

/// The set's accent (the default one when it has none) and its busy, tentative and away colors.
fn dots(set: &Palette, dark: bool) -> Element {
    let values = set.values(dark);
    let colors: Vec<String> = ["accent", "statusBusy", "statusTentative", "statusAway"].iter().map(|k| values.get(*k).cloned().unwrap_or_default()).collect();
    rsx! {
        span { class: "dots", "aria-hidden": "true",
            for c in colors { span { class: "dot", style: "background:{c}" } }
        }
    }
}

/// The set list (C# `ColorSetBox`): its own list box, as the dots do not fit a native one. Arrows move, Enter chooses,
/// Esc closes; the focus goes back to the button.
#[component]
pub fn ColorSetBox(colors: Shared<ColorSetEditor>, dark: bool, #[props(default)] initially_open: bool) -> Element {
    let library = use_model(colors.library().state());
    let mut open = use_signal(|| initially_open);
    let sets = library.sets.clone();
    let current = library.current.name.clone();
    let at = sets.iter().position(|s| s.name == current).unwrap_or(0);
    let mut active = use_signal(|| at);
    let count = sets.len();
    let mut close = move || {
        open.set(false);
        document::eval("document.getElementById('color-set-button')?.focus();");
    };
    let names: Vec<String> = sets.iter().map(|s| s.name.clone()).collect();
    let choosing = colors.clone();
    let choose = move |name: &str| {
        choosing.select(name);
        close();
    };
    let on_key = {
        let names = names.clone();
        let mut choose = choose.clone();
        move |e: KeyboardEvent| {
            e.stop_propagation();
            match e.key() {
                Key::ArrowDown => {
                    e.prevent_default();
                    active.set((active() + 1).min(count.saturating_sub(1)));
                }
                Key::ArrowUp => {
                    e.prevent_default();
                    active.set(active().saturating_sub(1));
                }
                Key::Home => active.set(0),
                Key::End => active.set(count.saturating_sub(1)),
                Key::Enter => {
                    e.prevent_default();
                    if let Some(name) = names.get(active()) {
                        choose(name);
                    }
                }
                Key::Escape => close(),
                _ => {}
            }
        }
    };
    let active_id = format!("color-set-{}", active());
    rsx! {
        div { class: "csb anchor", onclick: move |e| e.stop_propagation(), onkeydown: move |e| e.stop_propagation(),
            button { id: "color-set-button", class: "timeselect csb-button", "aria-haspopup": "listbox", "aria-expanded": "{open()}",
                "aria-label": text(S::Settings_ColorSet),
                onclick: move |_| {
                    active.set(at);
                    open.set(!open());
                },
                {dots(&library.current, dark)}
                span { class: "csb-name", "{current}" }
                Icon { name: "chevron-down", size: 12 }
            }
            if open() {
                div { class: "menu-scrim", onclick: move |_| open.set(false) }
                div { class: "menu below csb-list", role: "listbox", tabindex: "0", "aria-label": text(S::Settings_ColorSet),
                    "aria-activedescendant": "{active_id}", onkeydown: on_key,
                    onmounted: move |e| async move { let _ = e.set_focus(true).await; },
                    for (i, set) in sets.iter().enumerate() {
                        {
                            let name = set.name.clone();
                            let class = if i == active() { "csb-option on" } else { "csb-option" };
                            rsx! {
                                div { id: "color-set-{i}", class: "{class}", role: "option", "aria-selected": "{set.name == current}",
                                    onclick: {
                                        let mut choose = choose.clone();
                                        move |_| choose(&name)
                                    },
                                    {dots(set, dark)}
                                    span { "{set.name}" }
                                    if set.name == current { Icon { name: "check", size: 14 } }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// The sample strip: a button in the accent, the three status labels as the calendar draws them, the importance mark,
/// the dark message page, then a small Linux panel: background, panel, text, muted text and the selection.
fn sample(set: &Palette, preview: &Preview, dark: bool) -> Element {
    let c = |key: &str, d: bool| shown(set, preview, key, d);
    let vars = [
        ("accent", c("accent", dark)),
        ("on-accent", c("onAccent", dark)),
        ("busy", c("statusBusy", dark)),
        ("tentative", c("statusTentative", dark)),
        ("away", c("statusAway", dark)),
        ("importance", c("importance", dark)),
        ("page", c("messageBackground", true)),
        ("page-text", c("messageText", true)),
        ("bg", c("bgBase", dark)),
        ("bg-a", c("bgA", dark)),
        ("panel", c("panelSolid", dark)),
        ("edge", c("panelEdge", dark)),
        ("text", c("text", dark)),
        ("muted", c("muted", dark)),
        ("selection", c("selection", dark)),
    ];
    let style: String = vars.iter().map(|(k, v)| format!("--sample-{k}:{v};")).collect();
    rsx! {
        div { class: "cs-sample", style: "{style}", "aria-hidden": "true",
            span { class: "cs-button", {text(S::Settings_ColorSampleButton)} }
            span { class: "cs-status busy", {text(S::Settings_ColorStatusBusy)} }
            span { class: "cs-status tentative", {text(S::Settings_ColorStatusTentative)} }
            span { class: "cs-status away", {text(S::Settings_ColorStatusAway)} }
            span { class: "cs-importance", Icon { name: "triangle-alert", size: 16 } }
            span { class: "cs-page", {text(S::Settings_ColorSampleDarkPage)} }
            span { class: "cs-panel",
                span { class: "cs-panel-inner",
                    b { {text(S::Settings_LinuxColorSamplePanel)} }
                    span { class: "cs-muted", {postaci_core::app_info::NAME} }
                    span { class: "cs-selected", {text(S::Settings_ColorSampleButton)} }
                }
            }
        }
    }
}

/// The panel under the set list.
#[component]
pub fn ColorSetPanel(colors: Shared<ColorSetEditor>, dark: bool) -> Element {
    let state = use_model(colors.state());
    let _library = use_model(colors.library().state());
    let preview = use_signal(|| Preview::None);
    let mut picking = use_signal(|| Option::<(&'static str, bool)>::None);
    let mut deleting = use_signal(|| false);
    let set = colors.selected();
    let dismiss = colors.clone();
    let (importing, exporting, deleted) = (colors.clone(), colors.clone(), colors.clone());
    let name = set.name.clone();
    let groups: Vec<(S, Vec<&'static str>)> = KEY_GROUPS.iter().map(|(t, keys)| (*t, keys.to_vec())).collect();
    rsx! {
        div { class: "cs-panel-body",
            if let Some(error) = state.error.clone() {
                InfoBar { kind: BarKind::Error, message: error, on_close: move |_| dismiss.dismiss_error() }
            }
            {sample(&set, &preview(), dark)}
            div { class: "cs-grid", role: "group", "aria-label": text(S::Settings_ColorSet),
                span {}
                span { class: "cs-head", {text(S::Settings_ColorSetLight)} }
                span { class: "cs-head", {text(S::Settings_ColorSetDark)} }
                for (title, keys) in groups {
                    h4 { class: "cs-group", {text(title)} }
                    for key in keys {
                        span { class: "cs-label", {label(key)} }
                        for d in [false, true] {
                            {
                                let color = shown(&set, &preview(), key, d);
                                let unset = key == "accent" && set.get(d, key).is_none() && preview().is_none_or(|(k, pd, _)| k != key || pd != d);
                                let tip = if unset { text(S::Settings_ColorWindowsAccent).to_owned() } else { color.clone() };
                                let theme = text(if d { S::Settings_ColorSetDark } else { S::Settings_ColorSetLight });
                                rsx! {
                                    button { id: "swatch-{key}-{d}", class: "swatch-btn", title: "{tip}", "aria-label": "{label(key)}, {theme}",
                                        "aria-expanded": "{picking() == Some((key, d))}",
                                        onclick: move |_| picking.set(if picking() == Some((key, d)) { None } else { Some((key, d)) }),
                                        span { class: "swatch", style: "background:{color}" }
                                    }
                                }
                            }
                        }
                        if let Some((k, d)) = picking() && k == key {
                            div { class: "cs-picker-row",
                                ColorPicker { key: "{k}-{d}", colors: colors.clone(), color_key: key, dark: d, preview,
                                    on_close: move |_| {
                                        picking.set(None);
                                        document::eval(&format!("document.getElementById('swatch-{k}-{d}')?.focus();"));
                                    } }
                            }
                        }
                    }
                }
            }
            div { class: "cs-buttons",
                button { class: "btn",
                    onclick: move |_| {
                        let colors = importing.clone();
                        spawn(async move {
                            let picked = rfd::AsyncFileDialog::new().add_filter(text(S::Settings_ColorSet), &["json"]).pick_file().await;
                            if let Some(file) = picked {
                                colors.import(file.path());
                            }
                        });
                    },
                    {text(S::Settings_ColorSetImport)} }
                button { class: "btn",
                    onclick: move |_| {
                        let colors = exporting.clone();
                        spawn(async move {
                            let name = colors.selected().name;
                            if let Some(path) = crate::desktop::save_file_dialog(&format!("{name}.json")).await {
                                colors.export(&path);
                            }
                        });
                    },
                    {text(S::Settings_ColorSetExport)} }
                if colors.can_delete() {
                    button { class: "btn", onclick: move |_| deleting.set(true), {text(S::Settings_ColorSetDelete)} }
                }
            }
        }
        if deleting() {
            ChoiceDialog { title: text(S::Settings_ColorSetDelete).to_owned(), question: fmt(S::Settings_ColorSetDeleteConfirm, &[&name]),
                primary: text(S::Settings_ColorSetDelete).to_owned(), secondary: None,
                on_answer: move |answer| {
                    deleting.set(false);
                    if answer == Choice::Primary {
                        deleted.delete();
                    }
                } }
        }
    }
}

/// The picker under a swatch: the hex box, the desktop's picker, the opacity (only for the keys Windows does not
/// read), the readability note and, for the accent, "Varsayılan vurguyu kullan". Esc or a click outside closes it.
#[component]
pub fn ColorPicker(colors: Shared<ColorSetEditor>, color_key: &'static str, dark: bool, preview: Signal<Preview>, on_close: EventHandler<()>) -> Element {
    let key = color_key;
    let alpha = KEYS.iter().position(|k| *k == key).is_some_and(|i| i >= SHARED);
    let start = colors.selected().get(dark, key).map(str::to_owned);
    let mut state = use_signal(|| PickerState::new(start.clone()));
    let current = shown(&colors.selected(), &preview(), key, dark);
    let mut typed = use_signal(|| Option::<String>::None);
    let mut invalid = use_signal(|| false);
    let mut rests = use_signal(|| 0u32);
    let note = colors.note(key, dark, Some(&current));
    let mut preview = preview;

    let committing = colors.clone();
    let commit = move || {
        if let Some(value) = state.write().take() {
            committing.set_color(key, dark, value.as_deref());
        }
        preview.set(None);
    };
    let show = {
        let commit = commit.clone();
        move |value: Option<String>| {
            if !state.write().preview(value.clone()) {
                return;
            }
            preview.set(Some((key, dark, value)));
            let n = rests() + 1;
            rests.set(n);
            let mut commit = commit.clone();
            spawn(async move {
                tokio::time::sleep(PICKER_REST).await;
                if rests() == n {
                    commit();
                }
            });
        }
    };
    let mut close = {
        let mut commit = commit.clone();
        move || {
            rests.set(rests() + 1);
            commit();
            on_close.call(());
        }
    };
    let theme = text(if dark { S::Settings_ColorSetDark } else { S::Settings_ColorSetLight });
    let title = format!("{} · {theme}", label(key));
    let hex_text = typed().unwrap_or_else(|| current.clone());
    let base = current.get(..7).unwrap_or("#000000").to_owned();
    let percent = opacity(&current);
    let hex_class = if invalid() { "set-text hex invalid" } else { "set-text hex" };
    let placeholder = if alpha { "#RRGGBBAA" } else { "#RRGGBB" };
    let (mut s1, mut s2, mut s3, mut s4) = (show.clone(), show.clone(), show.clone(), show.clone());
    let mut closing = close.clone();
    let accent_commit = commit.clone();
    let (note_class, note_icon) = match &note {
        Some(n) if n.ok => ("cp-note ok", "check"),
        _ => ("cp-note warn", "triangle-alert"),
    };
    rsx! {
        div { class: "menu-scrim", onclick: move |_| closing() }
        div { class: "color-picker", role: "dialog", "aria-label": "{title}",
            onkeydown: move |e: KeyboardEvent| {
                if e.key() == Key::Escape {
                    e.stop_propagation();
                    close();
                }
            },
            b { "{title}" }
            div { class: "cp-line",
                input { class: "{hex_class}", r#type: "text", value: "{hex_text}", "aria-label": "{title}", "aria-invalid": "{invalid()}",
                    placeholder, spellcheck: "false", maxlength: "9",
                    onmounted: move |e| async move { let _ = e.set_focus(true).await; },
                    oninput: move |e| {
                        let value = e.value();
                        match parse_hex(&value, alpha) {
                            Some(color) => {
                                invalid.set(false);
                                s1(Some(color));
                            }
                            None => invalid.set(true),
                        }
                        typed.set(Some(value));
                    },
                    onblur: move |_| {
                        typed.set(None);
                        invalid.set(false);
                    } }
                input { class: "cp-desktop", r#type: "color", value: "{base}", title: text(S::Settings_LinuxColorDesktopPicker),
                    "aria-label": text(S::Settings_LinuxColorDesktopPicker),
                    oninput: move |e| {
                        if let Some(color) = parse_hex(&e.value(), false) {
                            typed.set(None);
                            invalid.set(false);
                            s2(Some(with_opacity(&color, percent)));
                        }
                    } }
            }
            if alpha {
                label { class: "cp-line cp-opacity",
                    span { {text(S::Settings_LinuxColorOpacity)} }
                    input { r#type: "range", min: "0", max: "100", step: "1", value: "{percent}",
                        oninput: {
                            let base = base.clone();
                            move |e: FormEvent| {
                                if let Ok(p) = e.value().parse::<u32>() {
                                    typed.set(None);
                                    s3(Some(with_opacity(&base, p)));
                                }
                            }
                        } }
                    span { class: "muted", "{percent} %" }
                }
            }
            if let Some(note) = note {
                div { class: note_class, role: "status",
                    Icon { name: note_icon, size: 14 }
                    span { "{note.text}" }
                }
            }
            if key == "accent" {
                button { class: "btn",
                    onclick: move |_| {
                        typed.set(None);
                        s4(None);
                        rests.set(rests() + 1);
                        let mut commit = accent_commit.clone();
                        commit();
                    },
                    {text(S::Settings_ColorUseWindowsAccent)} }
            }
        }
    }
}
