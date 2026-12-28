//! How events read (C# `CalendarFormat`, `MeetingText`, `TimeStatus`, `StatusKinds`): lengths, the days an event
//! covers, your answer, a meeting's time as the invitation band and the details head it, and whether that time is
//! free in the calendar.

use super::local;
use crate::clock::Zone;
use crate::format::mail_format::{day_month, long_date, time_of_day, weekday_name};
use crate::format::{culture, Culture};
use crate::strings::{count, fmt, text, S};
use chrono::{DateTime, Datelike, Days, NaiveDate, NaiveDateTime, NaiveTime};
use postaci_ews::model::{CalendarEvent, FreeBusyStatus, ResponseType, Time};
use std::collections::BTreeSet;

/// What a calendar block or event means, for picking its color (the views decide the color).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StatusKind {
    Busy,
    Tentative,
    Away,
    Free,
    Cancelled,
}

impl StatusKind {
    /// A cancelled event is cancelled whatever its free/busy; working elsewhere and no information read as free.
    pub fn of(status: FreeBusyStatus, cancelled: bool) -> StatusKind {
        if cancelled {
            return StatusKind::Cancelled;
        }
        match status {
            FreeBusyStatus::Busy => StatusKind::Busy,
            FreeBusyStatus::Tentative => StatusKind::Tentative,
            FreeBusyStatus::OOF => StatusKind::Away,
            _ => StatusKind::Free,
        }
    }
}

/// How attendees answered, as the details color it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AttendanceKind {
    Accepted,
    Tentative,
    NoResponse,
    Declined,
}

/// An event's length: "30 dk", "1 sa 30 dk", "1 gün 2 sa"; an all-day event in days, its end date included ("2 gün"
/// from 1 to 2 December). Empty when the end is not after the start.
pub fn duration(start: NaiveDateTime, end: NaiveDateTime, all_day: bool) -> String {
    if all_day {
        let days = (end.date() - start.date()).num_days() + 1;
        return if days < 1 { String::new() } else { count(days, S::Duration_Day_One, S::Duration_Days) };
    }
    let total = ((end - start).num_seconds() as f64 / 60.0).round() as i64;
    if total <= 0 {
        return String::new();
    }
    let mut parts = Vec::new();
    let (d, h, m) = (total / 1440, total % 1440 / 60, total % 60);
    if d > 0 {
        parts.push(count(d, S::Duration_Day_One, S::Duration_Days));
    }
    if h > 0 {
        parts.push(fmt(S::Duration_Hours, &[&h]));
    }
    if m > 0 {
        parts.push(fmt(S::Duration_Minutes, &[&m]));
    }
    parts.join(" ")
}

/// The local days in [`from`, `to`) that an event covers; cancelled and recurring events leave a day free (a weekly
/// meeting would mark every week alike and say nothing). An event ending at midnight does not cover the day it ends
/// on.
pub fn busy_days(events: &[CalendarEvent], from: NaiveDate, to: NaiveDate, zone: Zone) -> BTreeSet<NaiveDate> {
    let mut days = BTreeSet::new();
    for e in events.iter().filter(|e| !e.is_cancelled && !e.is_recurring) {
        let (start, end) = (local(&e.start, zone), local(&e.end, zone));
        let last = if end > start && end.time() == NaiveTime::MIN { end.date().pred_opt().unwrap_or(end.date()) } else { end.date() };
        let mut day = start.date().max(from);
        while day <= last && day < to {
            days.insert(day);
            day = day.succ_opt().unwrap_or(NaiveDate::MAX);
        }
    }
    days
}

/// Your answer to a meeting ("Kabul edildi", "Düzenleyen sizsiniz"…); empty for an own appointment.
pub fn response_text(e: &CalendarEvent) -> &'static str {
    if !e.is_meeting {
        return "";
    }
    text(match e.my_response {
        ResponseType::Organizer => S::Response_Organizer,
        ResponseType::Accept => S::Response_Accepted,
        ResponseType::Tentative => S::Response_Tentative,
        ResponseType::Decline => S::Response_Declined,
        _ => S::Response_NotResponded,
    })
}

