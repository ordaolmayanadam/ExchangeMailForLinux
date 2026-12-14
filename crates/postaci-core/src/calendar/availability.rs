//! The availability timeline of the event dialog (C# `AvailabilityView` and `CalendarViewModel.AvailabilityLabel`):
//! one row per person between 07:00 and 20:00, their busy blocks placed in percent of that window, and the proposed
//! time as one band across the rows.

use super::format::StatusKind;
use super::local;
use crate::clock::Zone;
use crate::format::mail_format::{long_day, time_of_day};
use crate::strings::{text, S};
use chrono::{NaiveDate, NaiveDateTime};
use postaci_ews::model::{AttendeeAvailability, FreeBusyStatus, Time};
use std::collections::HashMap;

pub const FIRST_HOUR: u32 = 7;
pub const LAST_HOUR: u32 = 20;
pub const ROW_HEIGHT: f64 = 24.0;
pub const NAME_WIDTH: f64 = 170.0;
/// The statuses the legend explains, drawn as the blocks are.
pub const LEGEND: [FreeBusyStatus; 3] = [FreeBusyStatus::Busy, FreeBusyStatus::Tentative, FreeBusyStatus::OOF];

/// A busy block: where it starts and how wide it is, in percent of the window.
#[derive(Debug, Clone, PartialEq)]
pub struct AvailabilityBlock {
    pub left: f64,
    pub width: f64,
    pub status: StatusKind,
    /// "10:00 – 11:00 · Meşgul".
    pub tooltip: String,
}

/// A person's row: "Siz", the name they were picked with, the directory's, else the address.
#[derive(Debug, Clone, PartialEq)]
pub struct AvailabilityRow {
    pub address: String,
    pub label: String,
    /// The name the initials come from.
    pub picture_name: String,
    pub blocks: Vec<AvailabilityBlock>,
    /// The server could not answer for this person: its text (shown on hover), the row faint and "Bilgi yok".
    pub error: Option<String>,
}

/// The proposed time across the rows, with its times above it ("10:00–10:30").
#[derive(Debug, Clone, PartialEq)]
pub struct Band {
    pub left: f64,
    pub width: f64,
    pub label: String,
}

/// What a status is called in a block's tooltip and the legend.
pub fn status_text(s: FreeBusyStatus) -> &'static str {
    text(match s {
        FreeBusyStatus::Tentative => S::Response_Tentative,
        FreeBusyStatus::OOF => S::FreeBusy_Away,
        FreeBusyStatus::WorkingElsewhere => S::Availability_WorkingElsewhere,
        FreeBusyStatus::NoData => S::Availability_NoInfo,
        _ => S::FreeBusy_Busy,
    })
}

/// "Siz" for the user, else the name found for the address, else the address.
pub fn availability_label(address: &str, self_address: &str, names: &HashMap<String, String>) -> String {
    if address.eq_ignore_ascii_case(self_address) {
        return text(S::Availability_You).to_owned();
    }
    name_of(address, names).unwrap_or(address).to_owned()
}

fn name_of<'a>(address: &str, names: &'a HashMap<String, String>) -> Option<&'a str> {
    names.iter().find(|(a, _)| a.eq_ignore_ascii_case(address)).map(|(_, n)| n.as_str())
}

fn window_start(day: NaiveDate) -> NaiveDateTime {
    day.and_hms_opt(FIRST_HOUR, 0, 0).unwrap_or_default()
}

/// Where a moment falls in the window, in percent, held inside it (C# `Fraction`).
fn percent(t: &Time, day: NaiveDate, zone: Zone) -> f64 {
    let minutes = (local(t, zone) - window_start(day)).num_seconds() as f64 / 60.0;
    (minutes / f64::from((LAST_HOUR - FIRST_HOUR) * 60)).clamp(0.0, 1.0) * 100.0
}

/// The rows in the server's order (the user is asked for first).
pub fn rows(people: &[AttendeeAvailability], day: NaiveDate, zone: Zone, self_address: &str, names: &HashMap<String, String>) -> Vec<AvailabilityRow> {
    people
        .iter()
        .map(|p| AvailabilityRow {
            address: p.address.clone(),
            label: availability_label(&p.address, self_address, names),
            picture_name: name_of(&p.address, names).unwrap_or(&p.address).to_owned(),
            blocks: p
                .busy
                .iter()
                .map(|b| {
                    let (from, to) = (percent(&b.start, day, zone), percent(&b.end, day, zone));
                    AvailabilityBlock {
                        left: from,
                        width: (to - from).max(0.0),
                        status: StatusKind::of(b.status, false),
                        tooltip: format!("{} – {} · {}", time_of_day(local(&b.start, zone)), time_of_day(local(&b.end, zone)), status_text(b.status)),
                    }
                })
                .collect(),
            error: p.error.clone(),
        })
        .collect()
}

/// The band for the proposed time; none all day, without times, or when the end is not after the start.
pub fn band(times: Option<(Time, Time)>, day: NaiveDate, zone: Zone) -> Option<Band> {
    let (start, end) = times.filter(|(s, e)| e > s)?;
    let (from, to) = (percent(&start, day, zone), percent(&end, day, zone));
    let label = format!("{}–{}", time_of_day(local(&start, zone)), time_of_day(local(&end, zone)));
    Some(Band { left: from, width: to - from, label })
}

/// The faint lines on the hours inside the window (08:00 to 19:00), in percent.
pub fn hour_lines() -> Vec<f64> {
    (FIRST_HOUR + 1..LAST_HOUR).map(|h| f64::from(h - FIRST_HOUR) / f64::from(LAST_HOUR - FIRST_HOUR) * 100.0).collect()
}

