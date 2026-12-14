//! Where the hour grid puts each event (C# `WeekGridView`): one column per overlapping event, its top and height by
//! the clock. The view only draws what this gives.

use super::local;
use crate::clock::Zone;
use chrono::{Duration, NaiveDate, NaiveDateTime, NaiveTime, Timelike};
use postaci_ews::model::CalendarEvent;

pub const HOUR_HEIGHT: f64 = 48.0;
pub const TIME_COLUMN_WIDTH: f64 = 60.0;
pub const NOW_DOT_SIZE: f64 = 10.0;
pub const MIN_BLOCK_HEIGHT: f64 = 20.0;
/// The grid opens at half past seven.
pub const MORNING_TOP: f64 = 7.5 * HOUR_HEIGHT;

/// All day, or a day or longer: shown in the all-day row rather than as a block.
pub fn is_all_day_like(e: &CalendarEvent) -> bool {
    e.is_all_day || e.end - e.start >= Duration::hours(24)
}

/// Whether the event falls on `day`; all-day events run from local midnight to local midnight (Exchange gives them in
/// UTC).
pub fn covers(e: &CalendarEvent, day: NaiveDate, zone: Zone) -> bool {
    let (mut start, mut end) = (local(&e.start, zone), local(&e.end, zone));
    if e.is_all_day {
        (start, end) = (start.date().and_time(NaiveTime::MIN), end.date().and_time(NaiveTime::MIN));
    }
    let midnight = day.and_time(NaiveTime::MIN);
    start < midnight + Duration::days(1) && end > midnight
}

/// The events in the all-day row on `day`, by their index in `events`.
pub fn all_day_indices(events: &[CalendarEvent], day: NaiveDate, zone: Zone) -> Vec<usize> {
    events.iter().enumerate().filter(|(_, e)| is_all_day_like(e) && covers(e, day, zone)).map(|(i, _)| i).collect()
}

/// A block on a day's column: `index` in the events, `top` and `height` in pixels (the height as drawn), the column it
/// takes among `columns` side by side.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Block {
    pub index: usize,
    pub top: f64,
    pub height: f64,
    pub column: usize,
    pub columns: usize,
}

/// The blocks of `day`: timed events clipped to the day, overlapping ones side by side.
pub fn layout_day(events: &[CalendarEvent], day: NaiveDate, zone: Zone) -> Vec<Block> {
    let day_start = day.and_time(NaiveTime::MIN);
    let day_end = day_start + Duration::days(1);
    let mut items: Vec<(usize, NaiveDateTime, NaiveDateTime)> = events
        .iter()
        .enumerate()
        .filter(|(_, e)| !is_all_day_like(e))
        .filter_map(|(i, e)| {
            let (from, to) = (local(&e.start, zone), local(&e.end, zone));
            let (start, end) = (from.max(day_start), to.min(day_end));
            // An event without length is kept on its own day. Unlike Windows, an event that only touches the day (ends
            // at its midnight) is not: clipped to the day it would leave a 15-minute block at 00:00.
            (end > start || (from == to && from >= day_start && from < day_end)).then_some((i, start, end))
        })
        .collect();
    items.sort_by(|a, b| a.1.cmp(&b.1).then((b.2 - b.1).cmp(&(a.2 - a.1))));

    let mut result: Vec<Block> = Vec::with_capacity(items.len());
    let mut cluster: Vec<(usize, usize)> = Vec::new();
    let mut column_ends: Vec<NaiveDateTime> = Vec::new();
    let mut cluster_end = NaiveDateTime::MIN;
    let finish = |result: &mut Vec<Block>, cluster: &mut Vec<(usize, usize)>, column_ends: &mut Vec<NaiveDateTime>| {
        for &(at, column) in cluster.iter() {
            result[at].column = column;
            result[at].columns = column_ends.len().max(1);
        }
        cluster.clear();
        column_ends.clear();
    };
    for (index, start, end) in items {
        let effective_end = if end > start { end } else { start + Duration::minutes(15) };
        if !cluster.is_empty() && start >= cluster_end {
            finish(&mut result, &mut cluster, &mut column_ends);
        }
        let column = match column_ends.iter().position(|e| *e <= start) {
            Some(c) => {
                column_ends[c] = effective_end;
                c
            }
            None => {
                column_ends.push(effective_end);
                column_ends.len() - 1
            }
        };
        cluster_end = if cluster.is_empty() { effective_end } else { cluster_end.max(effective_end) };
        let hours = |d: Duration| d.num_seconds() as f64 / 3600.0;
        let height = hours(effective_end - start) * HOUR_HEIGHT;
        result.push(Block {
            index,
            top: hours(start - day_start) * HOUR_HEIGHT,
            height: (height - 2.0).max(MIN_BLOCK_HEIGHT),
            column: 0,
            columns: 1,
        });
        cluster.push((result.len() - 1, column));
    }
    if !cluster.is_empty() {
        finish(&mut result, &mut cluster, &mut column_ends);
    }
    result
}

