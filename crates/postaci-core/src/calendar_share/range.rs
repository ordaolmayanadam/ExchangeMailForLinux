//! The time asked for.

use super::ShareError;
use crate::calendar::{day_start, local};
use crate::clock::Zone;
use chrono::{DateTime, Datelike, NaiveDate, NaiveDateTime, TimeZone};
use postaci_ews::model::Time;

/// Two months: the desktop's calendar shows six weeks, and an agent has no use for a year at once.
pub const MAX_DAYS: i64 = 62;

/// `[start, end)`. Each is a day ("2026-12-22": its local midnight), a local time ("2026-12-22T14:00") or a time with
/// its offset (RFC 3339).
pub fn parse(start: &str, end: &str, zone: Zone) -> Result<(Time, Time), ShareError> {
    let (start, end) = (time(start, zone)?, time(end, zone)?);
    // On the local clock, so a clock change within two months does not count.
    if end <= start || local(&end, zone) - local(&start, zone) > chrono::Duration::days(MAX_DAYS) {
        return Err(ShareError::InvalidRange);
    }
    Ok((start, end))
}

fn time(text: &str, zone: Zone) -> Result<Time, ShareError> {
    let text = text.trim();
    let time = if let Ok(day) = NaiveDate::parse_from_str(text, "%Y-%m-%d") {
        in_reach(day.year()).then(|| day_start(day, zone))
    } else if let Ok(time) = DateTime::parse_from_rfc3339(text) {
        Some(time)
    } else {
        ["%Y-%m-%dT%H:%M:%S", "%Y-%m-%dT%H:%M"]
            .iter()
            .find_map(|f| NaiveDateTime::parse_from_str(text, f).ok())
            .filter(|t| in_reach(t.year()))
            .and_then(|t| zone.from_local_datetime(&t).earliest())
            .map(|t| t.fixed_offset())
    };
    time.filter(|t| in_reach(t.year())).ok_or(ShareError::InvalidRange)
}

/// One day ("2026-12-22").
pub fn day(text: &str) -> Result<NaiveDate, ShareError> {
    NaiveDate::parse_from_str(text.trim(), "%Y-%m-%d").ok().filter(|d| in_reach(d.year())).ok_or(ShareError::InvalidRange)
}

/// Years a calendar holds and Exchange takes.
fn in_reach(year: i32) -> bool {
    (1900..=2200).contains(&year)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calendar::fixtures::{at, zone};

    #[test]
    fn days_are_local_midnights_and_times_keep_their_offset() {
        assert_eq!(parse("2026-12-21", "2026-12-28", zone()), Ok((at(2026, 12, 21, 0, 0), at(2026, 12, 28, 0, 0))));
        assert_eq!(parse(" 2026-12-22T09:00:00Z ", "2026-12-22T14:30:00+03:00", zone()), Ok((at(2026, 12, 22, 12, 0), at(2026, 12, 22, 14, 30))));
        // Without an offset: the clock on the wall here.
        assert_eq!(parse("2026-12-22T09:00", "2026-12-22T10:00:00", zone()), Ok((at(2026, 12, 22, 9, 0), at(2026, 12, 22, 10, 0))));
    }

    #[test]
    fn a_day_is_read_as_written() {
        assert_eq!(day("2026-12-22"), Ok(NaiveDate::from_ymd_opt(2026, 12, 22).unwrap()));
        for text in ["", "yarın", "2026-02-30", "99999-01-01", "2026-12-22T10:00:00Z"] {
            assert_eq!(day(text), Err(ShareError::InvalidRange), "{text}");
        }
    }

    #[test]
    fn what_is_no_range_is_refused() {
        for (start, end) in [
            ("", ""),
            ("yarın", "2026-12-28"),
            ("2026-12-21", "2026-13-01"),
            ("2026-12-28", "2026-12-21"),
            ("2026-12-21", "2026-12-21"),
            ("2026-12-21", "2027-02-22"), // 63 days
            ("0001-01-01", "0001-01-02"),
            ("9999-12-30", "9999-12-31"),
        ] {
            assert_eq!(parse(start, end, zone()), Err(ShareError::InvalidRange), "{start} {end}");
        }
        assert!(parse("2026-12-21", "2027-02-21", zone()).is_ok(), "62 days");
    }
}
