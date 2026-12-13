//! The range the agenda shows (C# `CalendarViewModel.GetRange`) and the small month's six weeks.

use crate::format::culture;
use chrono::{Datelike, Days, Months, NaiveDate, Weekday};

/// What the agenda shows: a day, a week (from the culture's first day) or a month.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CalendarRange {
    Day,
    #[default]
    Week,
    Month,
}

/// The days the agenda shows around `anchor`, the end left out.
pub fn range_of(anchor: NaiveDate, range: CalendarRange, first_day: Weekday) -> (NaiveDate, NaiveDate) {
    match range {
        CalendarRange::Day => (anchor, anchor + Days::new(1)),
        CalendarRange::Week => {
            let start = week_start(anchor, first_day);
            (start, start + Days::new(7))
        }
        CalendarRange::Month => {
            let first = anchor.with_day(1).unwrap_or(anchor);
            (first, first + Months::new(1))
        }
    }
}

fn week_start(day: NaiveDate, first_day: Weekday) -> NaiveDate {
    let back = (day.weekday().num_days_from_monday() + 7 - first_day.num_days_from_monday()) % 7;
    day - Days::new(back.into())
}

/// The culture's first day of the week: Sunday in the US, Monday elsewhere.
pub fn first_day_of_week() -> Weekday {
    culture().first_day_of_week()
}

/// The small month's 42 days: six weeks from the week holding the 1st.
pub fn month_grid(year: i32, month: u32, first_day: Weekday) -> Vec<NaiveDate> {
    let Some(first) = NaiveDate::from_ymd_opt(year, month, 1) else { return Vec::new() };
    week_start(first, first_day).iter_days().take(42).collect()
}

/// The short day names over the small month's columns, from the first day.
pub fn weekday_headers(first_day: Weekday) -> Vec<&'static str> {
    let c = culture();
    std::iter::successors(Some(first_day), |d| Some(d.succ())).take(7).map(|d| c.short_day_name(d)).collect()
}

/// A day's name over its column in the week grid: "Pzt 14" in a week, "Pazartesi, 14 Aralık" when the day is shown
/// on its own (C# `WeekGridView.Render`).
pub fn column_header(day: NaiveDate, on_its_own: bool) -> String {
    use crate::format::mail_format::{day_month, short_weekday_name, weekday_name};
    if on_its_own {
        format!("{}, {}", weekday_name(day), day_month(day))
    } else {
        format!("{} {}", short_weekday_name(day), day.day())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).unwrap()
    }

    #[test]
    fn the_week_starts_on_the_cultures_first_day() {
        assert_eq!(range_of(d(2026, 12, 16), CalendarRange::Week, Weekday::Mon), (d(2026, 12, 14), d(2026, 12, 21)));
        assert_eq!(range_of(d(2026, 12, 16), CalendarRange::Week, Weekday::Sun), (d(2026, 12, 13), d(2026, 12, 20)));
        assert_eq!(range_of(d(2026, 12, 14), CalendarRange::Week, Weekday::Mon), (d(2026, 12, 14), d(2026, 12, 21)));
        assert_eq!(range_of(d(2026, 12, 13), CalendarRange::Week, Weekday::Mon), (d(2026, 12, 7), d(2026, 12, 14)));
    }

    #[test]
    fn a_day_and_a_month_range() {
        assert_eq!(range_of(d(2026, 12, 16), CalendarRange::Day, Weekday::Mon), (d(2026, 12, 16), d(2026, 12, 17)));
        assert_eq!(range_of(d(2026, 12, 16), CalendarRange::Month, Weekday::Mon), (d(2026, 12, 1), d(2027, 1, 1)));
        assert_eq!(range_of(d(2027, 2, 20), CalendarRange::Month, Weekday::Mon), (d(2027, 2, 1), d(2027, 3, 1)));
    }

    #[test]
    fn the_small_month_shows_six_weeks_from_the_first_day() {
        let days = month_grid(2026, 12, Weekday::Mon);
        assert_eq!(days.len(), 42);
        assert_eq!(days[0], d(2026, 11, 30));
        assert_eq!(days[41], d(2027, 1, 10));
        // A month starting on the first day still starts in the first row.
        assert_eq!(month_grid(2027, 2, Weekday::Mon)[0], d(2027, 2, 1));
        assert_eq!(month_grid(2026, 12, Weekday::Sun)[0], d(2026, 11, 29));
    }

    #[test]
    fn a_grid_column_is_named_short_in_a_week_and_in_full_on_its_own() {
        assert_eq!(column_header(d(2026, 12, 14), false), "Pzt 14");
        assert_eq!(column_header(d(2026, 12, 14), true), "Pazartesi, 14 Aralık");
    }

    #[test]
    fn weekday_headers_start_on_the_first_day() {
        assert_eq!(weekday_headers(Weekday::Mon), ["Pzt", "Sal", "Çar", "Per", "Cum", "Cmt", "Paz"]);
        assert_eq!(weekday_headers(Weekday::Sun)[0], "Paz");
    }
}
