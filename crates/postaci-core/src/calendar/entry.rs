//! An event in the agenda and the week grid (C# `CalendarEntryViewModel`), and the selected event's details
//! (C# `CalendarDetailViewModel`).

use super::format::{self, AttendanceKind, StatusKind, TimeStatus};
use super::local;
use super::prep::{self, AttendancePill, AttendeeMark};
use crate::clock::Zone;
use crate::format::accessible_join;
use crate::format::mail_format::{day_month, time_of_day, weekday_name};
use crate::message_html;
use crate::strings::{fmt, text, S};
use chrono::{DateTime, NaiveDate};
use postaci_ews::model::{Attendee, AttachmentInfo, CalendarEvent, CalendarEventDetail, ResponseType};

/// An event and the day it is listed under (the range's first day for one that started before it).
#[derive(Debug, Clone, PartialEq)]
pub struct CalendarEntry {
    pub event: CalendarEvent,
    pub day: NaiveDate,
}

impl CalendarEntry {
    /// "Pazartesi, 14 Aralık", with "Bugün · " or "Yarın · " before it.
    pub fn day_header(&self, today: NaiveDate) -> String {
        let text = format!("{}, {}", weekday_name(self.day), day_month(self.day));
        if self.day == today {
            format!("{} · {text}", crate::strings::text(S::Calendar_Today))
        } else if Some(self.day) == today.succ_opt() {
            format!("{} · {text}", crate::strings::text(S::Calendar_Tomorrow))
        } else {
            text
        }
    }

    /// "09:00 – 10:30", or "Tüm gün".
    pub fn time_text(&self, zone: Zone) -> String {
        if self.event.is_all_day {
            return text(S::Calendar_AllDay).to_owned();
        }
        format!("{} – {}", time_of_day(local(&self.event.start, zone)), time_of_day(local(&self.event.end, zone)))
    }

    /// A block's time: the start only, as the block's height shows the end.
    pub fn start_text(&self, zone: Zone) -> String {
        if self.event.is_all_day { text(S::Calendar_AllDay).to_owned() } else { time_of_day(local(&self.event.start, zone)) }
    }

    /// "İptal edildi: …" for a cancelled event; "(Konu yok)" without a subject.
    pub fn subject(&self) -> String {
        let subject = subject_or_none(&self.event.subject);
        let prefix = text(S::Calendar_CancelledPrefix);
        // Exchange itself may have put it there already.
        if self.event.is_cancelled && !fold(subject).starts_with(fold(prefix).trim_end()) { format!("{prefix}{subject}") } else { subject.to_owned() }
    }

    /// How strongly it shows: a cancelled event faded, one that is over a little less.
    pub fn opacity<Tz: chrono::TimeZone>(&self, now: &DateTime<Tz>) -> f32 {
        if self.event.is_cancelled {
            0.55
        } else if self.event.end <= *now {
            0.65
        } else {
            1.0
        }
    }

    pub fn location(&self) -> &str {
        &self.event.location
    }

    pub fn has_location(&self) -> bool {
        !self.event.location.trim().is_empty()
    }

    pub fn response_text(&self) -> &'static str {
        format::response_text(&self.event)
    }

    pub fn response_kind(&self) -> Option<AttendanceKind> {
        format::response_kind(&self.event)
    }

    /// Your answer as a pill; the organizer's line stays text.
    pub fn has_response_pill(&self) -> bool {
        self.response_kind().is_some()
    }

    pub fn has_response_line(&self) -> bool {
        !self.has_response_pill() && !self.response_text().is_empty()
    }

    pub fn accessible_name(&self, now: &DateTime<Zone>) -> String {
        let zone = now.timezone();
        accessible_join(&[&self.subject(), &self.day_header(now.date_naive()), &self.time_text(zone), self.location(), self.response_text()])
    }

    /// Only your own appointments and meetings you organize can be changed.
    pub fn can_edit(&self) -> bool {
        (!self.event.is_meeting || self.event.my_response == ResponseType::Organizer) && !self.event.is_cancelled
    }

    pub fn status(&self) -> StatusKind {
        StatusKind::of(self.event.free_busy, self.event.is_cancelled)
    }
}

