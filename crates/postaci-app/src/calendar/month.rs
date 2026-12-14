//! The small month of the calendar's left column (C# `CalendarPage`'s `CalendarView` and `CalendarPage.BusyDays`):
//! ‹ the month ›, the short day names and six weeks; the days of the months around it fainter, today in the accent's
//! circle, the shown day framed, and a dot under each day with events. A day goes to it; the arrows change the month.
//! The same month grid opens under a date box.

use crate::bind::use_model;
use crate::icons::Icon;
use crate::pages::Shared;
use chrono::{Datelike, NaiveDate};
use dioxus::prelude::*;
use postaci_core::calendar::month::{first_day_of_week, month_grid, weekday_headers};
use postaci_core::calendar::view_model::CalendarViewModel;
use postaci_core::format::mail_format::{day_month_year, month_year};
use postaci_core::strings::{text, S};
use std::collections::BTreeSet;
use std::rc::Rc;

/// The month before or after `(year, month)`.
pub fn step_month((year, month): (i32, u32), forward: bool) -> (i32, u32) {
    match (forward, month) {
        (true, 12) => (year + 1, 1),
        (true, m) => (year, m + 1),
        (false, 1) => (year - 1, 12),
        (false, m) => (year, m - 1),
    }
}

/// A month's six weeks with ‹ › to the months around it: `selected` framed, today in the accent's circle, a dot under
/// each `busy` day.
#[component]
pub fn MonthGrid(
    year: i32,
    month: u32,
    today: NaiveDate,
    selected: Option<NaiveDate>,
    busy: Rc<BTreeSet<NaiveDate>>,
    on_pick: EventHandler<NaiveDate>,
    on_month: EventHandler<(i32, u32)>,
) -> Element {
    let first_day = first_day_of_week();
    let days = month_grid(year, month, first_day);
    rsx! {
        div { class: "mm",
            div { class: "mm-head",
                span { class: "mm-title", "aria-live": "polite", {month_year(year, month)} }
                button { class: "icon-btn", title: text(S::Calendar_Previous), "aria-label": text(S::Calendar_Previous),
                    onclick: move |_| on_month.call(step_month((year, month), false)),
                    Icon { name: "chevron-left", size: 16 } }
                button { class: "icon-btn", title: text(S::Calendar_Next), "aria-label": text(S::Calendar_Next),
                    onclick: move |_| on_month.call(step_month((year, month), true)),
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
                                if Some(day) == selected { class.push_str(" sel"); }
                                rsx! {
                                    button { key: "{day}", class: "{class}", role: "gridcell", "aria-label": day_month_year(day),
                                        "aria-selected": "{Some(day) == selected}",
                                        onclick: move |_| on_pick.call(day),
                                        span { class: "mm-num", "{day.day()}" }
                                        if busy.contains(&day) { span { class: "mm-dot" } }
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

#[component]
pub fn MiniMonth(calendar: Shared<CalendarViewModel>) -> Element {
    let state = use_model(calendar.state());
    let (year, month) = state.shown_month;
    let today = calendar.session().clock.now().date_naive();
    // The busy days of the month shown first; the arrows and the agenda ask for the others.
    let first = calendar.clone();
    use_hook(move || spawn(async move { first.show_month(year, month).await }));
    let (pick, turn) = (calendar.clone(), calendar.clone());
    rsx! {
        MonthGrid { year, month, today, selected: Some(state.anchor), busy: Rc::new(state.busy_days.clone()),
            on_pick: move |day| { let c = pick.clone(); spawn(async move { c.go_to_day(day).await }); },
            on_month: move |(y, m)| { let c = turn.clone(); spawn(async move { c.show_month(y, m).await }); },
        }
    }
}
