//! The time view models read: the system clock, or a fixed one in tests (C#'s `Func<DateTimeOffset>` now).

use chrono::{DateTime, FixedOffset, Local, MappedLocalTime, NaiveDate, NaiveDateTime, Offset, TimeZone, Utc};
use std::sync::{Arc, Mutex};

/// The time zone dates are shown in: the system's, or a fixed offset (tests, so they read the same on any machine).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Zone {
    Local,
    Fixed(FixedOffset),
}

/// A [`Zone`]'s offset at one moment, remembering which zone it came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ZoneOffset {
    zone: Zone,
    offset: FixedOffset,
}

impl Offset for ZoneOffset {
    fn fix(&self) -> FixedOffset {
        self.offset
    }
}

impl std::fmt::Display for ZoneOffset {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.offset.fmt(f)
    }
}

impl Zone {
    fn at(self, offset: FixedOffset) -> ZoneOffset {
        ZoneOffset { zone: self, offset }
    }
}

impl TimeZone for Zone {
    type Offset = ZoneOffset;

    fn from_offset(offset: &ZoneOffset) -> Zone {
        offset.zone
    }

    fn offset_from_local_date(&self, local: &NaiveDate) -> MappedLocalTime<ZoneOffset> {
        match self {
            Zone::Local => Local.offset_from_local_date(local).map(|o| self.at(o)),
            Zone::Fixed(o) => MappedLocalTime::Single(self.at(*o)),
        }
    }

    fn offset_from_local_datetime(&self, local: &NaiveDateTime) -> MappedLocalTime<ZoneOffset> {
        match self {
            Zone::Local => Local.offset_from_local_datetime(local).map(|o| self.at(o)),
            Zone::Fixed(o) => MappedLocalTime::Single(self.at(*o)),
        }
    }

    fn offset_from_utc_date(&self, utc: &NaiveDate) -> ZoneOffset {
        match self {
            Zone::Local => self.at(Local.offset_from_utc_date(utc)),
            Zone::Fixed(o) => self.at(*o),
        }
    }

    fn offset_from_utc_datetime(&self, utc: &NaiveDateTime) -> ZoneOffset {
        match self {
            Zone::Local => self.at(Local.offset_from_utc_datetime(utc)),
            Zone::Fixed(o) => self.at(*o),
        }
    }
}

/// The clock. Cheap to clone; clones of a fixed clock share its time, so a test can move it.
#[derive(Debug, Clone)]
pub struct Clock {
    fixed: Option<Arc<Mutex<DateTime<FixedOffset>>>>,
}

impl Clock {
    pub fn system() -> Clock {
        Clock { fixed: None }
    }

    /// A clock that stands at `now` (until [`set`](Clock::set)), showing dates in `now`'s offset.
    pub fn fixed(now: DateTime<FixedOffset>) -> Clock {
        Clock { fixed: Some(Arc::new(Mutex::new(now))) }
    }

    /// Moves a fixed clock; the system clock ignores it.
    pub fn set(&self, now: DateTime<FixedOffset>) {
        if let Some(f) = &self.fixed {
            *f.lock().unwrap() = now;
        }
    }

    pub fn now(&self) -> DateTime<Zone> {
        match &self.fixed {
            None => Utc::now().with_timezone(&Zone::Local),
            Some(f) => {
                let t = *f.lock().unwrap();
                t.with_timezone(&Zone::Fixed(*t.offset()))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::format::mail_format::list_date;
    use chrono::{FixedOffset, TimeZone};

    fn istanbul(y: i32, m: u32, d: u32, h: u32) -> chrono::DateTime<FixedOffset> {
        FixedOffset::east_opt(3 * 3600).unwrap().with_ymd_and_hms(y, m, d, h, 0, 0).unwrap()
    }

    #[test]
    fn a_fixed_clock_shows_times_in_its_own_zone() {
        let clock = Clock::fixed(istanbul(2026, 12, 3, 14));
        let utc = FixedOffset::east_opt(0).unwrap().with_ymd_and_hms(2026, 12, 3, 6, 0, 0).unwrap();
        assert_eq!(list_date(&utc, &clock.now(), true), "09:00");
    }

    #[test]
    fn a_fixed_clock_can_be_moved() {
        let clock = Clock::fixed(istanbul(2026, 12, 3, 14));
        let shared = clock.clone();
        shared.set(istanbul(2026, 12, 4, 1));
        assert_eq!(clock.now().naive_local(), istanbul(2026, 12, 4, 1).naive_local());
    }

    #[test]
    fn the_system_clock_moves() {
        let clock = Clock::system();
        let a = clock.now();
        assert!(clock.now() >= a);
    }
}
