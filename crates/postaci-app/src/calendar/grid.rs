//! The week and day grid (C# `Controls/WeekGridView.cs`): the days' names, the all-day row when a day has such an
//! event, and the 24 hours (48 px each) with each day's events as blocks placed by the core's layout; today has the
//! "now" line. The body opens at 07:30 when the page first shows the grid, and where it was after the month list.

use super::appointment::{use_editor, EditorRequest};
use crate::pages::Shared;
use chrono::{Datelike, Weekday};
use dioxus::prelude::*;
use postaci_core::calendar::entry::CalendarEntry;
use postaci_core::calendar::drag::slot_at;
use postaci_core::calendar::format::StatusKind;
use postaci_core::calendar::layout::{all_day_indices, block_text, layout_day, now_line_top, Block, HOUR_HEIGHT, MORNING_TOP};
use postaci_core::calendar::month::{column_header, first_day_of_week};
use postaci_core::calendar::view_model::{CalendarState, CalendarViewModel};
use postaci_core::clock::Zone;
use postaci_core::strings::{text, S};
use postaci_ews::model::CalendarEvent;
use std::rc::Rc;

/// Where a block sits in its day's column: from its layout, side by side with the ones it overlaps (2 px apart).
pub fn block_style(b: &Block) -> String {
    format!(
        "top:{}px;height:{}px;left:calc(2px + (100% - 4px) * {} / {});width:calc((100% - 4px) / {} - 2px)",
        b.top, b.height, b.column, b.columns, b.columns
    )
}

/// The class that gives a block or a strip its status color.
pub fn status_class(kind: StatusKind) -> &'static str {
    match kind {
        StatusKind::Busy => "busy",
        StatusKind::Tentative => "tentative",
        StatusKind::Away => "away",
        StatusKind::Free => "free",
        StatusKind::Cancelled => "cancelled",
    }
}

/// A signal that moves at the start of every minute while the component lives: the "now" line and the fading of
/// events that have ended follow it.
pub fn use_minute(calendar: &Shared<CalendarViewModel>) -> Signal<u64> {
    let mut tick = use_signal(|| 0u64);
    let clock = calendar.session().clock.clone();
    use_hook(move || {
        spawn(async move {
            loop {
                let second = chrono::Timelike::second(&clock.now());
                tokio::time::sleep(std::time::Duration::from_secs(u64::from(60 - second.min(59)))).await;
                tick += 1;
            }
        });
    });
    tick
}

