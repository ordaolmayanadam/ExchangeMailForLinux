//! The new or edited event's form (C# `AppointmentDialog`'s rules): its first values, the length beside the end, the
//! primary button's word, the repeat choices named after the start day, the checks before saving, and what an edit
//! writes. The dialog draws it; nothing here knows Dioxus.

use super::entry::CalendarDetail;
use super::format::duration;
use super::{at_local, day_start, local};
use crate::clock::Zone;
use crate::compose::html::plain_text_to_html;
use crate::compose::recipients::{join, same_addresses};
use crate::format::mail_format::{day_month, weekday_name};
use crate::format::recipients::parse;
use crate::message_html::html_to_plain_text;
use crate::strings::{fmt, text, S};
use chrono::{Datelike, Days, Duration, NaiveDate, NaiveDateTime, NaiveTime, Timelike};
use postaci_ews::model::{FreeBusyStatus, NewAppointment, RecurrenceKind, RecurrencePattern, Time};

/// The reminder choices (none, 5, 15, 30 minutes, 1 hour, 1 day); 15 minutes at first.
pub const REMINDER_MINUTES: [Option<i32>; 6] = [None, Some(5), Some(15), Some(30), Some(60), Some(1440)];
/// The "Show as" choices; busy at first.
pub const SHOW_AS: [FreeBusyStatus; 4] = [FreeBusyStatus::Free, FreeBusyStatus::Tentative, FreeBusyStatus::Busy, FreeBusyStatus::OOF];
/// The repeat choices; none: does not repeat.
pub const REPEATS: [Option<RecurrenceKind>; 6] = [
    None,
    Some(RecurrenceKind::Daily),
    Some(RecurrenceKind::Weekdays),
    Some(RecurrenceKind::Weekly),
    Some(RecurrenceKind::Monthly),
    Some(RecurrenceKind::Yearly),
];
const STEP_MINUTES: u32 = 15;

/// What the dialog makes or changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditorKind {
    New,
    Event,
    Meeting,
    Series,
}

/// An edited event as it was, to tell what changed.
#[derive(Debug, Clone, PartialEq)]
struct Original {
    body: String,
    attendees: String,
    start: Time,
    end: Time,
    all_day: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AppointmentForm {
    pub kind: EditorKind,
    pub subject: String,
    /// The attendee field's text ("Elif Kaya <elif@x>; can@x").
    pub attendees: String,
    pub all_day: bool,
    pub start_date: Option<NaiveDate>,
    pub start_time: NaiveTime,
    pub end_date: Option<NaiveDate>,
    pub end_time: NaiveTime,
    pub location: String,
    /// Index into [`REPEATS`].
    pub repeat: usize,
    pub repeat_until: Option<NaiveDate>,
    /// Index into [`REMINDER_MINUTES`].
    pub reminder: usize,
    /// Index into [`SHOW_AS`].
    pub show_as: usize,
    pub body: String,
    /// The first failed check, shown above the buttons.
    pub error: Option<String>,
    created_on: NaiveDate,
    original: Option<Original>,
    /// An edited event's times that are off the 15-minute steps (set in Outlook): offered as they are.
    extra_times: Vec<NaiveTime>,
}

/// The next half hour (C# `Math.Ceiling(TotalMinutes / 30) * 30`): 10:05 → 10:30, 10:30 stays.
pub fn round_up_to_half_hour(t: NaiveDateTime) -> NaiveDateTime {
    let seconds = i64::from(t.time().num_seconds_from_midnight());
    let rounded = (seconds + 1799) / 1800 * 1800;
    t.date().and_hms_opt(0, 0, 0).unwrap_or_default() + Duration::seconds(rounded)
}

/// Where "Yeni etkinlik" starts: now on today, 09:00 on another day.
pub fn suggested_start(anchor: NaiveDate, now: NaiveDateTime) -> NaiveDateTime {
    if anchor == now.date() { now } else { anchor.and_hms_opt(9, 0, 0).unwrap_or_default() }
}

/// The reminder choice for a saved reminder: the first at least as early, else the last; none without one.
pub fn reminder_index(minutes: Option<i32>) -> usize {
    let Some(minutes) = minutes else { return 0 };
    REMINDER_MINUTES.iter().position(|m| m.is_some_and(|x| x >= minutes)).unwrap_or(REMINDER_MINUTES.len() - 1)
}

impl AppointmentForm {
    /// A new event at the next half hour after `suggested`, 30 minutes long; `attendees` invited from the start.
    pub fn new(suggested: NaiveDateTime, attendees: Option<&str>) -> AppointmentForm {
        let start = round_up_to_half_hour(suggested);
        let end = start + Duration::minutes(30);
        AppointmentForm {
            kind: EditorKind::New,
            subject: String::new(),
            attendees: attendees.unwrap_or_default().to_owned(),
            all_day: false,
            start_date: Some(start.date()),
            start_time: start.time(),
            end_date: Some(end.date()),
            end_time: end.time(),
            location: String::new(),
            repeat: 0,
            repeat_until: None,
            reminder: 2,
            show_as: 2,
            body: String::new(),
            error: None,
            created_on: start.date(),
            original: None,
            extra_times: Vec::new(),
        }
    }