/// The selected event's details.
#[derive(Debug, Clone, PartialEq)]
pub struct CalendarDetail {
    pub source: CalendarEventDetail,
    allow_remote: bool,
    is_series: bool,
    join_url: Option<String>,
    self_address: Option<String>,
    status: Option<TimeStatus>,
}

impl CalendarDetail {
    /// `join_url` is the online meeting it links to; `self_address` the signed-in user's, whose row says "siz";
    /// `status` whether the time is free, shown for a meeting still waiting for an answer.
    pub fn new(
        source: CalendarEventDetail,
        allow_remote: bool,
        is_series: bool,
        join_url: Option<String>,
        self_address: Option<String>,
        status: Option<TimeStatus>,
    ) -> CalendarDetail {
        CalendarDetail { source, allow_remote, is_series, join_url, self_address, status }
    }

    pub fn event(&self) -> &CalendarEvent {
        &self.source.event
    }

    pub fn allow_remote(&self) -> bool {
        self.allow_remote
    }

    pub fn is_series(&self) -> bool {
        self.is_series
    }

    pub fn subject(&self) -> String {
        subject_or_none(&self.event().subject).to_owned()
    }

    pub fn join_url(&self) -> Option<&str> {
        self.join_url.as_deref()
    }

    pub fn has_join_url(&self) -> bool {
        self.join_url.is_some()
    }

    /// "meet.jit.si adresinde açılır".
    pub fn join_tooltip(&self) -> String {
        self.join_url
            .as_deref()
            .and_then(|u| url::Url::parse(u).ok())
            .and_then(|u| u.host_str().map(|h| fmt(S::Meeting_JoinTooltip, &[&h])))
            .unwrap_or_default()
    }

    pub fn is_organizer(&self) -> bool {
        self.event().my_response == ResponseType::Organizer || !self.event().is_meeting
    }

    pub fn can_edit(&self) -> bool {
        self.is_organizer() && !self.event().is_cancelled
    }

    /// Attendees can accept or decline; organizers cannot.
    pub fn can_respond(&self) -> bool {
        self.event().is_meeting && !self.is_organizer() && !self.event().is_cancelled
    }

    /// Organizers cancel, attendees remove cancelled meetings; attendees decline instead of deleting.
    pub fn can_delete(&self) -> bool {
        self.is_organizer() || self.event().is_cancelled
    }

    pub fn month_text(&self, zone: Zone) -> String {
        format::month_abbrev(&self.event().start, zone)
    }

    pub fn day_text(&self, zone: Zone) -> String {
        format::day_number(&self.event().start, zone)
    }

    pub fn when_text(&self, zone: Zone) -> String {
        let e = self.event();
        format::when(&e.start, &e.end, e.is_all_day, zone)
    }

    pub fn duration_text(&self, zone: Zone) -> String {
        let e = self.event();
        format::meeting_duration(&e.start, &e.end, e.is_all_day, zone)
    }

