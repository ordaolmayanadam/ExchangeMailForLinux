//! The month as a list (C# `CalendarPage.xaml`'s `AgendaList`): the events under their days' names; each row has its
//! status strip, its time, the subject, the place and, for a meeting, your answer. Nothing to show: a faint calendar
//! over "Etkinlik yok".

use super::grid::{status_class, use_minute};
use crate::icons::Icon;
use crate::pages::Shared;
use dioxus::prelude::*;
use postaci_core::calendar::format::{AttendanceKind, TimeStatus};
use postaci_core::calendar::view_model::{CalendarState, CalendarViewModel};
use postaci_core::strings::{text, S};
use std::rc::Rc;

/// The dot before whether a meeting's time is free: green when free, amber on a conflict, gray once it is over.
pub fn time_dot(status: &TimeStatus) -> &'static str {
    if status.is_over() {
        "st-dot over"
    } else if status.is_free() {
        "st-dot free"
    } else {
        "st-dot conflict"
    }
}

/// The class that colors an answer's dot: accepted, tentative, no answer, declined.
pub fn attendance_class(kind: AttendanceKind) -> &'static str {
    match kind {
        AttendanceKind::Accepted => "accepted",
        AttendanceKind::Tentative => "tentative",
        AttendanceKind::NoResponse => "noresponse",
        AttendanceKind::Declined => "declined",
    }
}

#[component]
pub fn AgendaList(calendar: Shared<CalendarViewModel>, state: Rc<CalendarState>) -> Element {
    let tick = use_minute(&calendar);
    let _ = tick();
    let now = calendar.session().clock.now();
    let zone = now.timezone();
    if state.is_empty() {
        return rsx! {
            div { class: "empty",
                div { class: "empty-tile", Icon { name: "calendar-days", size: 28 } }
                p { class: "muted", {text(S::Calendar_NoEvents)} }
            }
        };
    }
    rsx! {
        div { class: "al", role: "list",
            for (header, rows) in state.days(now.date_naive()) {
                div { key: "{header}", class: "al-group", role: "group", "aria-label": "{header}",
                    div { class: "al-day", role: "heading", "aria-level": "2", "{header}" }
                    for i in rows {
                        {
                            let entry = &state.events[i];
                            let on = state.selected.as_deref() == Some(entry.event.item_id.id.as_str());
                            let id = entry.event.item_id.id.clone();
                            let pick = calendar.clone();
                            rsx! {
                                button { key: "{id}", class: if on { "al-row on" } else { "al-row" }, role: "listitem",
                                    "aria-current": "{on}", "aria-label": entry.accessible_name(&now), style: "opacity:{entry.opacity(&now)}",
                                    onclick: move |_| { let c = pick.clone(); let id = id.clone(); spawn(async move { c.select(Some(&id)).await; }); },
                                    span { class: "al-strip {status_class(entry.status())}" }
                                    span { class: "al-time", {entry.time_text(zone)} }
                                    span { class: "al-text",
                                        b { {entry.subject()} }
                                        if entry.has_location() { small { class: "muted", {entry.location().to_owned()} } }
                                        if entry.has_response_line() { small { class: "faint", {entry.response_text()} } }
                                        if let Some(kind) = entry.response_kind() {
                                            span { class: "att-pill", span { class: "att-dot {attendance_class(kind)}" } small { {entry.response_text()} } }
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
