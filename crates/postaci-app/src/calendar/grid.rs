//! The week and day grid (C# `Controls/WeekGridView.cs`): the days' names, the all-day row when a day has such an
//! event, and the 24 hours (48 px each) with each day's events as blocks placed by the core's layout; today has the
//! "now" line. The body opens at 07:30 when the page first shows the grid, and where it was after the month list.

use super::appointment::{use_editor, EditorRequest};
use crate::pages::Shared;
use chrono::{Datelike, NaiveDate, Weekday};
use dioxus::html::input_data::MouseButton;
use dioxus::prelude::*;
use postaci_core::calendar::entry::CalendarEntry;
use postaci_core::calendar::drag::{can_resize_on, is_drag, resize_minutes, slot_at, snap_move, RESIZE_EDGE};
use postaci_core::calendar::local;
use postaci_core::calendar::format::StatusKind;
use postaci_core::calendar::layout::{all_day_indices, block_text, layout_day, now_line_top, Block, HOUR_HEIGHT, MORNING_TOP};
use postaci_core::calendar::month::{column_header, first_day_of_week};
use postaci_core::calendar::view_model::{CalendarState, CalendarViewModel};
use postaci_core::clock::Zone;
use postaci_core::strings::{text, S};
use postaci_ews::model::{CalendarEvent, Time};
use std::cell::Cell;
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
    // A day column's width, kept as the window changes, for dragging across days.
    let mut col_width = use_signal(|| 0.0_f64);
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
                                Chip { key: "{state.events[i].event.item_id.id}", calendar: calendar.clone(), entry: state.events[i].clone(), selected: state.selected.clone(), style: String::new(), height: None, zone,
                                    day: days[d], day_index: d, day_count: days.len(), acting: state.is_acting, day_width: col_width() }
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
                    for (day_index, day) in days.iter().copied().enumerate() {
                        {
                            let mut class = String::from("wg-col");
                            if day == today { class.push_str(" today"); }
                            else if matches!(day.weekday(), Weekday::Sat | Weekday::Sun) { class.push_str(" weekend"); }
                            let blocks = layout_day(&events, day, zone);
                            rsx! {
                                div { key: "{day}", class: "{class}",
                                    onresize: move |e: ResizeEvent| {
                                        if let (0, Ok(size)) = (day_index, e.data().get_border_box_size()) {
                                            col_width.set(size.width);
                                        }
                                    },
                                    // A double click on a free time opens a new event at that half hour.
                                    for h in 0..24 {
                                        div { class: "wg-hour",
                                            ondoubleclick: move |e: MouseEvent| {
                                                let y = f64::from(h) * HOUR_HEIGHT + e.element_coordinates().y;
                                                if let Some(editor) = editor {
                                                    editor.open(EditorRequest::New { start: day.and_time(slot_at(y)), attendees: None });
                                                }
                                            },
                                        }
                                    }
                                    for b in blocks {
                                        Chip { key: "{state.events[b.index].event.item_id.id}", calendar: calendar.clone(), entry: state.events[b.index].clone(), selected: state.selected.clone(),
                                            style: block_style(&b), height: Some(b.height), zone,
                                            day, day_index, day_count: days.len(), acting: state.is_acting, day_width: col_width() }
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

/// A press on a block that may become a drag (C# `WeekGridView.DragState`).
#[derive(Debug, Clone, Copy, Default)]
struct Drag {
    origin: (f64, f64),
    /// The press was on the lower edge of the day the event ends: the end moves.
    resize: bool,
    /// Past the threshold: drawn where it is being dragged.
    dragging: bool,
    /// Released and being written: kept where it was dropped until the write is over.
    held: bool,
    dx: f64,
    dy: f64,
    /// The day column's width, for whole days across.
    day_width: f64,
    /// The event's times at the press: once the grid has them changed, the held block is drawn where it now is.
    was: Option<(Time, Time)>,
}

/// Captures the pointer on the pressed block, so the drag follows it outside the block.
const CAPTURE: &str = "const [id, pointer] = await dioxus.recv(); const el = document.getElementById(id); if (el) { try { el.setPointerCapture(pointer); } catch (_) {} }";

/// An event's block (C# `WeekGridView.Chip`): a light tint of its status, the subject over as many lines as fit and the
/// start (with the place) below when there is room; all-day blocks are one line. A timed block of the user's own can be
/// dragged to another time or day, or by its lower edge to another end, in quarter hours.
#[component]
fn Chip(
    calendar: Shared<CalendarViewModel>,
    entry: CalendarEntry,
    selected: Option<String>,
    style: String,
    height: Option<f64>,
    zone: Zone,
    day: NaiveDate,
    day_index: usize,
    day_count: usize,
    acting: bool,
    /// A day column's width in pixels, for whole days across.
    day_width: f64,
) -> Element {
    let now = calendar.session().clock.now();
    let fit = height.map(block_text);
    let show_time = fit.is_some_and(|f| f.show_time);
    let lines = fit.map_or(1, |f| if f.show_time { f.subject_lines } else { 1 });
    let on = selected.as_deref() == Some(entry.event.item_id.id.as_str());
    let draggable = height.is_some() && entry.can_edit();
    let resizable = draggable && can_resize_on(&entry.event, day, zone);
    let mut drag = use_signal(|| Option::<Drag>::None);
    // A drag ends in a click on the block; that one does not select.
    let mut dragged = use_signal(|| false);
    // The press began on the lower edge's strip.
    let on_edge = use_hook(|| Rc::new(Cell::new(false)));
    // Whether this block holds the page's "dragging" (background checks wait): given back if the block goes mid-drag.
    let holding = use_hook(|| Rc::new(Cell::new(false)));
    {
        let (holding, c) = (holding.clone(), calendar.0.as_ref().clone());
        use_drop(move || {
            if holding.get() {
                c.set_dragging(false);
            }
        });
    }
    let d = drag();
    let times = (entry.event.start, entry.event.end);
    let moving = d.filter(|d| d.dragging && !(d.held && d.was != Some(times)));
    let mut class = format!("blk {}{}{}", status_class(entry.status()), if on { " on" } else { "" }, if height.is_none() { " line" } else { "" });
    // The web view keeps properties a new style leaves out (Dioxus sets them one by one): at rest the block says it
    // is not moved, or a dropped block would keep its offset.
    let mut style = format!("{style};opacity:{};transform:none;z-index:auto", if moving.is_some() { 0.75 } else { entry.opacity(&now) });
    if let Some(m) = moving {
        if m.resize {
            let minutes = resize_minutes(m.dy, &entry.event, day, zone);
            let h = (height.unwrap_or_default() + minutes as f64 / 60.0 * HOUR_HEIGHT).max(20.0);
            style.push_str(&format!(";height:{h}px;z-index:3"));
            class.push_str(" resizing");
        } else {
            let (days, minutes) = snap_move(m.dx, m.dy, m.day_width, day_index, day_count);
            style.push_str(&format!(";transform:translate({}px,{}px);z-index:3", days as f64 * m.day_width, minutes as f64 / 60.0 * HOUR_HEIGHT));
            class.push_str(" moving");
        }
    }
    let name = entry.accessible_name(&now);
    let id = entry.event.item_id.id.clone();
    let dom_id = format!("blk-{day}-{id}");
    let editing = id.clone();
    let edit = calendar.0.as_ref().clone();
    let editor = use_editor();
    let when = if entry.has_location() { format!("{} · {}", entry.start_text(zone), entry.location()) } else { entry.start_text(zone) };

    let press = {
        let on_edge = on_edge.clone();
        let dom_id = dom_id.clone();
        move |e: PointerEvent| {
            // A new press: whatever the last drag left, the click after this one is a click.
            if *dragged.peek() {
                dragged.set(false);
            }
            if !draggable || acting || drag.peek().is_some() || e.trigger_button() != Some(MouseButton::Primary) {
                return;
            }
            let p = e.client_coordinates();
            // Both known at the press, before any move: the day's width from the grid, the edge from the strip's own
            // press (it bubbles here after).
            let resize = resizable && on_edge.replace(false);
            drag.set(Some(Drag { origin: (p.x, p.y), was: Some(times), resize, day_width, ..Drag::default() }));
            let eval = document::eval(CAPTURE);
            let _ = eval.send((dom_id.clone(), e.pointer_id()));
        }
    };
    let edge_press = {
        let on_edge = on_edge.clone();
        move |_: PointerEvent| on_edge.set(true)
    };
    let track = {
        let c = calendar.0.as_ref().clone();
        let holding = holding.clone();
        move |e: PointerEvent| {
            let Some(mut d) = *drag.peek() else { return };
            if d.held {
                return;
            }
            let p = e.client_coordinates();
            (d.dx, d.dy) = (p.x - d.origin.0, p.y - d.origin.1);
            if !d.dragging {
                if !is_drag(d.dx, d.dy) {
                    return;
                }
                d.dragging = true;
                c.set_dragging(true);
                holding.set(true);
            }
            drag.set(Some(d));
        }
    };
    let release = {
        let c = calendar.0.as_ref().clone();
        let holding = holding.clone();
        let id = id.clone();
        let event = entry.event.clone();
        move |_: PointerEvent| {
            let Some(mut d) = *drag.peek() else { return };
            if d.held {
                return;
            }
            if !d.dragging {
                drag.set(None);
                return; // a click: it selects
            }
            dragged.set(true);
            c.set_dragging(false);
            holding.set(false);
            let (start, end) = (local(&event.start, zone), local(&event.end, zone));
            let change = if d.resize {
                let minutes = resize_minutes(d.dy, &event, day, zone);
                (minutes != 0).then(|| (true, end + chrono::Duration::minutes(minutes)))
            } else {
                let (days, minutes) = snap_move(d.dx, d.dy, d.day_width, day_index, day_count);
                (days != 0 || minutes != 0).then(|| (false, start + chrono::Duration::days(days) + chrono::Duration::minutes(minutes)))
            };
            let Some((resize, to)) = change else {
                drag.set(None); // back where it was
                return;
            };
            d.held = true;
            drag.set(Some(d));
            let (c, id) = (c.clone(), id.clone());
            // The write outlives the block: the grid may draw it anew, or in another day, before the write is over.
            let (done, over) = tokio::sync::oneshot::channel::<()>();
            dioxus::dioxus_core::spawn_forever(async move {
                if resize { c.resize_event(&id, to).await } else { c.move_event(&id, to).await }
                let _ = done.send(());
            });
            // The block, while it lasts, is drawn where it was dropped until then.
            spawn(async move {
                let _ = over.await;
                drag.set(None);
            });
        }
    };
    let mut lose = {
        let c = calendar.0.as_ref().clone();
        let holding = holding.clone();
        move || {
            // Capture taken away, the pointer cancelled by the system, or the focus gone (the window lost it) mid-drag:
            // it goes back.
            let current = *drag.peek();
            if let Some(d) = current
                && !d.held
            {
                if d.dragging {
                    c.set_dragging(false);
                    holding.set(false);
                }
                drag.set(None);
            }
        }
    };
    rsx! {
        button { id: "{dom_id}", class: "{class}", style: "{style}", title: "{name}", "aria-label": "{name}", "aria-pressed": "{on}",
            "data-drag": if draggable { "1" },
            onpointerdown: press,
            onpointermove: track,
            onpointerup: release,
            onlostpointercapture: { let mut lose = lose.clone(); move |_| lose() },
            onpointercancel: { let mut lose = lose.clone(); move |_| lose() },
            onblur: move |_| lose(),
            onclick: move |_| {
                if dragged() {
                    dragged.set(false);
                    return;
                }
                let c = calendar.clone();
                let id = id.clone();
                spawn(async move { c.select(Some(&id)).await; });
            },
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
            // The lower edge shows the resize cursor.
            if resizable { span { class: "blk-edge", style: "height:{RESIZE_EDGE}px", "aria-hidden": "true", onpointerdown: edge_press } }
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