    /// The form filled with an event (C# `ForEdit`); a series keeps its dates and pattern.
    pub fn for_edit(detail: &CalendarDetail, zone: Zone) -> AppointmentForm {
        let e = detail.event();
        let start = local(&e.start, zone);
        let end = local(&e.end, zone);
        // An all-day event ends at midnight after its last day; the form shows that last day.
        let end_date = if e.is_all_day { end.date().pred_opt().unwrap_or(end.date()) } else { end.date() };
        let attendees: Vec<_> = detail.source.required_attendees.iter().map(|a| a.mailbox.clone()).collect();
        let attendees = join(&attendees, "");
        let body = html_to_plain_text(&detail.source.body);
        let kind = if detail.is_series() {
            EditorKind::Series
        } else if e.is_meeting {
            EditorKind::Meeting
        } else {
            EditorKind::Event
        };
        let off_step = |t: NaiveTime| !t.minute().is_multiple_of(STEP_MINUTES) || t.second() != 0;
        let mut extra_times: Vec<NaiveTime> = [start.time(), end.time()].into_iter().filter(|t| off_step(*t)).collect();
        extra_times.dedup();
        AppointmentForm {
            kind,
            subject: e.subject.clone(),
            attendees: attendees.clone(),
            all_day: e.is_all_day,
            start_date: Some(start.date()),
            start_time: start.time(),
            end_date: Some(end_date),
            end_time: end.time(),
            location: e.location.clone(),
            repeat: 0,
            repeat_until: None,
            reminder: reminder_index(detail.source.reminder_minutes),
            show_as: SHOW_AS.iter().position(|s| *s == e.free_busy).unwrap_or(0),
            body: body.clone(),
            error: None,
            created_on: start.date(),
            original: Some(Original { body, attendees, start: e.start, end: e.end, all_day: e.is_all_day }),
            extra_times,
        }
    }

    pub fn title(&self) -> &'static str {
        text(match self.kind {
            EditorKind::New => S::Calendar_NewEvent,
            EditorKind::Event => S::Appointment_EditEvent,
            EditorKind::Meeting => S::Appointment_EditMeeting,
            EditorKind::Series => S::Appointment_EditSeries,
        })
    }

    pub fn is_edit(&self) -> bool {
        self.kind != EditorKind::New
    }

    /// A series keeps its dates (they come from its pattern); its time of day and length can change.
    pub fn dates_locked(&self) -> bool {
        self.kind == EditorKind::Series
    }

    pub fn shows_series_hint(&self) -> bool {
        self.kind == EditorKind::Series
    }

    /// Repeating is chosen for a new event only.
    pub fn shows_repeat(&self) -> bool {
        self.kind == EditorKind::New
    }

    pub fn shows_repeat_until(&self) -> bool {
        self.shows_repeat() && self.repeat > 0
    }

    /// All day hides the times.
    pub fn shows_times(&self) -> bool {
        !self.all_day
    }

    fn invites(&self) -> bool {
        !parse(&self.attendees).0.is_empty()
    }

    /// "30 dk" beside the end; an all-day event in days; nothing while a date is missing or the end is not after the
    /// start.
    pub fn duration_text(&self) -> String {
        let (Some(start), Some(end)) = (self.start_date, self.end_date) else { return String::new() };
        if self.all_day {
            let midnight = |d: NaiveDate| d.and_hms_opt(0, 0, 0).unwrap_or_default();
            return duration(midnight(start), midnight(end), true);
        }
        duration(start.and_time(self.start_time), end.and_time(self.end_time), false)
    }

