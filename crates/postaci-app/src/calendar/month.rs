//! The small month of the calendar's left column (C# `CalendarPage`'s `CalendarView` and `CalendarPage.BusyDays`):
//! ‹ the month ›, the short day names and six weeks; the days of the months around it fainter, today in the accent's
//! circle, the shown day framed, and a dot under each day with events. A day goes to it; the arrows change the month.

use crate::bind::use_model;
use crate::icons::Icon;
use crate::pages::Shared;
use dioxus::prelude::*;
use postaci_core::calendar::month::{first_day_of_week, month_grid, weekday_headers};
use postaci_core::calendar::view_model::CalendarViewModel;
use postaci_core::format::mail_format::{day_month_year, month_year};
use postaci_core::strings::{text, S};
use chrono::Datelike;

#[component]
pub fn MiniMonth(calendar: Shared<CalendarViewModel>) -> Element {
    let state = use_model(calendar.state());
    let first_day = first_day_of_week();
    let (year, month) = state.shown_month;
    let today = calendar.session().clock.now().date_naive();
    // The busy days of the month shown first; the arrows and the agenda ask for the others.
    let first = calendar.clone();
    use_hook(move || spawn(async move { first.show_month(year, month).await }));
    let days = month_grid(year, month, first_day);
    let (back, forward) = (calendar.clone(), calendar.clone());
    rsx! {
        div { class: "mm",
            div { class: "mm-head",
                span { class: "mm-title", "aria-live": "polite", {month_year(year, month)} }
                button { class: "icon-btn", title: text(S::Calendar_Previous), "aria-label": text(S::Calendar_Previous),
                    onclick: move |_| { let c = back.clone(); spawn(async move { c.previous_month().await }); },
                    Icon { name: "chevron-left", size: 16 } }
                button { class: "icon-btn", title: text(S::Calendar_Next), "aria-label": text(S::Calendar_Next),
                    onclick: move |_| { let c = forward.clone(); spawn(async move { c.next_month().await }); },
                    Icon { name: "chevron-right", size: 16 } }
            }
            div { class: "mm-grid", role: "grid", "aria-label": "{month_year(year, month)}",
                div { class: "mm-row", role: "row",
                    for name in weekday_headers(first_day) {
                        span { class: "mm-wd", role: "columnheader", "{name}" }
                    }
                }
                for week in days.chunks(7) {
                    div { class: "mm-row", role: "row",
                        for day in week.iter().copied() {
                            {
                                let mut class = String::from("mm-day");
                                if day.month() != month { class.push_str(" out"); }
                                if day == today { class.push_str(" today"); }
                                if day == state.anchor { class.push_str(" sel"); }
                                let busy = state.busy_days.contains(&day);
                                let go = calendar.clone();
                                rsx! {
                                    button { key: "{day}", class: "{class}", role: "gridcell", "aria-label": day_month_year(day),
                                        "aria-selected": "{day == state.anchor}",
                                        onclick: move |_| { let c = go.clone(); spawn(async move { c.go_to_day(day).await }); },
                                        span { class: "mm-num", "{day.day()}" }
                                        if busy { span { class: "mm-dot" } }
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