#[component]
pub fn WeekGrid(calendar: Shared<CalendarViewModel>, state: Rc<CalendarState>, scroll: Signal<Option<f64>>) -> Element {
    let tick = use_minute(&calendar);
    let editor = use_editor();
    let _ = tick();
    let now = calendar.session().clock.now();
    let zone = now.timezone();
    let today = now.date_naive();
    let (first, _) = state.range_bounds(first_day_of_week());
    let days: Vec<_> = first.iter_days().take(state.day_count()).collect();
    let on_its_own = days.len() == 1;
    let events: Vec<CalendarEvent> = state.events.iter().map(|e| e.event.clone()).collect();
    let all_day: Vec<Vec<usize>> = days.iter().map(|d| all_day_indices(&events, *d, zone)).collect();
    let any_all_day = all_day.iter().any(|d| !d.is_empty());
    let columns = format!("--days:{}", days.len());
    let mut scroll = scroll;
    rsx! {
        div { class: "wg", style: "{columns}",
            div { class: "wg-head",
                span {}
                for day in days.iter().copied() {
                    div { class: "wg-name",
                        if day == today { span { class: "today-tag", {column_header(day, on_its_own)} } }
                        else { span { {column_header(day, on_its_own)} } }
                    }
                }
            }
            if any_all_day {
                div { class: "wg-allday",
                    span { class: "wg-allday-label", {text(S::Calendar_AllDay)} }
                    for (d, rows) in all_day.iter().enumerate() {
                        div { key: "{d}", class: "wg-allday-col",
                            for i in rows.iter().copied() {
                                Chip { calendar: calendar.clone(), entry: state.events[i].clone(), selected: state.selected.clone(), style: String::new(), height: None, zone }
                            }
                        }
                    }
                }
            }
            div { id: "wg-body", class: "wg-body",
                onmounted: move |_| {
                    let top = scroll.peek().unwrap_or(MORNING_TOP);
                    document::eval(&format!("const b = document.getElementById('wg-body'); if (b) b.scrollTop = {top};"));
                },
                onscroll: move |e| scroll.set(Some(e.data().scroll_top())),
                div { class: "wg-body-inner",
                    div { class: "wg-times",
                        for h in 1..24 {
                            span { class: "wg-time", style: "top:{f64::from(h) * HOUR_HEIGHT - 8.0}px", "{h:02}:00" }
                        }
                    }
                    for day in days.iter().copied() {
                        {
                            let mut class = String::from("wg-col");
                            if day == today { class.push_str(" today"); }
                            else if matches!(day.weekday(), Weekday::Sat | Weekday::Sun) { class.push_str(" weekend"); }
                            let blocks = layout_day(&events, day, zone);
                            rsx! {
                                div { key: "{day}", class: "{class}",
                                    // A double click on a free time opens a new event at that half hour.
                                    for h in 0..24 {
                                        div { class: "wg-hour",
                                            ondoubleclick: move |e: MouseEvent| {
                                                let y = f64::from(h) * HOUR_HEIGHT + e.element_coordinates().y;
                                                if let Some(editor) = editor {
                                                    editor.open(EditorRequest::New { start: day.and_time(slot_at(y)) });
                                                }
                                            },
                                        }
                                    }
                                    for b in blocks {
                                        Chip { calendar: calendar.clone(), entry: state.events[b.index].clone(), selected: state.selected.clone(),
                                            style: block_style(&b), height: Some(b.height), zone }
                                    }
                                    if day == today {
                                        div { class: "now-line", style: "top:{now_line_top(now.time())}px" }
                                        div { class: "now-dot", style: "top:{now_line_top(now.time()) + 1.0 - 5.0}px" }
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

/// An event's block (C# `WeekGridView.Chip`): a light tint of its status, the subject over as many lines as fit and the
/// start (with the place) below when there is room; all-day blocks are one line.
#[component]
fn Chip(calendar: Shared<CalendarViewModel>, entry: CalendarEntry, selected: Option<String>, style: String, height: Option<f64>, zone: Zone) -> Element {
    let now = calendar.session().clock.now();
    let fit = height.map(block_text);
    let show_time = fit.is_some_and(|f| f.show_time);
    let lines = fit.map_or(1, |f| if f.show_time { f.subject_lines } else { 1 });
    let on = selected.as_deref() == Some(entry.event.item_id.id.as_str());
    let class = format!("blk {}{}{}", status_class(entry.status()), if on { " on" } else { "" }, if height.is_none() { " line" } else { "" });
    let style = format!("{style};opacity:{}", entry.opacity(&now));
    let name = entry.accessible_name(&now);
    let id = entry.event.item_id.id.clone();
    let editing = id.clone();
    let edit = calendar.0.as_ref().clone();
    let editor = use_editor();
    let when =if entry.has_location() { format!("{} · {}", entry.start_text(zone), entry.location()) } else { entry.start_text(zone) };
    rsx! {
        button { class: "{class}", style: "{style}", title: "{name}", "aria-label": "{name}", "aria-pressed": "{on}",
            onclick: move |_| { let c = calendar.clone(); let id = id.clone(); spawn(async move { c.select(Some(&id)).await; }); },
            // Selects it and opens the editor once its details are in.
            ondoubleclick: move |e: MouseEvent| {
                e.stop_propagation();
                if let Some(editor) = editor {
                    let (c, id) = (edit.clone(), editing.clone());
                    spawn(async move { editor.edit_when_loaded(c, id).await });
                }
            },
            span { class: if show_time { "blk-subject wrap" } else { "blk-subject" }, style: "-webkit-line-clamp:{lines}", {entry.subject()} }
            if show_time { span { class: "blk-when", "{when}" } }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use postaci_core::calendar::format::StatusKind;
    use postaci_core::calendar::layout::Block;

    #[test]
    fn a_block_is_placed_by_its_layout() {
        let b = Block { index: 0, top: 432.0, height: 70.0, column: 1, columns: 2 };
        assert_eq!(
            block_style(&b),
            "top:432px;height:70px;left:calc(2px + (100% - 4px) * 1 / 2);width:calc((100% - 4px) / 2 - 2px)"
        );
    }

    #[test]
    fn every_status_has_a_class() {
        assert_eq!(status_class(StatusKind::Busy), "busy");
        assert_eq!(status_class(StatusKind::Tentative), "tentative");
        assert_eq!(status_class(StatusKind::Away), "away");
        assert_eq!(status_class(StatusKind::Free), "free");
        assert_eq!(status_class(StatusKind::Cancelled), "cancelled");
    }
}