    /// Save; with someone invited Send, or Send update when editing (as Outlook).
    pub fn primary_label(&self) -> &'static str {
        text(match (self.invites(), self.is_edit()) {
            (false, _) => S::Common_Save,
            (true, true) => S::Appointment_SendUpdate,
            (true, false) => S::Compose_Send,
        })
    }

    /// The repeat choices, named after the start day ("Her hafta (Pazartesi)").
    pub fn repeat_options(&self) -> Vec<String> {
        let day = self.start_date.unwrap_or(self.created_on);
        vec![
            text(S::Recurrence_None).to_owned(),
            text(S::Recurrence_Daily).to_owned(),
            text(S::Recurrence_Weekdays).to_owned(),
            fmt(S::Recurrence_Weekly, &[&weekday_name(day)]),
            fmt(S::Recurrence_Monthly, &[&day.day()]),
            fmt(S::Recurrence_Yearly, &[&day_month(day)]),
        ]
    }

    /// Every quarter hour of the day, and an edited event's own times off those steps in their places.
    pub fn time_options(&self) -> Vec<NaiveTime> {
        let mut times: Vec<NaiveTime> =
            (0..24 * 60 / STEP_MINUTES).filter_map(|i| NaiveTime::from_num_seconds_from_midnight_opt(i * STEP_MINUTES * 60, 0)).collect();
        times.extend(self.extra_times.iter().copied());
        times.sort();
        times.dedup();
        times
    }

    fn start_end(&self, zone: Zone) -> Option<(Time, Time)> {
        let (start, end) = (self.start_date?, self.end_date?);
        Some(if self.all_day {
            (day_start(start, zone), day_start(end.checked_add_days(Days::new(1))?, zone))
        } else {
            (at_local(start.and_time(self.start_time), zone), at_local(end.and_time(self.end_time), zone))
        })
    }

    /// The proposed time for the availability band: none all day or while a date is missing.
    pub fn selected_times(&self, zone: Zone) -> Option<(Time, Time)> {
        if self.all_day { None } else { self.start_end(zone) }
    }

    /// The event to save, or the first failed check's text (C# `TryBuild`).
    pub fn build(&self, zone: Zone) -> Result<NewAppointment, String> {
        if self.subject.trim().is_empty() {
            return Err(text(S::Appointment_SubjectRequired).to_owned());
        }
        let (Some(start_date), Some(_)) = (self.start_date, self.end_date) else {
            return Err(text(S::AutoReply_PickDates).to_owned());
        };
        let (attendees, invalid) = parse(&self.attendees);
        if !invalid.is_empty() {
            return Err(fmt(S::Appointment_InvalidAttendees, &[&invalid.join(", ")]));
        }
        let Some((start, end)) = self.start_end(zone) else {
            return Err(text(S::AutoReply_PickDates).to_owned());
        };
        if end <= start {
            return Err(text(S::Common_EndBeforeStart).to_owned());
        }
        let recurrence = match REPEATS.get(self.repeat).copied().flatten() {
            Some(kind) if self.shows_repeat() => {
                if self.repeat_until.is_some_and(|u| u < start_date) {
                    return Err(text(S::Appointment_RepeatUntilBeforeStart).to_owned());
                }
                Some(RecurrencePattern { kind, until: self.repeat_until })
            }
            _ => None,
        };
        Ok(NewAppointment {
            subject: self.subject.trim().to_owned(),
            location: self.location.trim().to_owned(),
            start,
            end,
            is_all_day: self.all_day,
            html_body: plain_text_to_html(&self.body),
            required_attendees: attendees,
            optional_attendees: Vec::new(),
            reminder_minutes: REMINDER_MINUTES[self.reminder.min(REMINDER_MINUTES.len() - 1)],
            free_busy: SHOW_AS[self.show_as.min(SHOW_AS.len() - 1)],
            recurrence,
        })
    }

    /// When editing: the description was changed (otherwise the original formatted body is kept).
    pub fn body_changed(&self) -> bool {
        self.original.as_ref().is_none_or(|o| o.body != self.body)
    }

    /// When editing: other addresses were invited (not only reordered or renamed).
    pub fn attendees_changed(&self) -> bool {
        self.original.as_ref().is_none_or(|o| !same_addresses(&o.attendees, &self.attendees))
    }

    /// Whether the times differ from the edited event's, so unchanged times are not written (a series' changed
    /// occurrences keep theirs). Always for a new event.
    pub fn times_changed(&self, built: &NewAppointment) -> bool {
        self.original.as_ref().is_none_or(|o| o.start != built.start || o.end != built.end || o.all_day != built.is_all_day)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calendar::fixtures::{at, event, zone};
    use postaci_ews::model::{Attendee, CalendarEvent, CalendarEventDetail, MailboxAddress, ResponseType};

    fn dt(y: i32, m: u32, d: u32, h: u32, min: u32) -> NaiveDateTime {
        NaiveDate::from_ymd_opt(y, m, d).unwrap().and_hms_opt(h, min, 0).unwrap()
    }

    fn hm(h: u32, m: u32) -> NaiveTime {
        NaiveTime::from_hms_opt(h, m, 0).unwrap()
    }

    fn detail_of(e: CalendarEvent, attendees: &[(&str, &str)], body: &str, series: bool) -> CalendarDetail {
        let source = CalendarEventDetail {
            event: e,
            body: body.into(),
            is_html: true,
            required_attendees: attendees
                .iter()
                .map(|(n, a)| Attendee { mailbox: MailboxAddress { name: Some((*n).into()), address: (*a).into() }, response: ResponseType::Unknown })
                .collect(),
            optional_attendees: vec![],
            reminder_minutes: Some(15),
            join_url: None,
            attachments: None,
        };
        CalendarDetail::new(source, false, series, None, None, None)
    }

    fn own(start: Time, end: Time) -> CalendarDetail {
        detail_of(event("E", "Planlama", start, end), &[], "<p>Gündem</p>", false)
    }

    #[test]
    fn a_new_event_starts_at_the_next_half_hour_for_thirty_minutes() {
        let f = AppointmentForm::new(dt(2026, 12, 14, 10, 5), None);
        assert_eq!((f.start_date, f.start_time, f.end_time), (Some(dt(2026, 12, 14, 0, 0).date()), hm(10, 30), hm(11, 0)));
        let f = AppointmentForm::new(dt(2026, 12, 14, 10, 30), None);
        assert_eq!((f.start_time, f.end_time), (hm(10, 30), hm(11, 0)));
        let f = AppointmentForm::new(dt(2026, 12, 14, 23, 50), None);
        assert_eq!((f.start_date, f.start_time), (Some(dt(2026, 12, 15, 0, 0).date()), hm(0, 0)));
        assert_eq!((f.end_date, f.end_time), (Some(dt(2026, 12, 15, 0, 0).date()), hm(0, 30)));
    }

    #[test]
    fn the_new_event_button_suggests_now_today_and_nine_on_other_days() {
        let now = dt(2026, 12, 14, 10, 7);
        assert_eq!(suggested_start(now.date(), now), now);
        assert_eq!(suggested_start(dt(2026, 12, 16, 0, 0).date(), now), dt(2026, 12, 16, 9, 0));
    }

    #[test]
    fn the_primary_button_says_what_happens() {
        let mut f = AppointmentForm::new(dt(2026, 12, 14, 10, 0), None);
        assert_eq!(f.primary_label(), "Kaydet");
        f.attendees = "elif@sirket.com".into();
        assert_eq!(f.primary_label(), "Gönder");
        let mut edit = AppointmentForm::for_edit(&own(at(2026, 12, 16, 10, 0), at(2026, 12, 16, 11, 0)), zone());
        assert_eq!(edit.primary_label(), "Kaydet");
        edit.attendees = "elif@sirket.com".into();
        assert_eq!(edit.primary_label(), "Güncellemeyi gönder");
    }

    #[test]
    fn the_repeat_choices_name_the_start_day() {
        let mut f = AppointmentForm::new(dt(2026, 12, 14, 10, 0), None);
        let options = f.repeat_options();
        assert_eq!(options[0], "Yinelenmez");
        assert_eq!(&options[3..], ["Her hafta (Pazartesi)", "Her ay (ayın 14. günü)", "Her yıl (14 Aralık)"]);
        f.repeat = 3;
        f.start_date = Some(dt(2026, 12, 15, 0, 0).date());
        assert_eq!(&f.repeat_options()[3..], ["Her hafta (Salı)", "Her ay (ayın 15. günü)", "Her yıl (15 Aralık)"]);
        assert_eq!(f.repeat, 3);
    }

    #[test]
    fn the_last_date_shows_only_with_a_repeat_and_only_for_a_new_event() {
        let mut f = AppointmentForm::new(dt(2026, 12, 14, 10, 0), None);
        assert!(f.shows_repeat() && !f.shows_repeat_until());
        f.repeat = 1;
        assert!(f.shows_repeat_until());
        let edit = AppointmentForm::for_edit(&own(at(2026, 12, 16, 10, 0), at(2026, 12, 16, 11, 0)), zone());
        assert!(!edit.shows_repeat() && !edit.shows_repeat_until());
    }

    #[test]
    fn the_length_beside_the_end() {
        let mut f = AppointmentForm::new(dt(2026, 12, 14, 10, 30), None);
        assert_eq!(f.duration_text(), "30 dk");
        f.all_day = true;
        f.start_date = Some(dt(2026, 12, 1, 0, 0).date());
        f.end_date = Some(dt(2026, 12, 2, 0, 0).date());
        assert_eq!(f.duration_text(), "2 gün");
        f.all_day = false;
        f.end_date = f.start_date;
        f.end_time = hm(9, 0);
        assert_eq!(f.duration_text(), "");
    }

    #[test]
    fn editing_fills_the_form_from_the_event() {
        let mut meeting = event("M", "Bütçe", at(2026, 12, 16, 10, 0), at(2026, 12, 16, 11, 0));
        meeting.is_meeting = true;
        meeting.location = "Oda 1".into();
        meeting.free_busy = FreeBusyStatus::Tentative;
        let d = detail_of(meeting, &[("Can Demir", "can@sirket.com"), ("Elif Kaya", "elif@sirket.com")], "<p>Gündem</p>", false);
        let f = AppointmentForm::for_edit(&d, zone());
        assert_eq!(f.title(), "Toplantıyı düzenle");
        assert_eq!((f.subject.as_str(), f.location.as_str()), ("Bütçe", "Oda 1"));
        assert_eq!(f.attendees, "Can Demir <can@sirket.com>; Elif Kaya <elif@sirket.com>");
        assert_eq!(f.body.trim(), "Gündem");
        assert_eq!(f.show_as, 1);
        assert_eq!(f.reminder, 2);
        assert_eq!((f.start_time, f.end_time), (hm(10, 0), hm(11, 0)));
    }

    #[test]
    fn an_all_day_event_shows_its_last_day_as_the_end() {
        let mut e = event("A", "Fuar", at(2026, 12, 1, 0, 0), at(2026, 12, 3, 0, 0));
        e.is_all_day = true;
        let f = AppointmentForm::for_edit(&detail_of(e, &[], "", false), zone());
        assert!(f.all_day && !f.shows_times());
        assert_eq!((f.start_date, f.end_date), (Some(dt(2026, 12, 1, 0, 0).date()), Some(dt(2026, 12, 2, 0, 0).date())));
    }

    #[test]
    fn the_reminder_maps_to_the_next_choice() {
        assert_eq!(reminder_index(None), 0);
        assert_eq!(reminder_index(Some(0)), 1);
        assert_eq!(reminder_index(Some(15)), 2);
        assert_eq!(reminder_index(Some(20)), 3);
        assert_eq!(reminder_index(Some(2000)), 5);
    }

    #[test]
    fn a_series_locks_its_dates_and_hides_the_repeat() {
        let d = detail_of(event("S", "Haftalık özet", at(2026, 12, 18, 15, 0), at(2026, 12, 18, 16, 0)), &[], "", true);
        let f = AppointmentForm::for_edit(&d, zone());
        assert_eq!(f.title(), "Seriyi düzenle");
        assert!(f.dates_locked() && f.shows_series_hint() && !f.shows_repeat());
    }

    #[test]
    fn an_off_step_time_is_offered_and_kept() {
        let f = AppointmentForm::for_edit(&own(at(2026, 12, 16, 10, 10), at(2026, 12, 16, 10, 55)), zone());
        let times = f.time_options();
        assert_eq!(times.len(), 98);
        assert!(times.contains(&hm(10, 10)) && times.contains(&hm(10, 55)));
        assert!(times.windows(2).all(|w| w[0] < w[1]));
        assert_eq!((f.start_time, f.end_time), (hm(10, 10), hm(10, 55)));
        assert_eq!(AppointmentForm::new(dt(2026, 12, 14, 10, 0), None).time_options().len(), 96);
    }

    #[test]
    fn saving_only_the_subject_writes_no_times() {
        let mut f = AppointmentForm::for_edit(&own(at(2026, 12, 16, 10, 10), at(2026, 12, 16, 10, 55)), zone());
        f.subject = "Planlama 2".into();
        let built = f.build(zone()).unwrap();
        assert_eq!((built.start, built.end), (at(2026, 12, 16, 10, 10), at(2026, 12, 16, 10, 55)));
        assert!(!f.times_changed(&built));
        f.start_time = hm(10, 15);
        assert!(f.times_changed(&f.build(zone()).unwrap()));
    }

    #[test]
    fn an_unchanged_all_day_event_writes_no_times() {
        // Exchange gives an all-day event in UTC: the local midnights of 1 and 3 December.
        let mut e = event("A", "Fuar", at(2026, 12, 1, 0, 0).to_utc().fixed_offset(), at(2026, 12, 3, 0, 0).to_utc().fixed_offset());
        e.is_all_day = true;
        let f = AppointmentForm::for_edit(&detail_of(e, &[], "", false), zone());
        let built = f.build(zone()).unwrap();
        assert!(!f.times_changed(&built));
        assert!(!f.body_changed() && !f.attendees_changed());
    }

    #[test]
    fn the_checks_come_in_order() {
        let mut f = AppointmentForm::new(dt(2026, 12, 14, 10, 0), None);
        assert_eq!(f.build(zone()).unwrap_err(), "Konu girin.");
        f.subject = "Sınama".into();
        f.start_date = None;
        assert_eq!(f.build(zone()).unwrap_err(), text(S::AutoReply_PickDates));
        f.start_date = f.end_date;
        f.attendees = "a@; b".into();
        assert_eq!(f.build(zone()).unwrap_err(), fmt(S::Appointment_InvalidAttendees, &[&"a@, b"]));
        f.attendees.clear();
        f.end_time = f.start_time;
        assert_eq!(f.build(zone()).unwrap_err(), text(S::Common_EndBeforeStart));
        f.end_time = hm(11, 0);
        f.repeat = 1;
        f.repeat_until = Some(dt(2026, 12, 13, 0, 0).date());
        assert_eq!(f.build(zone()).unwrap_err(), text(S::Appointment_RepeatUntilBeforeStart));
        f.repeat_until = Some(dt(2026, 12, 24, 0, 0).date());
        let built = f.build(zone()).unwrap();
        assert_eq!(built.recurrence, Some(RecurrencePattern { kind: RecurrenceKind::Daily, until: f.repeat_until }));
    }

    #[test]
    fn an_all_day_event_runs_midnight_to_midnight() {
        let mut f = AppointmentForm::new(dt(2026, 12, 1, 10, 0), None);
        f.subject = "Fuar".into();
        f.all_day = true;
        f.end_date = Some(dt(2026, 12, 2, 0, 0).date());
        let built = f.build(zone()).unwrap();
        assert!(built.is_all_day);
        assert_eq!((built.start, built.end), (at(2026, 12, 1, 0, 0), at(2026, 12, 3, 0, 0)));
        assert_eq!(f.selected_times(zone()), None);
    }

    #[test]
    fn the_description_is_kept_unless_changed() {
        let mut f = AppointmentForm::for_edit(&own(at(2026, 12, 16, 10, 0), at(2026, 12, 16, 11, 0)), zone());
        assert!(!f.body_changed());
        f.body.push_str("\nEk");
        assert!(f.body_changed());
        assert!(AppointmentForm::new(dt(2026, 12, 14, 10, 0), None).body_changed());
    }

    #[test]
    fn reordered_attendees_are_not_a_change() {
        let d = detail_of(event("M", "Bütçe", at(2026, 12, 16, 10, 0), at(2026, 12, 16, 11, 0)), &[("Can", "can@x.com"), ("Elif", "elif@x.com")], "", false);
        let mut f = AppointmentForm::for_edit(&d, zone());
        f.attendees = "ELIF@x.com; can@x.com".into();
        assert!(!f.attendees_changed());
        f.attendees.push_str("; ali@x.com");
        assert!(f.attendees_changed());
    }

    #[test]
    fn subject_and_location_are_trimmed_and_the_body_becomes_html() {
        let mut f = AppointmentForm::new(dt(2026, 12, 14, 10, 0), Some("Elif Kaya <elif@x.com>; "));
        f.subject = "  Sınama  ".into();
        f.location = " Oda 2 ".into();
        f.body = "Satır 1\nSatır <2>".into();
        let built = f.build(zone()).unwrap();
        assert_eq!((built.subject.as_str(), built.location.as_str()), ("Sınama", "Oda 2"));
        assert!(built.html_body.contains("Satır 1<br>Satır &lt;2&gt;"));
        assert_eq!(built.required_attendees, ["elif@x.com"]);
        assert_eq!((built.reminder_minutes, built.free_busy, built.recurrence), (Some(15), FreeBusyStatus::Busy, None));
    }
}