/// How much of a block's text fits: the subject's lines (one to three) and whether the time fits below them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BlockText {
    pub subject_lines: u32,
    pub show_time: bool,
}

pub fn block_text(height: f64) -> BlockText {
    const PADDING: f64 = 6.0;
    const SUBJECT_LINE: f64 = 16.0;
    const TIME_LINE: f64 = 15.0;
    let lines = ((height - PADDING - TIME_LINE) / SUBJECT_LINE).floor();
    BlockText { subject_lines: lines.clamp(1.0, 3.0) as u32, show_time: lines >= 1.0 }
}

/// Where the "now" line is on a day's column.
pub fn now_line_top(time: NaiveTime) -> f64 {
    time.num_seconds_from_midnight() as f64 / 3600.0 * HOUR_HEIGHT
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calendar::fixtures::{at, event, zone};
    use chrono::{FixedOffset, TimeZone};

    fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).unwrap()
    }

    fn e(id: &str, h1: u32, m1: u32, h2: u32, m2: u32) -> CalendarEvent {
        event(id, id, at(2026, 12, 14, h1, m1), at(2026, 12, 14, h2, m2))
    }

    fn places(blocks: &[Block]) -> Vec<(usize, usize, usize)> {
        blocks.iter().map(|b| (b.index, b.column, b.columns)).collect()
    }

    #[test]
    fn blocks_sit_at_their_times() {
        let blocks = layout_day(&[e("A", 9, 0, 10, 30)], d(2026, 12, 14), zone());
        assert_eq!(blocks, [Block { index: 0, top: 432.0, height: 70.0, column: 0, columns: 1 }]);
    }

    #[test]
    fn overlapping_events_share_the_width() {
        let events = [e("A", 9, 0, 11, 0), e("B", 10, 0, 12, 0), e("C", 13, 0, 14, 0)];
        assert_eq!(places(&layout_day(&events, d(2026, 12, 14), zone())), [(0, 0, 2), (1, 1, 2), (2, 0, 1)]);
    }

    #[test]
    fn a_column_freed_in_a_cluster_is_used_again() {
        // A runs long; B ends and C takes B's column while A still runs: two columns, not three.
        let events = [e("A", 9, 0, 12, 0), e("B", 9, 0, 10, 0), e("C", 10, 0, 11, 0)];
        assert_eq!(places(&layout_day(&events, d(2026, 12, 14), zone())), [(0, 0, 2), (1, 1, 2), (2, 1, 2)]);
    }

    #[test]
    fn five_overlapping_events_take_five_columns() {
        let events: Vec<_> = (0..5).map(|i| e(&format!("E{i}"), 10, 0, 11, 0)).collect();
        let blocks = layout_day(&events, d(2026, 12, 14), zone());
        let mut columns: Vec<_> = blocks.iter().map(|b| b.column).collect();
        columns.sort();
        assert_eq!(columns, [0, 1, 2, 3, 4]);
        assert!(blocks.iter().all(|b| b.columns == 5));
    }

    #[test]
    fn longer_events_come_first_at_the_same_start() {
        let events = [e("Short", 9, 0, 9, 30), e("Long", 9, 0, 11, 0)];
        assert_eq!(places(&layout_day(&events, d(2026, 12, 14), zone())), [(1, 0, 2), (0, 1, 2)]);
    }

    #[test]
    fn an_event_without_length_takes_fifteen_minutes() {
        let blocks = layout_day(&[e("A", 9, 0, 9, 0), e("B", 9, 10, 9, 40)], d(2026, 12, 14), zone());
        assert_eq!(blocks[0], Block { index: 0, top: 432.0, height: 20.0, column: 0, columns: 2 });
        assert_eq!((blocks[1].column, blocks[1].columns), (1, 2));
    }

    #[test]
    fn an_event_over_midnight_shows_on_both_days() {
        let late = event("A", "Gece", at(2026, 12, 14, 23, 0), at(2026, 12, 15, 1, 0));
        let first = layout_day(std::slice::from_ref(&late), d(2026, 12, 14), zone());
        assert_eq!((first[0].top, first[0].height), (1104.0, 46.0));
        let second = layout_day(std::slice::from_ref(&late), d(2026, 12, 15), zone());
        assert_eq!((second[0].top, second[0].height), (0.0, 46.0));
        assert!(layout_day(&[late], d(2026, 12, 16), zone()).is_empty());
    }

    #[test]
    fn an_event_ending_at_midnight_is_not_on_the_next_day() {
        let late = event("A", "Gece", at(2026, 12, 14, 22, 0), at(2026, 12, 15, 0, 0));
        assert!(layout_day(&[late], d(2026, 12, 15), zone()).is_empty());
    }

    #[test]
    fn all_day_and_long_events_go_to_the_all_day_row() {
        let holiday = CalendarEvent { is_all_day: true, ..event("H", "Fuar", at(2026, 12, 14, 0, 0), at(2026, 12, 15, 0, 0)) };
        let long = event("L", "Uzun", at(2026, 12, 14, 9, 0), at(2026, 12, 15, 10, 0));
        let timed = e("T", 9, 0, 10, 0);
        let events = [holiday, long, timed];
        assert_eq!(all_day_indices(&events, d(2026, 12, 14), zone()), [0, 1]);
        assert_eq!(all_day_indices(&events, d(2026, 12, 15), zone()), [1]);
        assert_eq!(places(&layout_day(&events, d(2026, 12, 14), zone())), [(2, 0, 1)]);
    }

    #[test]
    fn an_all_day_event_given_in_utc_sits_on_its_local_day() {
        let utc = FixedOffset::east_opt(0).unwrap();
        let holiday = CalendarEvent {
            is_all_day: true,
            ..event("A", "Bayram", utc.with_ymd_and_hms(2026, 10, 25, 21, 0, 0).unwrap(), utc.with_ymd_and_hms(2026, 10, 26, 21, 0, 0).unwrap())
        };
        assert!(!covers(&holiday, d(2026, 10, 25), zone()));
        assert!(covers(&holiday, d(2026, 10, 26), zone()));
        assert!(!covers(&holiday, d(2026, 10, 27), zone()));
    }

    #[test]
    fn the_block_text_fits_its_height() {
        let t = |s, show| BlockText { subject_lines: s, show_time: show };
        assert_eq!(block_text(20.0), t(1, false));
        assert_eq!(block_text(36.0), t(1, false));
        assert_eq!(block_text(40.0), t(1, true));
        assert_eq!(block_text(48.0), t(1, true));
        assert_eq!(block_text(70.0), t(3, true));
        assert_eq!(block_text(200.0), t(3, true));
    }

    #[test]
    fn the_now_line_follows_the_clock() {
        assert_eq!(now_line_top(NaiveTime::from_hms_opt(7, 30, 0).unwrap()), 360.0);
        assert_eq!(now_line_top(NaiveTime::from_hms_opt(0, 0, 0).unwrap()), 0.0);
        assert_eq!(MORNING_TOP, 360.0);
    }
}
