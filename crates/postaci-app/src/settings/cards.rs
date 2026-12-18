//! The settings page's building blocks (WinUI `SettingsCard`, `SettingsExpander`, `ToggleSwitch`, `ComboBox`,
//! `InfoBar`): drawn from the core's card data, with the control the section gives each card.

use crate::icons::Icon;
use dioxus::prelude::*;
use postaci_core::strings::{text, S};

/// A switch with Açık/Kapalı beside it; a screen reader hears the card's title.
#[component]
pub fn Toggle(label: String, on: bool, #[props(default)] disabled: bool, on_change: EventHandler<bool>) -> Element {
    let state = text(if on { S::Common_On } else { S::Common_Off });
    rsx! {
        button { class: "sw", role: "switch", "aria-checked": "{on}", "aria-label": "{label}", disabled,
            onclick: move |e| {
                e.stop_propagation();
                on_change.call(!on);
            },
            span { class: "sw-state", "{state}" }
            i {}
        }
    }
}

/// A list of choices (a native select), by index.
#[component]
pub fn Choice(label: String, options: Vec<String>, index: usize, #[props(default)] disabled: bool, on_change: EventHandler<usize>) -> Element {
    rsx! {
        select { class: "timeselect set-select", "aria-label": "{label}", disabled,
            onclick: move |e| e.stop_propagation(),
            onchange: move |e| {
                if let Ok(i) = e.value().parse::<usize>() {
                    on_change.call(i);
                }
            },
            for (i, option) in options.iter().enumerate() {
                option { value: "{i}", selected: i == index, "{option}" }
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BarKind {
    Error,
    Info,
}

/// A bar at the top of the page or under a card: a failure or a success, with a close button or an action.
#[component]
pub fn InfoBar(kind: BarKind, message: String, #[props(default)] action: Option<(String, EventHandler<()>)>, #[props(default)] on_close: Option<EventHandler<()>>) -> Element {
    let (class, icon, role) = match kind {
        BarKind::Error => ("bar error", "triangle-alert", "alert"),
        BarKind::Info => ("bar info", "info", "status"),
    };
    rsx! {
        div { class: "{class}", role: "{role}",
            Icon { name: icon, size: 16 }
            span { class: "grow", "{message}" }
            if let Some((label, act)) = action {
                button { class: "btn", onclick: move |_| act.call(()), "{label}" }
            }
            if let Some(close) = on_close {
                button { class: "icon-btn", title: text(S::Common_Close), "aria-label": text(S::Common_Close), onclick: move |_| close.call(()),
                    Icon { name: "x", size: 14 } }
            }
        }
    }
}