/// The color of [`response_text`] as a pill; none for no meeting and for the organizer, whose line stays text.
pub fn response_kind(e: &CalendarEvent) -> Option<AttendanceKind> {
    if !e.is_meeting {
        return None;
    }
    match e.my_response {
        ResponseType::Organizer => None,
        ResponseType::Accept => Some(AttendanceKind::Accepted),
        ResponseType::Tentative => Some(AttendanceKind::Tentative),
        ResponseType::Decline => Some(AttendanceKind::Declined),
        _ => Some(AttendanceKind::NoResponse),
    }
}

/// The small calendar page's month, short and in capitals ("ARA").
pub fn month_abbrev(start: &Time, zone: Zone) -> String {
    month_abbrev_in(culture(), start, zone)
}

pub(crate) fn month_abbrev_in(c: Culture, start: &Time, zone: Zone) -> String {
    c.short_month_name(local(start, zone).month()).chars().map(|ch| c.upper(ch)).collect()
}

/// The small calendar page's day.
pub fn day_number(start: &Time, zone: Zone) -> String {
    local(start, zone).day().to_string()
}

/// "Perşembe 3 Aralık · 14:00 – 15:00"; "… · Tüm gün" all day; both days when it runs into another.
pub fn when(start: &Time, end: &Time, all_day: bool, zone: Zone) -> String {
    let (from, to) = (local(start, zone), local(end, zone));
    let day = format!("{} {}", weekday_name(from.date()), day_month(from.date()));
    if all_day {
        let last = to.date() - Days::new(1);
        return if last <= from.date() {
            format!("{day} · {}", text(S::Calendar_AllDay))
        } else {
            format!("{day} – {} · {}", day_month(last), text(S::Calendar_AllDay))
        };
    }
    if from.date() == to.date() {
        format!("{day} · {} – {}", time_of_day(from), time_of_day(to))
    } else {
        format!("{day} {} – {}", time_of_day(from), long_date(Some(end), &zone))
    }
}

/// "(1 sa 30 dk)" beside the time, with no-break spaces so it wraps whole; none for a one-day all-day event.
pub fn meeting_duration(start: &Time, end: &Time, all_day: bool, zone: Zone) -> String {
    let (from, to) = (local(start, zone), local(end, zone));
    let last = to.date() - Days::new(1);
    if all_day && last <= from.date() {
        return String::new();
    }
    let length = if all_day {
        duration(from.date().and_time(NaiveTime::MIN), last.and_time(NaiveTime::MIN), true)
    } else {
        duration(from, to, false)
    };
    if length.is_empty() { String::new() } else { format!("({})", length.replace(' ', "\u{a0}")) }
}

/// "Bugün" or "Yarın" for an event starting today or tomorrow, else empty.
pub fn relative_day(start: &Time, now: &DateTime<Zone>) -> &'static str {
    let today = now.date_naive();
    let day = local(start, now.timezone()).date();
    if day == today {
        text(S::Calendar_Today)
    } else if Some(day) == today.succ_opt() {
        text(S::Calendar_Tomorrow)
    } else {
        ""
    }
}

/// Whether a meeting's time is free in the calendar, as the invitation band and an unanswered meeting's details say
/// it: "Bu saatte takviminiz boş", or "Çakışıyor: Bütçe toplantısı 14:00 – 15:30 ve 1 etkinlik daha"; "Bu toplantının
/// zamanı geçti" once it is over.
#[derive(Debug, Clone, PartialEq)]
pub struct TimeStatus {
    conflicts: Vec<CalendarEvent>,
    is_over: bool,
}