    pub fn relative_day_text(&self, now: &DateTime<Zone>) -> &'static str {
        format::relative_day(&self.event().start, now)
    }

    /// "Ana Depo · Düzenleyen: Burak Şahin"; "… · Düzenleyen sizsiniz" for your own meeting; the place alone otherwise.
    pub fn place_text(&self) -> String {
        let e = self.event();
        let location = e.location.trim();
        let organizer = if !e.is_meeting {
            None
        } else if e.my_response == ResponseType::Organizer {
            Some(text(S::Response_Organizer).to_owned())
        } else {
            e.organizer.as_ref().map(|o| fmt(S::Calendar_OrganizerFormat, &[&o.display()]))
        };
        [(!location.is_empty()).then(|| location.to_owned()), organizer].into_iter().flatten().collect::<Vec<_>>().join(" · ")
    }

    pub fn has_place(&self) -> bool {
        !self.place_text().is_empty()
    }

    pub fn is_accepted(&self) -> bool {
        self.event().my_response == ResponseType::Accept
    }

    pub fn is_tentative(&self) -> bool {
        self.event().my_response == ResponseType::Tentative
    }

    pub fn is_declined(&self) -> bool {
        self.event().my_response == ResponseType::Decline
    }

    /// Whether the time is free, for a meeting still waiting for your answer.
    pub fn status(&self) -> Option<&TimeStatus> {
        let waiting = matches!(self.event().my_response, ResponseType::NoResponseReceived | ResponseType::Unknown);
        if self.can_respond() && waiting { self.status.as_ref() } else { None }
    }

    pub fn has_response(&self) -> bool {
        !format::response_text(self.event()).is_empty()
    }

    /// "Düzenleyen: …" unless that is you, which the response already says.
    pub fn show_organizer(&self) -> bool {
        self.event().organizer.is_some() && self.event().my_response != ResponseType::Organizer
    }

    /// A line between the answers and Delete, when both are there.
    pub fn show_toolbar_separator(&self) -> bool {
        self.can_respond() && self.can_delete()
    }

    /// Who is coming: the organizer first (marked so), then the attendees, yours marked "siz". The organizer is listed
    /// once, whether or not Exchange lists them among the attendees too.
    pub fn attendee_marks(&self) -> Vec<AttendeeMark> {
        let mut people = Vec::new();
        if let Some(o) = self.event().organizer.as_ref().filter(|_| self.event().is_meeting) {
            people.push(Attendee { mailbox: o.clone(), response: ResponseType::Organizer });
        }
        people.extend(self.source.required_attendees.iter().filter(|a| !self.is_the_organizer(a)).cloned());
        AttendeeMark::from(&people, self.self_address.as_deref())
    }

    pub fn optional_attendee_marks(&self) -> Vec<AttendeeMark> {
        let people: Vec<Attendee> = self.source.optional_attendees.iter().filter(|a| !self.is_the_organizer(a)).cloned().collect();
        AttendeeMark::from(&people, self.self_address.as_deref())
    }

    fn is_the_organizer(&self, a: &Attendee) -> bool {
        self.event().organizer.as_ref().is_some_and(|o| {
            a.response == ResponseType::Organizer || (!o.address.is_empty() && a.mailbox.address.eq_ignore_ascii_case(&o.address))
        })
    }

    pub fn has_attendees(&self) -> bool {
        !self.attendee_marks().is_empty()
    }

    pub fn has_optional_attendees(&self) -> bool {
        !self.optional_attendee_marks().is_empty()
    }

    fn all_attendees(&self) -> Vec<Attendee> {
        self.source.required_attendees.iter().chain(&self.source.optional_attendees).cloned().collect()
    }

    pub fn attendance_pills(&self) -> Vec<AttendancePill> {
        prep::attendance_pills(&self.all_attendees())
    }

    pub fn pending_text(&self) -> String {
        prep::pending_text(&self.all_attendees()).unwrap_or_default()
    }

    pub fn has_pending(&self) -> bool {
        !self.pending_text().is_empty()
    }

    pub fn attachments(&self) -> &[AttachmentInfo] {
        self.source.attachments.as_deref().unwrap_or_default()
    }

    pub fn has_attachments(&self) -> bool {
        !self.attachments().is_empty()
    }

    /// The attendance part of the card: meetings, or an event with attendees.
    pub fn has_people(&self) -> bool {
        self.event().is_meeting || self.has_attendees() || self.has_optional_attendees()
    }

    pub fn show_attachments_divider(&self) -> bool {
        self.has_attachments() && self.has_people()
    }

    pub fn has_prep_card(&self) -> bool {
        self.has_people() || self.has_attachments()
    }

    /// The event has a description; without one its frame is left out instead of standing empty.
    pub fn has_body(&self) -> bool {
        let s = &self.source;
        if s.is_html {
            !message_html::html_to_plain_text(&s.body).trim().is_empty() || s.body.to_ascii_lowercase().contains("<img")
        } else {
            !s.body.trim().is_empty()
        }
    }

    /// The description as HTML for the message frame.
    pub fn body_html(&self) -> String {
        if self.source.is_html { self.source.body.clone() } else { message_html::text_body(&self.source.body) }
    }
}

