//! The event dialog's date and time fields (C# `CalendarDatePicker` and `TimePicker MinuteIncrement=15
//! ClockIdentifier=24HourClock`): a 150 px date box whose month opens under it, and a list of times.

use super::month::MonthGrid;
use crate::icons::Icon;
use chrono::{Datelike, Local, NaiveDate, NaiveTime};
use dioxus::prelude::*;
use postaci_core::format::mail_format::{parse_day, short_day};
use std::collections::BTreeSet;
use std::rc::Rc;

/// A date: typed ("14.12.2026", "14 Aralık 2026") or picked from the month under the box, which a click opens and
/// Esc or a click elsewhere closes. A typed text that is no date goes back to the date it had (Enter on it does not
/// reach the dialog's Save); an emptied box has none.
#[component]
pub fn DateBox(value: Option<NaiveDate>, label: String, disabled: bool, placeholder: Option<String>, on_change: EventHandler<Option<NaiveDate>>) -> Element {
    let today = Local::now().date_naive();
    let mut open = use_signal(|| false);
    // What is being typed; none while the box shows its date.
    let mut typed = use_signal(|| Option::<String>::None);
    let start = value.unwrap_or(today);
    let mut shown = use_signal(|| (start.year(), start.month()));
    // Whether the typed text was taken: one that is no date is dropped, and the box shows its date again.
    let mut commit = move || {
        let Some(t) = typed.take() else { return true };
        if t.trim().is_empty() {
            on_change.call(None);
        } else if let Some(day) = parse_day(&t) {
            on_change.call(Some(day));
        } else {
            return false;
        }
        true
    };
    let mut show = move |on: bool| {
        if on {
            let day = value.unwrap_or(today);
            shown.set((day.year(), day.month()));
        }
        open.set(on);
    };
    // The short date, as the Windows date picker shows it: the long one does not fit 150 px in English.
    let text = typed.read().clone().unwrap_or_else(|| value.map(short_day).unwrap_or_default());
    let (year, month) = shown();
    rsx! {
        div { class: "datebox",
            input { class: "datebox-input", r#type: "text", value: "{text}", placeholder: placeholder.unwrap_or_default(),
                disabled, "aria-label": "{label}", "aria-haspopup": "grid", "aria-expanded": "{open()}",
                spellcheck: "false", autocomplete: "off",
                oninput: move |e| typed.set(Some(e.value())),
                onclick: move |_| if !disabled { show(true) },
                onblur: move |_| {
                    commit();
                },
                onkeydown: move |e: KeyboardEvent| match e.key() {
                    Key::Enter => {
                        e.prevent_default();
                        // A text that is no date goes back to the date, and the dialog does not save the old one.
                        if !commit() {
                            e.stop_propagation();
                        }
                        show(false);
                    }
                    Key::Escape if open() => {
                        e.stop_propagation();
                        show(false);
                    }
                    _ => {}
                },
            }
            button { class: "datebox-btn", tabindex: "-1", disabled, "aria-label": "{label}", title: "{label}",
                onclick: move |_| show(!open()),
                Icon { name: "calendar-days", size: 14 }
            }
            if open() {
                div { class: "menu-scrim", onclick: move |_| show(false) }
                div { class: "datebox-pop",
                    onkeydown: move |e: KeyboardEvent| match e.key() {
                        Key::Escape => {
                            e.stop_propagation();
                            show(false);
                        }
                        // Enter on a day picks it (its click) and goes no further.
                        Key::Enter => e.stop_propagation(),
                        _ => {}
                    },
                    MonthGrid { year, month, today, selected: value, busy: Rc::new(BTreeSet::new()),
                        on_pick: move |day| {
                            typed.set(None);
                            on_change.call(Some(day));
                            show(false);
                        },
                        on_month: move |m| shown.set(m),
                    }
                }
            }
        }
    }
}

/// A time as "HH:MM".
pub fn hh_mm(t: NaiveTime) -> String {
    t.format("%H:%M").to_string()
}

/// A time picked from `options`.
#[component]
pub fn TimeSelect(value: NaiveTime, options: Vec<NaiveTime>, label: String, #[props(default)] disabled: bool, on_change: EventHandler<NaiveTime>) -> Element {
    rsx! {
        select { class: "timeselect", "aria-label": "{label}", value: hh_mm(value), disabled,
            onchange: move |e| {
                if let Ok(t) = NaiveTime::parse_from_str(&e.value(), "%H:%M") {
                    on_change.call(t);
                }
            },
            for t in options {
                option { key: "{t}", value: hh_mm(t), selected: t == value, {hh_mm(t)} }
            }
        }
    }
}