impl TimeStatus {
    /// What else in `calendar` takes up [`start`, `end`): not the meeting itself (`own`), and not what leaves the time
    /// free (free, working elsewhere, no information, cancelled, declined).
    pub fn of(calendar: &[CalendarEvent], start: &Time, end: &Time, own: Option<&CalendarEvent>) -> TimeStatus {
        let mut conflicts: Vec<CalendarEvent> = calendar
            .iter()
            .filter(|e| {
                own.is_none_or(|o| *e != o && e.item_id.id != o.item_id.id)
                    && e.start < *end
                    && e.end > *start
                    && !e.is_cancelled
                    && e.my_response != ResponseType::Decline
                    && !matches!(e.free_busy, FreeBusyStatus::Free | FreeBusyStatus::WorkingElsewhere | FreeBusyStatus::NoData)
            })
            .cloned()
            .collect();
        conflicts.sort_by_key(|e| e.start);
        TimeStatus { conflicts, is_over: false }
    }

    /// The meeting has ended: what else was in the calendar no longer matters.
    pub fn over() -> TimeStatus {
        TimeStatus { conflicts: Vec::new(), is_over: true }
    }

    pub fn is_over(&self) -> bool {
        self.is_over
    }

    pub fn is_free(&self) -> bool {
        !self.is_over && self.conflicts.is_empty()
    }

