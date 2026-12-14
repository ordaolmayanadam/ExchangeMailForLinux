//! Moving an event by dragging its block and giving it a new end by dragging its lower edge (C# `WeekGridView`'s
//! drag): when a press becomes a drag, where the resize strip is, and how far a drag moves in 15-minute steps.

use super::layout::HOUR_HEIGHT;
use super::local;
use crate::clock::Zone;
use chrono::{NaiveDate, NaiveTime};
use postaci_ews::model::CalendarEvent;

pub const SNAP_MINUTES: i64 = 15;
/// A press that moves less than this (in pixels, either way) is a click.
pub const DRAG_THRESHOLD: f64 = 4.0;
/// The strip at a block's lower edge that resizes instead of moving.
pub const RESIZE_EDGE: f64 = 6.0;

/// Whether the pointer has moved far enough for a drag.
pub fn is_drag(dx: f64, dy: f64) -> bool {
    dx.abs() >= DRAG_THRESHOLD || dy.abs() >= DRAG_THRESHOLD
}

fn next_midnight(day: NaiveDate) -> chrono::NaiveDateTime {
    day.succ_opt().unwrap_or(day).and_hms_opt(0, 0, 0).unwrap_or_default()
}

/// Whether this day's part of the event has the resize strip: only the part on the day the event ends.
pub fn can_resize_on(event: &CalendarEvent, day: NaiveDate, zone: Zone) -> bool {
    local(&event.end, zone) <= next_midnight(day)
}

/// Whether a press this far down a block of this height is on its resize strip.
pub fn on_resize_edge(y_in_block: f64, block_height: f64) -> bool {
    y_in_block >= block_height - RESIZE_EDGE
}

/// Whole quarter hours for a vertical move, half a step to the even one (C# `Math.Round`).
fn steps(dy: f64) -> i64 {
    (dy / HOUR_HEIGHT * 60.0 / SNAP_MINUTES as f64).round_ties_even() as i64
}

/// How many days and minutes a drag moves a block, the days held to the ones shown (`day_index` is the block's).
pub fn snap_move(dx: f64, dy: f64, day_width: f64, day_index: usize, day_count: usize) -> (i64, i64) {
    let days = if day_width > 0.0 { (dx / day_width).round_ties_even() as i64 } else { 0 };
    let (first, last) = (-(day_index as i64), day_count.saturating_sub(1) as i64 - day_index as i64);
    (days.clamp(first.min(0), last.max(0)), steps(dy) * SNAP_MINUTES)
}

/// How many minutes a drag of the lower edge moves the end: the event keeps at least 15 minutes and does not end
/// after midnight of the block's day (C# `ResizeMinutes`).
pub fn resize_minutes(dy: f64, event: &CalendarEvent, day: NaiveDate, zone: Zone) -> i64 {
    let minutes = steps(dy) * SNAP_MINUTES;
    let shortest = SNAP_MINUTES - (event.end - event.start).num_minutes();
    let latest = (next_midnight(day) - local(&event.end, zone)).num_minutes();
    minutes.clamp(shortest.min(latest), latest)
}

/// The half hour a double click on an empty part of a day's column names, from 00:00 to 23:30.
pub fn slot_at(y: f64) -> NaiveTime {
    let minutes = ((y / HOUR_HEIGHT * 60.0) as i64 / 30 * 30).clamp(0, 23 * 60 + 30);
    NaiveTime::from_num_seconds_from_midnight_opt((minutes * 60) as u32, 0).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calendar::fixtures::{at, event, zone};

    fn d(day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 12, day).unwrap()
    }

    fn hm(h: u32, m: u32) -> NaiveTime {
        NaiveTime::from_hms_opt(h, m, 0).unwrap()
    }

    #[test]
    fn a_small_move_is_a_click() {
        assert!(!is_drag(3.0, 3.0));
        assert!(!is_drag(-3.9, 3.9));
        assert!(is_drag(-4.0, 0.0));
        assert!(is_drag(5.0, 0.0));
        assert!(is_drag(0.0, -4.5));
    }

    #[test]
    fn moves_snap_to_fifteen_minutes() {
        assert_eq!(snap_move(0.0, 13.0, 100.0, 0, 7), (0, 15));
        assert_eq!(snap_move(0.0, 6.0, 100.0, 0, 7), (0, 0));
        assert_eq!(snap_move(0.0, 18.0, 100.0, 0, 7), (0, 30));
        assert_eq!(snap_move(0.0, -48.0, 100.0, 0, 7), (0, -60));
        assert_eq!(snap_move(160.0, 0.0, 100.0, 2, 7), (2, 0));
    }

    #[test]
    fn a_move_stays_inside_the_days_shown() {
        assert_eq!(snap_move(300.0, 0.0, 100.0, 6, 7), (0, 0));
        assert_eq!(snap_move(-200.0, 0.0, 100.0, 0, 7), (0, 0));
        assert_eq!(snap_move(-500.0, 0.0, 100.0, 3, 7), (-3, 0));
        assert_eq!(snap_move(80.0, 0.0, 0.0, 0, 1), (0, 0));
    }

    #[test]
    fn only_the_last_days_part_resizes() {
        let late = event("L", "Gece", at(2026, 12, 14, 22, 0), at(2026, 12, 15, 1, 0));
        assert!(!can_resize_on(&late, d(14), zone()));
        assert!(can_resize_on(&late, d(15), zone()));
        let midnight = event("M", "Gece yarısına", at(2026, 12, 14, 22, 0), at(2026, 12, 15, 0, 0));
        assert!(can_resize_on(&midnight, d(14), zone()));
        assert!(on_resize_edge(45.0, 48.0) && !on_resize_edge(41.0, 48.0));
    }

    #[test]
    fn a_resize_stops_at_midnight_and_keeps_fifteen_minutes() {
        let half = event("H", "Yarım saat", at(2026, 12, 14, 10, 0), at(2026, 12, 14, 10, 30));
        assert_eq!(resize_minutes(-100.0, &half, d(14), zone()), -15);
        assert_eq!(resize_minutes(24.0, &half, d(14), zone()), 30);
        let late = event("L", "Geç", at(2026, 12, 14, 23, 0), at(2026, 12, 14, 23, 30));
        assert_eq!(resize_minutes(100.0, &late, d(14), zone()), 30);
        let short = event("S", "Kısa", at(2026, 12, 14, 10, 0), at(2026, 12, 14, 10, 15));
        assert_eq!(resize_minutes(-48.0, &short, d(14), zone()), 0);
    }

    #[test]
    fn a_double_click_takes_the_half_hour() {
        assert_eq!(slot_at(0.0), hm(0, 0));
        assert_eq!(slot_at(47.0), hm(0, 30));
        assert_eq!(slot_at(14.0 * HOUR_HEIGHT + 10.0), hm(14, 0));
        assert_eq!(slot_at(1200.0), hm(23, 30));
        assert_eq!(slot_at(-5.0), hm(0, 0));
    }
}
