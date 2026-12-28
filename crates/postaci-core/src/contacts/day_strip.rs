//! Today between 8 and 18 as one strip on the person card (C# `DayStrip`), from the free/busy the card has read anyway:
//! the blocks, and where now is.

use crate::calendar::availability::status_text;
use crate::calendar::local;
use crate::clock::Zone;
use crate::format::mail_format::time_of_day;
use postaci_ews::model::{BusyInterval, FreeBusyStatus, Time};

pub const FIRST_HOUR: u32 = 8;
pub const LAST_HOUR: u32 = 18;

/// A block of someone's day: where it starts and ends (0 to 1 of the strip) and what it is.
#[derive(Debug, Clone, PartialEq)]
pub struct DayStripBlock {
    pub from: f64,
    pub to: f64,
    pub interval: BusyInterval,
}

impl DayStripBlock {
    /// "09:00 – 10:00 Meşgul".
    pub fn describe(&self, zone: Zone) -> String {
        let time = |t: &Time| time_of_day(local(t, zone));
        format!("{} – {} {}", time(&self.interval.start), time(&self.interval.end), status_text(self.interval.status))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DayStrip {
    pub blocks: Vec<DayStripBlock>,
    /// Where now is; none before 8.
    pub now: Option<f64>,
}

impl DayStrip {
    /// The strip of `now`'s day, on its clock; none once it is over.
    pub fn of(busy: &[BusyInterval], now: Time) -> Option<DayStrip> {
        let hour = |h: u32| now.date_naive().and_hms_opt(h, 0, 0).and_then(|t| t.and_local_timezone(*now.offset()).single());
        let (start, end) = (hour(FIRST_HOUR)?, hour(LAST_HOUR)?);
        if now >= end {
            return None;
        }
        let place = |t: Time| ((t - start).num_seconds() as f64 / (end - start).num_seconds() as f64).clamp(0.0, 1.0);
        let mut blocks: Vec<DayStripBlock> = busy
            .iter()
            .filter(|b| !matches!(b.status, FreeBusyStatus::Free | FreeBusyStatus::NoData) && b.end > start && b.start < end)
            .map(|b| DayStripBlock { from: place(b.start), to: place(b.end), interval: b.clone() })
            .collect();
        blocks.sort_by_key(|b| b.interval.start);
        Some(DayStrip { blocks, now: (now >= start).then(|| place(now)) })
    }

    /// The blocks in words, for screen readers: "09:00 – 10:00 Meşgul, 17:00 – 20:00 Belki".
    pub fn describe(&self, zone: Zone) -> String {
        self.blocks.iter().map(|b| b.describe(zone)).collect::<Vec<_>>().join(", ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clock::Zone;
    use chrono::{FixedOffset, TimeZone};

    fn at(hour: u32, minute: u32) -> Time {
        FixedOffset::east_opt(3 * 3600).unwrap().with_ymd_and_hms(2026, 12, 2, hour, minute, 0).unwrap()
    }

    fn block(from: u32, to: u32, status: FreeBusyStatus) -> BusyInterval {
        BusyInterval { start: at(from, 0), end: at(to, 0), status }
    }

    #[test]
    fn the_strip_places_todays_blocks_between_8_and_18() {
        let busy = [
            block(17, 20, FreeBusyStatus::Tentative), // cut at the strip's end
            block(9, 10, FreeBusyStatus::Busy),
            block(6, 7, FreeBusyStatus::Busy), // before it
            block(11, 12, FreeBusyStatus::Free),
            block(12, 13, FreeBusyStatus::NoData),
        ];
        let strip = DayStrip::of(&busy, at(13, 0)).unwrap();
        let shown: Vec<_> = strip.blocks.iter().map(|b| ((b.from * 1000.0).round(), (b.to * 1000.0).round(), b.interval.status)).collect();
        assert_eq!(shown, [(100.0, 200.0, FreeBusyStatus::Busy), (900.0, 1000.0, FreeBusyStatus::Tentative)]);
        assert_eq!(strip.now, Some(0.5));
        let zone = Zone::Fixed(FixedOffset::east_opt(3 * 3600).unwrap());
        assert_eq!(strip.describe(zone), "09:00 – 10:00 Meşgul, 17:00 – 20:00 Belki");
    }

    #[test]
    fn the_strip_has_no_mark_before_8_and_is_gone_from_18_on() {
        assert_eq!(DayStrip::of(&[], at(7, 59)).unwrap().now, None);
        assert_eq!(DayStrip::of(&[], at(8, 0)).unwrap().now, Some(0.0));
        assert!(DayStrip::of(&[], at(17, 59)).is_some());
        assert_eq!(DayStrip::of(&[], at(18, 0)), None);
    }
}