/// The hour labels above the rows, every two hours from 07 (C# `AvailabilityView.Show`): text and place in percent.
pub fn hour_labels() -> Vec<(String, f64)> {
    (FIRST_HOUR..=LAST_HOUR).step_by(2).map(|h| (format!("{h:02}"), f64::from(h - FIRST_HOUR) / f64::from(LAST_HOUR - FIRST_HOUR) * 100.0)).collect()
}

/// The hint once loaded: "14 Aralık 2026 Pazartesi · 07:00–20:00".
pub fn hint(day: NaiveDate) -> String {
    format!("{} · {:02}:00–{:02}:00", long_day(day), FIRST_HOUR, LAST_HOUR)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calendar::fixtures::{at, zone};
    use postaci_ews::model::BusyInterval;

    fn day() -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 12, 14).unwrap()
    }

    fn person(address: &str, busy: &[(u32, u32, u32, u32, FreeBusyStatus)]) -> AttendeeAvailability {
        AttendeeAvailability {
            address: address.into(),
            busy: busy.iter().map(|&(h1, m1, h2, m2, status)| BusyInterval { start: at(2026, 12, 14, h1, m1), end: at(2026, 12, 14, h2, m2), status }).collect(),
            error: None,
        }
    }

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    #[test]
    fn the_hour_labels_are_every_two_hours() {
        let labels = hour_labels();
        let texts: Vec<&str> = labels.iter().map(|(t, _)| t.as_str()).collect();
        assert_eq!(texts, ["07", "09", "11", "13", "15", "17", "19"]);
        assert!(close(labels[0].1, 0.0) && close(labels[1].1, 2.0 / 13.0 * 100.0));
    }

    #[test]
    fn blocks_sit_on_the_seven_to_eight_window() {
        let rows = rows(&[person("ben@x.com", &[(7, 0, 8, 0, FreeBusyStatus::Busy), (13, 30, 14, 0, FreeBusyStatus::Tentative)])], day(), zone(), "ben@x.com", &HashMap::new());
        let b = &rows[0].blocks;
        assert!(close(b[0].left, 0.0) && close(b[0].width, 100.0 / 13.0));
        assert!(close(b[1].left, 6.5 / 13.0 * 100.0) && close(b[1].width, 0.5 / 13.0 * 100.0));
        assert_eq!(b[1].status, StatusKind::Tentative);
        assert_eq!(b[0].tooltip, "07:00 – 08:00 · Meşgul");
    }

    #[test]
    fn blocks_outside_the_window_are_clipped() {
        let rows = rows(&[person("ben@x.com", &[(6, 0, 7, 30, FreeBusyStatus::Busy), (21, 0, 22, 0, FreeBusyStatus::Busy)])], day(), zone(), "ben@x.com", &HashMap::new());
        let b = &rows[0].blocks;
        assert!(close(b[0].left, 0.0) && close(b[0].width, 0.5 / 13.0 * 100.0));
        assert!(close(b[1].left, 100.0) && close(b[1].width, 0.0));
    }

    #[test]
    fn the_band_follows_the_times_and_is_gone_all_day() {
        let b = band(Some((at(2026, 12, 14, 10, 0), at(2026, 12, 14, 10, 30))), day(), zone()).unwrap();
        assert!(close(b.left, 3.0 / 13.0 * 100.0) && close(b.width, 0.5 / 13.0 * 100.0));
        assert_eq!(b.label, "10:00–10:30");
        assert_eq!(band(None, day(), zone()), None);
        assert_eq!(band(Some((at(2026, 12, 14, 10, 0), at(2026, 12, 14, 10, 0))), day(), zone()), None);
    }

    #[test]
    fn rows_are_named_you_the_picked_name_or_the_address() {
        let names = HashMap::from([("elif@x.com".to_owned(), "Elif Kaya".to_owned())]);
        let people = [person("BEN@x.com", &[]), person("Elif@x.com", &[]), person("can@x.com", &[])];
        let rows = rows(&people, day(), zone(), "ben@x.com", &names);
        let labels: Vec<_> = rows.iter().map(|r| r.label.as_str()).collect();
        assert_eq!(labels, ["Siz", "Elif Kaya", "can@x.com"]);
        assert_eq!(rows[1].picture_name, "Elif Kaya");
        assert_eq!(rows[2].picture_name, "can@x.com");
    }

    #[test]
    fn a_person_the_server_could_not_answer_keeps_the_error() {
        let mut stranger = person("yok@x.com", &[]);
        stranger.error = Some("ErrorMailRecipientNotFound".into());
        let rows = rows(&[stranger], day(), zone(), "ben@x.com", &HashMap::new());
        assert_eq!(rows[0].error.as_deref(), Some("ErrorMailRecipientNotFound"));
    }

    #[test]
    fn statuses_read_like_windows() {
        let texts: Vec<_> = [FreeBusyStatus::Busy, FreeBusyStatus::Tentative, FreeBusyStatus::OOF, FreeBusyStatus::WorkingElsewhere, FreeBusyStatus::NoData]
            .into_iter()
            .map(status_text)
            .collect();
        assert_eq!(texts, [text(S::FreeBusy_Busy), text(S::Response_Tentative), text(S::FreeBusy_Away), text(S::Availability_WorkingElsewhere), text(S::Availability_NoInfo)]);
        assert_eq!(hour_lines().len(), 12);
        assert!(close(hour_lines()[0], 100.0 / 13.0));
        assert_eq!(hint(day()), "14 Aralık 2026 Pazartesi · 07:00–20:00");
    }
}
