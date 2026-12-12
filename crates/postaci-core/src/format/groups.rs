//! The day headings of the message list: "Bugün", "Dün", "Bu hafta"… (C# `MailFormat.DayGroup`, `MessageGroups`).

use super::mail_format::{on_clock, year_month};
use super::{culture, Culture};
use crate::strings::{text, S};
use chrono::{DateTime, Datelike, Days, NaiveDate, TimeZone};
use postaci_ews::model::Time;
use std::ops::Range;

/// The heading a message goes under.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GroupKey {
    Today,
    Yesterday,
    ThisWeek,
    LastWeek,
    /// Earlier this month, when the month began before last week.
    ThisMonth,
    Month { year: i32, month: u32 },
}

/// Today, yesterday, this week, last week, earlier this month, then the month. Weeks start on the culture's first
/// day; a date ahead of the clock counts as today.
pub fn group_key<Tz: TimeZone>(value: &Time, now: &DateTime<Tz>) -> GroupKey {
    group_key_in(culture(), value, now)
}

pub(crate) fn group_key_in<Tz: TimeZone>(c: Culture, value: &Time, now: &DateTime<Tz>) -> GroupKey {
    let day = on_clock(value, now).date();
    let today = now.naive_local().date();
    let back = (today.weekday().num_days_from_sunday() + 7 - c.first_day_of_week().num_days_from_sunday()) % 7;
    let this_week = today - Days::new(u64::from(back));
    let last_week = this_week - Days::new(7);
    let this_month = NaiveDate::from_ymd_opt(today.year(), today.month(), 1).unwrap_or(today);
    match day {
        d if d >= today => GroupKey::Today,
        d if Some(d) == today.pred_opt() => GroupKey::Yesterday,
        d if d >= this_week => GroupKey::ThisWeek,
        d if d >= last_week => GroupKey::LastWeek,
        d if d >= this_month => GroupKey::ThisMonth,
        d => GroupKey::Month { year: d.year(), month: d.month() },
    }
}

/// The heading's text: "Bugün", "Dün", "Bu hafta", "Geçen hafta", "Bu ay", "Ekim 2026".
pub fn group_title(key: &GroupKey) -> String {
    match *key {
        GroupKey::Today => text(S::Mail_GroupToday).to_owned(),
        GroupKey::Yesterday => text(S::Mail_GroupYesterday).to_owned(),
        GroupKey::ThisWeek => text(S::Mail_GroupThisWeek).to_owned(),
        GroupKey::LastWeek => text(S::Mail_GroupLastWeek).to_owned(),
        GroupKey::ThisMonth => text(S::Mail_GroupThisMonth).to_owned(),
        GroupKey::Month { year, month } => year_month(culture(), year, month),
    }
}

/// The list's rows under headings, in list order: each run of rows with the same heading. A row opened under a
/// conversation passes its conversation's key, so it stays under the conversation's heading.
pub fn runs(keys: impl IntoIterator<Item = GroupKey>) -> Vec<(GroupKey, Range<usize>)> {
    let mut result: Vec<(GroupKey, Range<usize>)> = Vec::new();
    for (i, key) in keys.into_iter().enumerate() {
        match result.last_mut() {
            Some((last, range)) if *last == key => range.end = i + 1,
            _ => result.push((key, i..i + 1)),
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{DateTime, FixedOffset, TimeZone};

    fn at(year: i32, month: u32, day: u32, hour: u32) -> DateTime<FixedOffset> {
        FixedOffset::east_opt(3 * 3600).unwrap().with_ymd_and_hms(year, month, day, hour, 0, 0).unwrap()
    }

    /// Thursday, 3 December 2026, in the afternoon.
    fn now() -> DateTime<FixedOffset> {
        at(2026, 12, 3, 14)
    }

    fn title(year: i32, month: u32, day: u32, now: &DateTime<FixedOffset>) -> String {
        group_title(&group_key(&at(year, month, day, 10), now))
    }

    #[test]
    fn a_message_goes_under_its_day() {
        for (y, m, d, expected) in [
            (2026, 12, 3, "Bugün"),
            (2026, 12, 2, "Dün"),
            (2026, 12, 1, "Bu hafta"),
            (2026, 11, 30, "Bu hafta"), // Monday: the week starts on the culture's first day
            (2026, 11, 29, "Geçen hafta"),
            (2026, 11, 23, "Geçen hafta"),
            (2026, 11, 22, "Kasım 2026"), // the month began within last week, so no "earlier this month"
            (2026, 10, 5, "Ekim 2026"),
            (2025, 12, 24, "Aralık 2025"),
            (2026, 12, 4, "Bugün"), // a date ahead of the clock counts as today
        ] {
            assert_eq!(title(y, m, d, &now()), expected, "{y}-{m}-{d}");
        }
    }

    #[test]
    fn earlier_in_the_month_than_last_week_has_its_own_heading() {
        let sunday = at(2026, 12, 20, 9); // this week began on 14 December, last week on the 7th
        assert_eq!(title(2026, 12, 3, &sunday), "Bu ay");
        assert_eq!(title(2026, 12, 7, &sunday), "Geçen hafta");
        assert_eq!(title(2026, 11, 30, &sunday), "Kasım 2026");
    }

    #[test]
    fn a_us_week_starts_on_sunday() {
        let sunday = at(2026, 12, 20, 9);
        assert_eq!(group_key_in(Culture::EnUs, &at(2026, 12, 14, 10), &sunday), GroupKey::LastWeek);
        assert_eq!(group_key_in(Culture::Tr, &at(2026, 12, 14, 10), &sunday), GroupKey::ThisWeek);
    }

    #[test]
    fn rows_fall_under_their_day_in_list_order() {
        let keys = [at(2026, 12, 3, 12), at(2026, 12, 3, 9), at(2026, 12, 1, 10), at(2026, 11, 25, 10)]
            .map(|d| group_key(&d, &now()));
        assert_eq!(
            runs(keys),
            [(GroupKey::Today, 0..2), (GroupKey::ThisWeek, 2..3), (GroupKey::LastWeek, 3..4)]
        );
    }

    #[test]
    fn after_midnight_the_same_rows_get_new_headings() {
        let rows = [at(2026, 12, 3, 12), at(2026, 12, 2, 10)];
        let friday = at(2026, 12, 4, 14);
        assert_eq!(runs(rows.map(|d| group_key(&d, &friday))), [(GroupKey::Yesterday, 0..1), (GroupKey::ThisWeek, 1..2)]);
    }

    #[test]
    fn an_empty_list_has_no_headings() {
        assert!(runs(Vec::<GroupKey>::new()).is_empty());
    }
}