/// Lower case with Turkish's dotted and dotless i taken as one letter, to compare words whatever their case.
fn fold(value: &str) -> String {
    value.chars().flat_map(char::to_lowercase).filter(|c| *c != '\u{307}').map(|c| if c == 'ı' { 'i' } else { c }).collect()
}

fn subject_or_none(subject: &str) -> &str {
    if subject.trim().is_empty() { text(S::Common_NoSubject) } else { subject }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calendar::fixtures::{at, event, zone};
    use postaci_ews::model::{FreeBusyStatus, MailboxAddress};

    fn person(name: &str, address: &str) -> MailboxAddress {
        MailboxAddress { name: Some(name.into()), address: address.into() }
    }

    fn planning(meeting: bool) -> CalendarEvent {
        CalendarEvent {
            organizer: Some(person("Selin", "selin@sirket.com")),
            my_response: if meeting { ResponseType::Accept } else { ResponseType::Organizer },
            is_meeting: meeting,
            ..event("E", "Planlama", at(2026, 12, 16, 10, 0), at(2026, 12, 16, 11, 0))
        }
    }

    fn source(e: CalendarEvent, attendees: Vec<Attendee>, files: Option<Vec<AttachmentInfo>>) -> CalendarEventDetail {
        CalendarEventDetail {
            event: e,
            body: String::new(),
            is_html: true,
            required_attendees: attendees,
            optional_attendees: vec![],
            reminder_minutes: None,
            join_url: None,
            attachments: files,
        }
    }

    fn detail(meeting: bool, attendees: Vec<Attendee>, files: Option<Vec<AttachmentInfo>>) -> CalendarDetail {
        CalendarDetail::new(source(planning(meeting), attendees, files), false, false, None, None, None)
    }

    fn people() -> Vec<Attendee> {
        vec![Attendee { mailbox: person("Can", "can@sirket.com"), response: ResponseType::Accept }]
    }

    fn files() -> Option<Vec<AttachmentInfo>> {
        Some(vec![AttachmentInfo {
            id: "1".into(),
            name: "Sunum.pptx".into(),
            content_type: None,
            content_id: None,
            size: 10,
            is_inline: false,
            is_item_attachment: false,
        }])
    }

    #[test]
    fn a_plain_appointment_has_no_card() {
        let d = detail(false, vec![], None);
        assert!(!d.has_people());
        assert!(!d.has_prep_card());
    }

    #[test]
    fn a_meeting_shows_its_people_without_lines() {
        let d = detail(true, people(), None);
        assert!(d.has_prep_card());
        assert!(d.has_people());
        assert!(d.has_response());
        assert!(!d.show_attachments_divider());
    }

    #[test]
    fn the_organizer_line_is_left_out_when_you_organize() {
        assert!(detail(true, people(), None).show_organizer());
        assert!(!detail(false, vec![], None).show_organizer());
    }

    #[test]
    fn the_organizer_comes_first_once_and_you_are_marked() {
        let attendees = vec![
            Attendee { mailbox: person("Can", "can@sirket.com"), response: ResponseType::Tentative },
            Attendee { mailbox: person("Selin", "SELIN@sirket.com"), response: ResponseType::Organizer },
            Attendee { mailbox: person("Ben", "ben@sirket.com"), response: ResponseType::Accept },
        ];
        let e = CalendarEvent { location: "Oda 1".into(), ..planning(true) };
        let d = CalendarDetail::new(source(e, attendees, None), false, false, None, Some("ben@sirket.com".into()), None);
        assert_eq!(d.attendee_marks().iter().map(|m| m.name.as_str()).collect::<Vec<_>>(), ["Selin", "Ben", "Can"], "then by answer");
        assert_eq!(d.attendee_marks().iter().map(|m| m.role.as_str()).collect::<Vec<_>>(), ["düzenleyen", "siz", ""]);
        assert_eq!(d.place_text(), "Oda 1 · Düzenleyen: Selin");
        assert!(d.is_accepted());
        assert!(d.attendance_pills().iter().any(|p| p.text == "1 belirsiz"));
    }

    #[test]
    fn your_own_meeting_says_you_organize_it_and_offers_no_answers() {
        let meeting = CalendarEvent { is_meeting: true, location: "Oda 1".into(), ..planning(false) };
        let d = CalendarDetail::new(source(meeting, vec![], None), false, false, None, Some("selin@sirket.com".into()), None);
        assert_eq!(d.place_text(), "Oda 1 · Düzenleyen sizsiniz");
        assert!(!d.can_respond());
        assert!(d.can_edit());
        assert_eq!(d.attendee_marks()[0].role, "düzenleyen · siz");
        let appointment = CalendarEvent { location: "Oda 1".into(), ..planning(false) };
        assert_eq!(CalendarDetail::new(source(appointment, vec![], None), false, false, None, None, None).place_text(), "Oda 1");
    }

    #[test]
    fn whether_the_time_is_free_shows_only_while_your_answer_is_awaited() {
        let (start, end) = (at(2026, 12, 17, 10, 0), at(2026, 12, 17, 11, 0));
        let other = event("O", "Bütçe", at(2026, 12, 17, 10, 30), at(2026, 12, 17, 12, 0));
        let for_response = |response| {
            let meeting = CalendarEvent {
                organizer: Some(person("Can", "can@sirket.com")),
                my_response: response,
                is_meeting: true,
                free_busy: FreeBusyStatus::Busy,
                ..event("M", "Müşteri", start, end)
            };
            let status = TimeStatus::of(&[meeting.clone(), other.clone()], &start, &end, Some(&meeting));
            CalendarDetail::new(source(meeting, vec![], None), false, false, None, None, Some(status))
        };
        let waiting = for_response(ResponseType::NoResponseReceived);
        assert_eq!(waiting.status().map(|s| s.conflict_subject()).as_deref(), Some("Bütçe"));
        let now = at(2026, 12, 16, 9, 0).with_timezone(&zone());
        assert_eq!(waiting.relative_day_text(&now), "Yarın");
        assert!(for_response(ResponseType::Accept).status().is_none());
        assert!(for_response(ResponseType::Accept).is_accepted());
    }

    #[test]
    fn files_alone_make_a_card_without_a_line_above_them() {
        let d = detail(false, vec![], files());
        assert!(d.has_prep_card());
        assert!(!d.show_attachments_divider());
    }

    #[test]
    fn a_line_divides_the_people_from_the_files() {
        let d = detail(true, people(), files());
        assert!(d.has_prep_card());
        assert!(d.show_attachments_divider());
    }

    #[test]
    fn only_your_own_events_your_meetings_and_cancelled_ones_can_be_deleted() {
        assert!(detail(false, vec![], None).can_delete());
        let attending = detail(true, people(), None);
        assert!(!attending.can_delete());
        assert!(attending.can_respond());
        assert!(attending.show_toolbar_separator() == (attending.can_respond() && attending.can_delete()));
        let cancelled = CalendarDetail::new(source(CalendarEvent { is_cancelled: true, ..planning(true) }, vec![], None), false, false, None, None, None);
        assert!(cancelled.can_delete());
        assert!(!cancelled.can_respond());
        assert!(!cancelled.can_edit());
        let own_meeting = CalendarEvent { is_meeting: true, ..planning(false) };
        assert!(CalendarDetail::new(source(own_meeting, vec![], None), false, false, None, None, None).can_delete());
    }

    #[test]
    fn the_join_tooltip_names_the_server() {
        let d = CalendarDetail::new(source(planning(true), vec![], None), false, false, Some("https://meet.jit.si/Planlama".into()), None, None);
        assert_eq!(d.join_tooltip(), "meet.jit.si adresinde açılır");
        assert_eq!(detail(true, vec![], None).join_tooltip(), "");
    }

    #[test]
    fn a_description_counts_when_it_has_text_or_a_picture() {
        let with = |body: &str, is_html: bool| {
            let s = CalendarEventDetail { body: body.into(), is_html, ..source(planning(false), vec![], None) };
            CalendarDetail::new(s, false, false, None, None, None)
        };
        assert!(!with("<html><body><p> </p></body></html>", true).has_body());
        assert!(with("<p>Gündem</p>", true).has_body());
        assert!(with("<p><IMG src=\"cid:a\"></p>", true).has_body());
        assert!(with("Gündem", false).has_body());
        assert!(!with("  ", false).has_body());
        assert_eq!(with("<p>Gündem</p>", true).body_html(), "<p>Gündem</p>");
        assert!(with("a < b", false).body_html().contains("a &lt; b"));
    }

    fn entry(e: CalendarEvent) -> CalendarEntry {
        CalendarEntry { day: local(&e.start, zone()).date(), event: e }
    }

    #[test]
    fn a_cancelled_entry_says_so_and_fades() {
        let now = at(2026, 12, 16, 12, 0);
        let cancelled = entry(CalendarEvent { is_cancelled: true, ..event("A", "Bütçe", at(2026, 12, 17, 9, 0), at(2026, 12, 17, 10, 0)) });
        assert_eq!(cancelled.subject(), "İptal edildi: Bütçe");
        assert_eq!(cancelled.opacity(&now), 0.55);
        assert_eq!(cancelled.status(), StatusKind::Cancelled);
        assert!(!cancelled.can_edit());
        assert_eq!(entry(event("B", "Bitti", at(2026, 12, 16, 9, 0), at(2026, 12, 16, 12, 0))).opacity(&now), 0.65);
        assert_eq!(entry(event("C", "Gelecek", at(2026, 12, 16, 13, 0), at(2026, 12, 16, 14, 0))).opacity(&now), 1.0);
        assert_eq!(entry(event("D", " ", at(2026, 12, 16, 13, 0), at(2026, 12, 16, 14, 0))).subject(), "(Konu yok)");
    }

    #[test]
    fn a_cancelled_subject_that_already_says_so_is_not_prefixed_again() {
        let mut cancelled = event("A", "İptal edildi: Tedarikçi değerlendirmesi", at(2026, 12, 16, 9, 0), at(2026, 12, 16, 10, 0));
        cancelled.is_cancelled = true;
        assert_eq!(entry(cancelled.clone()).subject(), "İptal edildi: Tedarikçi değerlendirmesi");
        cancelled.subject = "iptal EDİLDİ: Bütçe".into();
        assert_eq!(entry(cancelled.clone()).subject(), "iptal EDİLDİ: Bütçe");
        cancelled.subject = "Bütçe".into();
        assert_eq!(entry(cancelled).subject(), "İptal edildi: Bütçe");
    }

    #[test]
    fn an_entry_before_the_range_is_listed_under_the_first_day() {
        let today = NaiveDate::from_ymd_opt(2026, 12, 14).unwrap();
        let long = CalendarEntry { event: event("A", "Fuar", at(2026, 12, 10, 9, 0), at(2026, 12, 15, 17, 0)), day: today };
        assert_eq!(long.day_header(today), "Bugün · Pazartesi, 14 Aralık");
        assert_eq!(long.day_header(today.pred_opt().unwrap()), "Yarın · Pazartesi, 14 Aralık");
        assert_eq!(long.day_header(today.succ_opt().unwrap()), "Pazartesi, 14 Aralık");
    }

    #[test]
    fn an_entry_reads_its_times_and_answer() {
        let all_day = entry(CalendarEvent { is_all_day: true, ..event("A", "Fuar", at(2026, 12, 16, 0, 0), at(2026, 12, 17, 0, 0)) });
        assert_eq!(all_day.time_text(zone()), "Tüm gün");
        assert_eq!(all_day.start_text(zone()), "Tüm gün");
        let meeting = entry(CalendarEvent { location: "Oda 2".into(), ..planning(true) });
        assert_eq!(meeting.time_text(zone()), "10:00 – 11:00");
        assert_eq!(meeting.start_text(zone()), "10:00");
        assert!(meeting.has_response_pill());
        assert!(!meeting.has_response_line());
        assert!(!meeting.can_edit());
        let own = entry(CalendarEvent { is_meeting: true, ..planning(false) });
        assert!(own.has_response_line());
        assert!(own.can_edit());
        let now = at(2026, 12, 16, 8, 0).with_timezone(&zone());
        assert_eq!(meeting.accessible_name(&now), "Planlama, Bugün · Çarşamba, 16 Aralık, 10:00 – 11:00, Oda 2, Kabul edildi");
    }
}
