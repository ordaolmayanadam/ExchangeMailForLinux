//! The calendar page (C# `CalendarViewModel` and its helpers): its texts, the hour grid's layout, the small month,
//! the events and their details, and the meeting band of the mail page.

pub mod availability;
pub mod band;
pub mod drag;
pub mod entry;
pub mod form;
pub mod format;
pub mod layout;
pub mod link;
pub mod month;
pub mod prep;
pub mod view_model;

#[cfg(test)]
pub(crate) mod fixtures;

use crate::clock::Zone;
use chrono::{NaiveDate, NaiveDateTime, TimeZone};
use postaci_ews::model::Time;

/// Local midnight at the start of `day` (the earlier one where a clock change makes it twice, the first moment after
/// it where a change skips it).
pub fn day_start(day: NaiveDate, zone: Zone) -> Time {
    let midnight = day.and_hms_opt(0, 0, 0).unwrap_or_default();
    match zone.from_local_datetime(&midnight).earliest() {
        Some(t) => t.fixed_offset(),
        // No local midnight that day: an hour later is.
        None => zone.from_local_datetime(&(midnight + chrono::Duration::hours(1))).earliest().map(|t| t.fixed_offset()).unwrap_or_else(|| {
            chrono::Utc.from_utc_datetime(&midnight).fixed_offset()
        }),
    }
}

/// `t` on the local clock.
pub fn local(t: &Time, zone: Zone) -> NaiveDateTime {
    t.with_timezone(&zone).naive_local()
}

/// The moment a local date and time names (the earlier one where a clock change makes it twice, an hour later where a
/// change skips it).
pub fn at_local(t: NaiveDateTime, zone: Zone) -> Time {
    zone.from_local_datetime(&t)
        .earliest()
        .or_else(|| zone.from_local_datetime(&(t + chrono::Duration::hours(1))).earliest())
        .map(|t| t.fixed_offset())
        .unwrap_or_else(|| chrono::Utc.from_utc_datetime(&t).fixed_offset())
}