    /// "Bu toplantının zamanı geçti", "Bu saatte takviminiz boş", or the start of "Çakışıyor: …".
    pub fn status_text(&self) -> &'static str {
        text(if self.is_over {
            S::Invite_Over
        } else if self.is_free() {
            S::Invite_Free
        } else {
            S::Invite_Conflict
        })
    }

    /// The first conflicting event's subject (shown in bold), empty when free.
    pub fn conflict_subject(&self) -> String {
        match self.conflicts.first() {
            None => String::new(),
            Some(e) if e.subject.trim().is_empty() => text(S::Common_NoSubject).to_owned(),
            Some(e) => e.subject.clone(),
        }
    }

    /// Its time, and how many more conflict: " 14:00 – 15:30", " 14:00 – 15:30 ve 1 etkinlik daha".
    pub fn conflict_detail(&self, zone: Zone) -> String {
        let Some(first) = self.conflicts.first() else { return String::new() };
        let time = if first.is_all_day {
            text(S::Calendar_AllDay).to_owned()
        } else {
            format!("{} – {}", time_of_day(local(&first.start, zone)), time_of_day(local(&first.end, zone)))
        };
        if self.conflicts.len() == 1 {
            format!(" {time}")
        } else {
            format!(" {time} {}", fmt(S::Invite_ConflictMore, &[&(self.conflicts.len() - 1)]))
        }
    }

    /// The whole line, as screen readers say it.
    pub fn describe(&self, zone: Zone) -> String {
        if self.conflicts.is_empty() {
            self.status_text().to_owned()
        } else {
            format!("{} {}{}", self.status_text(), self.conflict_subject(), self.conflict_detail(zone))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calendar::fixtures::{at, event, zone};
    use chrono::{FixedOffset, TimeZone};
    use postaci_ews::model::MailboxAddress;

    fn naive(y: i32, m: u32, d: u32, h: u32, min: u32) -> NaiveDateTime {
        NaiveDate::from_ymd_opt(y, m, d).unwrap().and_hms_opt(h, min, 0).unwrap()
    }

    fn date(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).unwrap()
    }

    fn meeting(id: &str, subject: &str, start: Time, end: Time, response: ResponseType) -> CalendarEvent {
        CalendarEvent {
            is_meeting: true,
            my_response: response,
            organizer: Some(MailboxAddress { name: Some("Burak Şahin".into()), address: "burak@sirket.com".into() }),
            ..event(id, subject, start, end)
        }
    }

    #[test]
    fn durations_read_like_windows() {
        assert_eq!(duration(naive(2026, 12, 3, 14, 0), naive(2026, 12, 3, 14, 30), false), "30 dk");
        assert_eq!(duration(naive(2026, 12, 3, 14, 0), naive(2026, 12, 3, 15, 30), false), "1 sa 30 dk");
        assert_eq!(duration(naive(2026, 12, 3, 14, 0), naive(2026, 12, 4, 16, 0), false), "1 gün 2 sa");
        assert_eq!(duration(naive(2026, 12, 1, 0, 0), naive(2026, 12, 2, 0, 0), true), "2 gün");
        assert_eq!(duration(naive(2026, 12, 3, 14, 0), naive(2026, 12, 3, 14, 0), false), "");
    }

    #[test]
    fn busy_days_leave_out_cancelled_and_recurring_events() {
        let plain = event("A", "Plan", at(2026, 12, 14, 9, 0), at(2026, 12, 14, 10, 0));
        let cancelled = CalendarEvent { is_cancelled: true, ..event("B", "İptal", at(2026, 12, 15, 9, 0), at(2026, 12, 15, 10, 0)) };
        let weekly = CalendarEvent { is_recurring: true, ..event("C", "Haftalık", at(2026, 12, 16, 9, 0), at(2026, 12, 16, 10, 0)) };
        let two_days = event("D", "Fuar", at(2026, 12, 17, 9, 0), at(2026, 12, 18, 17, 0));
        let days = busy_days(&[plain, cancelled, weekly, two_days], date(2026, 12, 14), date(2026, 12, 21), zone());
        assert_eq!(days.into_iter().collect::<Vec<_>>(), vec![date(2026, 12, 14), date(2026, 12, 17), date(2026, 12, 18)]);
    }

    #[test]
    fn an_event_ending_at_midnight_does_not_mark_the_next_day() {
        let late = event("A", "Gece", at(2026, 12, 14, 22, 0), at(2026, 12, 15, 0, 0));
        let days = busy_days(&[late], date(2026, 12, 14), date(2026, 12, 21), zone());
        assert_eq!(days.into_iter().collect::<Vec<_>>(), vec![date(2026, 12, 14)]);
    }

    #[test]
    fn busy_days_stay_inside_the_range() {
        let long = event("A", "Uzun", at(2026, 12, 10, 9, 0), at(2026, 12, 23, 9, 0));
        let days = busy_days(&[long], date(2026, 12, 14), date(2026, 12, 16), zone());
        assert_eq!(days.into_iter().collect::<Vec<_>>(), vec![date(2026, 12, 14), date(2026, 12, 15)]);
    }

    #[test]
    fn an_all_day_event_given_in_utc_marks_only_its_local_day() {
        let utc = FixedOffset::east_opt(0).unwrap();
        let holiday = CalendarEvent {
            is_all_day: true,
            ..event("A", "Bayram", utc.with_ymd_and_hms(2026, 10, 25, 21, 0, 0).unwrap(), utc.with_ymd_and_hms(2026, 10, 26, 21, 0, 0).unwrap())
        };
        let days = busy_days(&[holiday], date(2026, 10, 19), date(2026, 11, 2), zone());
        assert_eq!(days.into_iter().collect::<Vec<_>>(), vec![date(2026, 10, 26)]);
    }

    #[test]
    fn the_band_says_when_and_where_the_meeting_is() {
        let (start, end) = (at(2026, 12, 3, 14, 0), at(2026, 12, 3, 15, 30));
        assert_eq!(when(&start, &end, false, zone()), "Perşembe 3 Aralık · 14:00 – 15:30");
        assert_eq!(meeting_duration(&start, &end, false, zone()), "(1\u{a0}sa\u{a0}30\u{a0}dk)");
        assert_eq!(day_number(&start, zone()), "3");
    }

    #[test]
    fn an_all_day_meeting_says_so_without_a_duration() {
        let (start, end) = (at(2026, 12, 3, 0, 0), at(2026, 12, 4, 0, 0));
        assert_eq!(when(&start, &end, true, zone()), "Perşembe 3 Aralık · Tüm gün");
        assert_eq!(meeting_duration(&start, &end, true, zone()), "");
        let two = at(2026, 12, 5, 0, 0);
        assert_eq!(when(&start, &two, true, zone()), "Perşembe 3 Aralık – 4 Aralık · Tüm gün");
        assert_eq!(meeting_duration(&start, &two, true, zone()), "(2\u{a0}gün)");
    }

    #[test]
    fn a_meeting_into_the_next_day_names_both_days() {
        let (start, end) = (at(2026, 12, 3, 22, 0), at(2026, 12, 4, 1, 0));
        assert_eq!(when(&start, &end, false, zone()), "Perşembe 3 Aralık 22:00 – 4 Aralık 2026 Cuma 01:00");
    }

    #[test]
    fn the_month_is_short_and_in_capitals() {
        assert_eq!(month_abbrev(&at(2026, 12, 3, 14, 0), zone()), "ARA");
        assert_eq!(month_abbrev(&at(2026, 2, 3, 14, 0), zone()), "ŞUB");
        assert_eq!(month_abbrev(&at(2026, 10, 3, 14, 0), zone()), "EKİ");
        assert_eq!(month_abbrev_in(Culture::EnGb, &at(2026, 12, 3, 14, 0), zone()), "DEC");
    }

    #[test]
    fn today_and_tomorrow_are_named() {
        let now = at(2026, 12, 3, 23, 30).with_timezone(&zone());
        assert_eq!(relative_day(&at(2026, 12, 3, 9, 0), &now), "Bugün");
        assert_eq!(relative_day(&at(2026, 12, 4, 9, 0), &now), "Yarın");
        assert_eq!(relative_day(&at(2026, 12, 5, 9, 0), &now), "");
        assert_eq!(relative_day(&at(2026, 12, 2, 9, 0), &now), "");
    }

    #[test]
    fn the_time_is_free_when_only_the_meeting_itself_and_free_time_are_there() {
        let own = meeting("M", "Müşteri hazırlığı", at(2026, 12, 3, 14, 0), at(2026, 12, 3, 15, 0), ResponseType::NoResponseReceived);
        let free = CalendarEvent { free_busy: FreeBusyStatus::Free, ..event("F", "Hatırlatma", at(2026, 12, 3, 14, 0), at(2026, 12, 3, 15, 0)) };
        let before = event("B", "Önce", at(2026, 12, 3, 13, 0), at(2026, 12, 3, 14, 0));
        let status = TimeStatus::of(&[own.clone(), free, before], &own.start, &own.end, Some(&own));
        assert!(status.is_free());
        assert_eq!(status.describe(zone()), "Bu saatte takviminiz boş");
        assert_eq!(status.conflict_subject(), "");
    }

    #[test]
    fn a_conflict_names_the_first_event_and_counts_the_rest() {
        let budget = event("A", "Bütçe toplantısı", at(2026, 12, 3, 14, 0), at(2026, 12, 3, 15, 30));
        let later = event("B", "Rota", at(2026, 12, 3, 14, 30), at(2026, 12, 3, 16, 0));
        let status = TimeStatus::of(&[later, budget], &at(2026, 12, 3, 14, 0), &at(2026, 12, 3, 15, 0), None);
        assert!(!status.is_free());
        assert_eq!(status.status_text(), "Çakışıyor:");
        assert_eq!(status.conflict_subject(), "Bütçe toplantısı");
        assert_eq!(status.conflict_detail(zone()), " 14:00 – 15:30 ve 1 etkinlik daha");
        assert_eq!(status.describe(zone()), "Çakışıyor: Bütçe toplantısı 14:00 – 15:30 ve 1 etkinlik daha");
    }

    #[test]
    fn declined_cancelled_and_free_events_leave_the_time_free() {
        let (s, e) = (at(2026, 12, 3, 14, 0), at(2026, 12, 3, 15, 0));
        let declined = meeting("A", "Ret", s, e, ResponseType::Decline);
        let cancelled = CalendarEvent { is_cancelled: true, ..event("B", "İptal", s, e) };
        let elsewhere = CalendarEvent { free_busy: FreeBusyStatus::WorkingElsewhere, ..event("C", "Saha", s, e) };
        let no_data = CalendarEvent { free_busy: FreeBusyStatus::NoData, ..event("D", "?", s, e) };
        assert!(TimeStatus::of(&[declined, cancelled, elsewhere, no_data], &s, &e, None).is_free());
        let tentative = CalendarEvent { free_busy: FreeBusyStatus::Tentative, ..event("E", "Belki", s, e) };
        assert!(!TimeStatus::of(&[tentative], &s, &e, None).is_free());
    }

    #[test]
    fn a_cancelled_event_is_cancelled_whatever_its_free_busy() {
        assert_eq!(StatusKind::of(FreeBusyStatus::Busy, true), StatusKind::Cancelled);
        assert_eq!(StatusKind::of(FreeBusyStatus::Busy, false), StatusKind::Busy);
        assert_eq!(StatusKind::of(FreeBusyStatus::Tentative, false), StatusKind::Tentative);
        assert_eq!(StatusKind::of(FreeBusyStatus::OOF, false), StatusKind::Away);
        assert_eq!(StatusKind::of(FreeBusyStatus::WorkingElsewhere, false), StatusKind::Free);
        assert_eq!(StatusKind::of(FreeBusyStatus::NoData, false), StatusKind::Free);
        assert_eq!(StatusKind::of(FreeBusyStatus::Free, false), StatusKind::Free);
    }

    #[test]
    fn responses_read_as_windows_and_the_organizer_has_no_pill() {
        let (s, e) = (at(2026, 12, 3, 14, 0), at(2026, 12, 3, 15, 0));
        assert_eq!(response_text(&event("A", "Kendi", s, e)), "");
        assert_eq!(response_kind(&event("A", "Kendi", s, e)), None);
        let organizer = meeting("B", "Benim", s, e, ResponseType::Organizer);
        assert_eq!(response_text(&organizer), "Düzenleyen sizsiniz");
        assert_eq!(response_kind(&organizer), None);
        let accepted = meeting("C", "Kabul", s, e, ResponseType::Accept);
        assert_eq!((response_text(&accepted), response_kind(&accepted)), ("Kabul edildi", Some(AttendanceKind::Accepted)));
        let tentative = meeting("D", "Belki", s, e, ResponseType::Tentative);
        assert_eq!((response_text(&tentative), response_kind(&tentative)), ("Belki", Some(AttendanceKind::Tentative)));
        let declined = meeting("E", "Ret", s, e, ResponseType::Decline);
        assert_eq!((response_text(&declined), response_kind(&declined)), ("Reddedildi", Some(AttendanceKind::Declined)));
        let waiting = meeting("F", "Bekleyen", s, e, ResponseType::NoResponseReceived);
        assert_eq!((response_text(&waiting), response_kind(&waiting)), ("Yanıt bekleniyor", Some(AttendanceKind::NoResponse)));
        let unknown = meeting("G", "?", s, e, ResponseType::Unknown);
        assert_eq!(response_kind(&unknown), Some(AttendanceKind::NoResponse));
    }

    #[test]
    fn the_long_day_follows_the_culture() {
        use crate::format::mail_format::long_day_in;
        assert_eq!(long_day_in(Culture::Tr, date(2026, 12, 14)), "14 Aralık 2026 Pazartesi");
        assert_eq!(long_day_in(Culture::EnGb, date(2026, 12, 14)), "Monday, 14 December 2026");
        assert_eq!(long_day_in(Culture::EnUs, date(2026, 12, 14)), "Monday, December 14, 2026");
    }

    #[test]
    fn the_day_starts_at_local_midnight() {
        assert_eq!(crate::calendar::day_start(date(2026, 12, 14), zone()), at(2026, 12, 14, 0, 0));
    }

    #[test]
    fn a_time_that_has_passed_is_neither_free_nor_in_conflict() {
        let over = TimeStatus::over();
        assert!(over.is_over() && !over.is_free());
        assert_eq!(over.status_text(), "Bu toplantının zamanı geçti");
        assert_eq!((over.conflict_subject(), over.conflict_detail(zone())), (String::new(), String::new()));
        assert_eq!(over.describe(zone()), "Bu toplantının zamanı geçti");
    }
}
