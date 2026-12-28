//! The meeting band of the reading pane (C# `MeetingInvitationViewModel`, `MeetingReply`): the meeting a meeting
//! message is for. For an invitation: when and where, whether the time is free in the calendar, and the answer
//! already given. For a cancellation: that it is cancelled, and whether it is still in the calendar. For an
//! attendee's answer: who answered what, and when the meeting is.

use super::format::{self, AttendanceKind, TimeStatus};
use crate::clock::Zone;
use crate::format::accessible_join;
use crate::strings::{fmt, text, S};
use postaci_ews::model::{CalendarEvent, MeetingInvitation, ResponseType, Time};

fn starts_with_ignore_case(s: &str, prefix: &str) -> bool {
    s.get(..prefix.len()).is_some_and(|p| p.eq_ignore_ascii_case(prefix))
}

/// An invitation to a meeting ("IPM.Schedule.Meeting.Request").
pub fn is_invitation(class: &str) -> bool {
    starts_with_ignore_case(class, "IPM.Schedule.Meeting.Request")
}

/// A meeting's cancellation ("IPM.Schedule.Meeting.Canceled").
pub fn is_cancellation(class: &str) -> bool {
    starts_with_ignore_case(class, "IPM.Schedule.Meeting.Canceled")
}

/// The answer a meeting response carries in its class ("IPM.Schedule.Meeting.Resp.Pos"…); none for other messages.
pub fn reply_response_of(class: &str) -> Option<ResponseType> {
    const PREFIX: &str = "IPM.Schedule.Meeting.Resp.";
    if !starts_with_ignore_case(class, PREFIX) {
        return None;
    }
    let kind = &class[PREFIX.len()..];
    if starts_with_ignore_case(kind, "Pos") {
        Some(ResponseType::Accept)
    } else if starts_with_ignore_case(kind, "Tent") {
        Some(ResponseType::Tentative)
    } else if starts_with_ignore_case(kind, "Neg") {
        Some(ResponseType::Decline)
    } else {
        None
    }
}

/// A message whose band shows a meeting (read with it when opened, never kept or read ahead).
pub fn is_meeting_message(class: &str) -> bool {
    is_invitation(class) || is_cancellation(class) || reply_response_of(class).is_some()
}

/// An attendee's answer to a meeting you organize: who answered, and what.
#[derive(Debug, Clone, PartialEq)]
pub struct MeetingReply {
    pub responder: String,
    pub response: ResponseType,
}

/// The meeting a meeting message in the reading pane is for, as its band shows it.
#[derive(Debug, Clone, PartialEq)]
pub struct MeetingBand {
    meeting: MeetingInvitation,
    calendar_item: Option<CalendarEvent>,
    reply: Option<MeetingReply>,
    status: TimeStatus,
    is_cancellation: bool,
    is_removed_from_calendar: bool,
    is_changing_response: bool,
}

impl MeetingBand {
    /// `calendar` holds the calendar's events in the meeting's time; `now` is when the message is read.
    pub fn new(meeting: MeetingInvitation, calendar: &[CalendarEvent], is_cancellation: bool, reply: Option<MeetingReply>, now: Time) -> MeetingBand {
        let calendar_item = calendar_item_of(&meeting, calendar);
        // Never over for a series, whose first meeting's times are all an invitation gives.
        let is_over = !meeting.is_series && meeting.end <= now;
        let status = if is_over { TimeStatus::over() } else { TimeStatus::of(calendar, &meeting.start, &meeting.end, calendar_item.as_ref()) };
        MeetingBand {
            is_removed_from_calendar: is_cancellation && calendar_item.is_none(),
            meeting,
            calendar_item,
            reply,
            status,
            is_cancellation,
            is_changing_response: false,
        }
    }

    /// A cancellation's band: "Toplantı iptal edildi", the time struck through, the page faded.
    pub fn is_cancellation(&self) -> bool {
        self.is_cancellation
    }

    /// An answer's band: "Burak Şahin kabul etti", then when and where.
    pub fn is_reply(&self) -> bool {
        self.reply.is_some()
    }

    /// An invitation's band: the time free or not, and the answers.
    pub fn is_invitation(&self) -> bool {
        !self.is_cancellation && !self.is_reply()
    }

    pub fn reply_text(&self) -> String {
        match &self.reply {
            None => String::new(),
            Some(r) => {
                let key = match r.response {
                    ResponseType::Accept => S::Meeting_ReplyAccepted,
                    ResponseType::Tentative => S::Meeting_ReplyTentative,
                    _ => S::Meeting_ReplyDeclined,
                };
                fmt(key, &[&r.responder])
            }
        }
    }

    /// The answer's mark: a check on green, a question mark on amber, a cross on red.
    pub fn reply_kind(&self) -> AttendanceKind {
        match self.reply.as_ref().map(|r| r.response) {
            Some(ResponseType::Accept) => AttendanceKind::Accepted,
            Some(ResponseType::Tentative) => AttendanceKind::Tentative,
            _ => AttendanceKind::Declined,
        }
    }

    /// The cancelled meeting is off the calendar: removed here, or elsewhere (Outlook, the phone) before.
    pub fn is_removed_from_calendar(&self) -> bool {
        self.is_removed_from_calendar
    }

    /// The cancelled meeting is still in the calendar: "Takvimden kaldır" shows.
    pub fn can_remove_from_calendar(&self) -> bool {
        self.is_cancellation && !self.is_removed_from_calendar
    }

    pub fn mark_removed_from_calendar(&mut self) {
        self.is_removed_from_calendar = true;
    }

    /// Whether the time is free matters only for a meeting you are invited to.
    pub fn show_status(&self) -> bool {
        self.is_invitation()
    }

    /// Whether the time is free in the calendar (the meeting's own calendar item aside).
    pub fn status(&self) -> &TimeStatus {
        &self.status
    }

    /// The meeting has ended: accepting is no longer the suggested answer.
    pub fn is_over(&self) -> bool {
        self.status.is_over()
    }

    /// A cancelled meeting's calendar page is faded.
    pub fn day_opacity(&self) -> f32 {
        if self.is_cancellation { 0.55 } else { 1.0 }
    }

    /// The small calendar page: the month, short ("EKİ"), and the day.
    pub fn month_text(&self, zone: Zone) -> String {
        format::month_abbrev(&self.meeting.start, zone)
    }

    pub fn day_text(&self, zone: Zone) -> String {
        format::day_number(&self.meeting.start, zone)
    }

    /// "Perşembe 29 Ekim · 14:00 – 15:00"; "… · Tüm gün" for an all-day meeting.
    pub fn when_text(&self, zone: Zone) -> String {
        format::when(&self.meeting.start, &self.meeting.end, self.meeting.is_all_day, zone)
    }

    /// How long it is ("(1 sa 30 dk)"); none for a one-day all-day meeting.
    pub fn duration_text(&self, zone: Zone) -> String {
        format::meeting_duration(&self.meeting.start, &self.meeting.end, self.meeting.is_all_day, zone)
    }

    /// "Toplantı Odası 2 · Düzenleyen: Can Öztürk": what of the two is known (an answer's organizer is you).
    pub fn place_text(&self) -> String {
        let location = self.meeting.location.trim();
        let organizer = self.meeting.organizer.as_ref().filter(|_| !self.is_reply()).map(|o| fmt(S::Calendar_OrganizerFormat, &[&o.display()]));
        [(!location.is_empty()).then(|| location.to_owned()), organizer].into_iter().flatten().collect::<Vec<_>>().join(" · ")
    }

    pub fn has_place(&self) -> bool {
        !self.place_text().is_empty()
    }

    /// The answer already given; a declined meeting leaves the calendar, so it is never known here.
    pub fn response(&self) -> ResponseType {
        self.calendar_item.as_ref().map(|e| e.my_response).unwrap_or_default()
    }

    /// Answered already: the answer shows instead of the buttons.
    pub fn is_answered(&self) -> bool {
        self.is_invitation() && matches!(self.response(), ResponseType::Accept | ResponseType::Tentative) && !self.is_changing_response
    }

    pub fn show_buttons(&self) -> bool {
        self.is_invitation() && !self.is_answered()
    }

    pub fn answered_text(&self) -> &'static str {
        text(if self.response() == ResponseType::Tentative { S::Invite_AnsweredTentative } else { S::Invite_Accepted })
    }

    /// "Yanıtı değiştir": the buttons are back.
    pub fn change_response(&mut self) {
        self.is_changing_response = true;
    }

    /// What the calendar should open on: the meeting's calendar item (or its day when there is none).
    pub fn calendar_item_id(&self) -> String {
        self.calendar_item.as_ref().map(|e| e.item_id.id.clone()).unwrap_or_default()
    }

    pub fn calendar_start(&self) -> Time {
        self.calendar_item.as_ref().map_or(self.meeting.start, |e| e.start)
    }

    pub fn accessible_name(&self, zone: Zone) -> String {
        let when = self.when_text(zone);
        let place = self.place_text();
        if self.is_cancellation {
            let removed = if self.is_removed_from_calendar { text(S::Meeting_RemovedFromCalendar) } else { "" };
            accessible_join(&[text(S::Mail_MeetingCancelled), &when, &place, removed])
        } else if self.is_reply() {
            accessible_join(&[&self.reply_text(), &when, &place])
        } else {
            let answered = if self.is_answered() { self.answered_text() } else { "" };
            accessible_join(&[&when, &place, &self.status.describe(zone), answered])
        }
    }
}

/// The calendar item Exchange made for the meeting: by id, or (a recurring meeting's calendar shows an occurrence,
/// whose id differs) the meeting with the same times and organizer.
fn calendar_item_of(meeting: &MeetingInvitation, calendar: &[CalendarEvent]) -> Option<CalendarEvent> {
    let by_id = meeting.calendar_item_id.as_ref().and_then(|id| calendar.iter().find(|e| e.item_id.id == id.id));
    let address = |a: Option<&postaci_ews::model::MailboxAddress>| a.map(|a| a.address.to_lowercase());
    by_id
        .or_else(|| {
            calendar.iter().find(|e| {
                e.is_meeting && e.start == meeting.start && e.end == meeting.end && address(e.organizer.as_ref()) == address(meeting.organizer.as_ref())
            })
        })
        .cloned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calendar::fixtures::{at, zone};
    use postaci_ews::model::{FreeBusyStatus, ItemId, MailboxAddress};

    fn can() -> MailboxAddress {
        MailboxAddress { name: Some("Can Öztürk".into()), address: "can@sirket.com".into() }
    }

    /// The day before the meeting.
    fn before() -> Time {
        at(2026, 10, 28, 9, 0)
    }

    fn me() -> MailboxAddress {
        MailboxAddress { name: Some("Deniz Kaya".into()), address: "deniz@sirket.com".into() }
    }

    fn meeting(organizer: MailboxAddress) -> MeetingInvitation {
        MeetingInvitation {
            start: at(2026, 10, 29, 14, 0),
            end: at(2026, 10, 29, 15, 0),
            is_all_day: false,
            location: "Toplantı Odası 2".into(),
            organizer: Some(organizer),
            calendar_item_id: Some(ItemId::new("CAL1", Some("k".into()))),
            is_series: false,
        }
    }

    fn item(id: &str, response: ResponseType, organizer: MailboxAddress, cancelled: bool) -> CalendarEvent {
        CalendarEvent {
            item_id: ItemId::new(id, Some("k".into())),
            subject: "Müşteri hazırlığı".into(),
            start: at(2026, 10, 29, 14, 0),
            end: at(2026, 10, 29, 15, 0),
            is_all_day: false,
            location: String::new(),
            organizer: Some(organizer),
            my_response: response,
            is_meeting: true,
            is_cancelled: cancelled,
            is_recurring: false,
            is_private: false,
            free_busy: if cancelled { FreeBusyStatus::Free } else { FreeBusyStatus::Busy },
        }
    }

    #[test]
    fn an_answer_given_elsewhere_shows_instead_of_the_buttons_until_changed() {
        // A recurring meeting's calendar shows an occurrence (another id): it is found by its times and organizer.
        let mut band = MeetingBand::new(meeting(can()), &[item("OCC7", ResponseType::Tentative, can(), false)], false, None, before());
        assert!(band.is_answered());
        assert!(!band.show_buttons());
        assert_eq!(band.answered_text(), "Belki dediniz, takviminizde");
        assert!(band.status().is_free()); // its own calendar item is no conflict
        assert_eq!(band.calendar_item_id(), "OCC7");
        band.change_response();
        assert!(!band.is_answered());
        assert!(band.show_buttons());
    }

    #[test]
    fn not_answered_yet_shows_the_buttons() {
        let band = MeetingBand::new(meeting(can()), &[item("CAL1", ResponseType::NoResponseReceived, can(), false)], false, None, before());
        assert!(!band.is_answered());
        assert!(band.show_buttons());
        assert_eq!(band.response(), ResponseType::NoResponseReceived);
    }

    #[test]
    fn a_recurring_meetings_calendar_item_is_found_by_time_and_organizer() {
        let other = MailboxAddress { name: None, address: "baska@sirket.com".into() };
        let calendar = [item("X", ResponseType::Accept, other, false), item("OCC2", ResponseType::Accept, MailboxAddress { address: "CAN@sirket.com".into(), ..can() }, false)];
        let band = MeetingBand::new(meeting(can()), &calendar, false, None, before());
        assert_eq!(band.calendar_item_id(), "OCC2");
        assert_eq!(band.calendar_start(), at(2026, 10, 29, 14, 0));
        // By id first, wherever it is in the list.
        let by_id = MeetingBand::new(meeting(can()), &[item("OCC2", ResponseType::Accept, can(), false), item("CAL1", ResponseType::Tentative, can(), false)], false, None, before());
        assert_eq!(by_id.calendar_item_id(), "CAL1");
        // Nothing in the calendar: the meeting's own time.
        let none = MeetingBand::new(MeetingInvitation { start: at(2026, 10, 29, 9, 0), ..meeting(can()) }, &[], false, None, before());
        assert_eq!((none.calendar_item_id(), none.calendar_start()), (String::new(), at(2026, 10, 29, 9, 0)));
    }

    #[test]
    fn while_the_meeting_is_in_the_calendar_the_band_offers_to_remove_it() {
        let mut band = MeetingBand::new(meeting(can()), &[item("CAL1", ResponseType::Accept, can(), true)], true, None, before());
        assert!(band.is_cancellation());
        assert!(band.can_remove_from_calendar());
        assert!(!band.is_removed_from_calendar());
        // Nothing to answer, and no clash to report for a meeting that is not taking place.
        assert!(!band.show_buttons());
        assert!(!band.is_answered());
        assert!(!band.show_status());
        assert!(band.accessible_name(zone()).starts_with(text(S::Mail_MeetingCancelled)));
        assert_eq!(band.day_opacity(), 0.55);
        band.mark_removed_from_calendar();
        assert!(!band.can_remove_from_calendar());
        assert!(band.is_removed_from_calendar());
        assert!(band.accessible_name(zone()).ends_with(text(S::Meeting_RemovedFromCalendar)));
    }

    #[test]
    fn a_meeting_already_off_the_calendar_shows_as_removed() {
        let band = MeetingBand::new(meeting(can()), &[], true, None, before());
        assert!(!band.can_remove_from_calendar());
        assert!(band.is_removed_from_calendar());
    }

    #[test]
    fn an_invitation_still_asks_for_an_answer() {
        let band = MeetingBand::new(meeting(can()), &[], false, None, before());
        assert!(band.is_invitation());
        assert!(!band.is_cancellation());
        assert!(!band.can_remove_from_calendar());
        assert!(!band.is_removed_from_calendar());
        assert!(band.show_buttons());
        assert!(band.show_status());
        assert_eq!(band.day_opacity(), 1.0);
        assert_eq!(band.place_text(), "Toplantı Odası 2 · Düzenleyen: Can Öztürk");
        assert_eq!(band.month_text(zone()), "EKİ");
        assert_eq!(band.day_text(zone()), "29");
    }

    #[test]
    fn a_reply_is_known_by_its_class() {
        assert_eq!(reply_response_of("IPM.Schedule.Meeting.Resp.Pos"), Some(ResponseType::Accept));
        assert_eq!(reply_response_of("IPM.Schedule.Meeting.Resp.Tent"), Some(ResponseType::Tentative));
        assert_eq!(reply_response_of("ipm.schedule.meeting.resp.neg"), Some(ResponseType::Decline));
        assert!(is_meeting_message("IPM.Schedule.Meeting.Resp.Pos"));
    }

    #[test]
    fn other_messages_are_no_replies() {
        for class in ["IPM.Schedule.Meeting.Request", "IPM.Schedule.Meeting.Canceled", "IPM.Note", "", "IPM.Schedule.Meeting.Resp.X"] {
            assert_eq!(reply_response_of(class), None, "{class}");
        }
        assert!(is_invitation("IPM.Schedule.Meeting.Request") && is_cancellation("IPM.Schedule.Meeting.Canceled"));
        assert!(!is_meeting_message("IPM.Note") && !is_meeting_message("IPM.Schedule.Meeting.Resp.X"));
    }

    #[test]
    fn the_band_says_who_answered_what_and_offers_nothing_to_do() {
        let reply = MeetingReply { responder: "Burak Şahin".into(), response: ResponseType::Accept };
        let band = MeetingBand::new(meeting(me()), &[item("CAL1", ResponseType::Organizer, me(), false)], false, Some(reply), before());
        assert!(band.is_reply());
        assert!(!band.is_invitation());
        assert_eq!(band.reply_text(), fmt(S::Meeting_ReplyAccepted, &[&"Burak Şahin"]));
        assert_eq!(band.reply_kind(), AttendanceKind::Accepted);
        assert!(!band.show_buttons());
        assert!(!band.is_answered());
        assert!(!band.show_status());
        assert!(!band.can_remove_from_calendar());
        assert!(!band.is_removed_from_calendar());
        // The organizer is you: only the place is said.
        assert_eq!(band.place_text(), "Toplantı Odası 2");
        assert!(band.has_place());
        assert_eq!(band.calendar_item_id(), "CAL1");
        assert!(band.accessible_name(zone()).starts_with(&band.reply_text()));
    }

    #[test]
    fn tentative_and_declined_answers_read_as_such() {
        for (response, key, kind) in [
            (ResponseType::Tentative, S::Meeting_ReplyTentative, AttendanceKind::Tentative),
            (ResponseType::Decline, S::Meeting_ReplyDeclined, AttendanceKind::Declined),
        ] {
            let band = MeetingBand::new(meeting(me()), &[], false, Some(MeetingReply { responder: "Burak Şahin".into(), response }), before());
            assert_eq!(band.reply_text(), fmt(key, &[&"Burak Şahin"]));
            assert_eq!(band.reply_kind(), kind);
        }
    }

    #[test]
    fn the_band_reads_when_and_how_long() {
        let band = MeetingBand::new(MeetingInvitation { end: at(2026, 10, 29, 15, 30), ..meeting(can()) }, &[], false, None, before());
        assert_eq!(band.when_text(zone()).replace('\u{202f}', " "), "Perşembe 29 Ekim · 14:00 – 15:30");
        assert_eq!(band.duration_text(zone()), "(1\u{a0}sa\u{a0}30\u{a0}dk)"); // wraps whole
        let name = band.accessible_name(zone());
        assert!(name.contains(text(S::Invite_Free)), "{name}");
    }

    #[test]
    fn once_the_meeting_has_ended_the_band_says_so_and_can_still_be_answered() {
        let busy = CalendarEvent { is_meeting: false, organizer: None, ..item("O", ResponseType::Accept, me(), false) };
        let end = at(2026, 10, 29, 15, 0);
        let running = MeetingBand::new(meeting(can()), std::slice::from_ref(&busy), false, None, end - chrono::Duration::minutes(1));
        assert!(!running.is_over() && running.status().status_text() == text(S::Invite_Conflict));
        let over = MeetingBand::new(meeting(can()), std::slice::from_ref(&busy), false, None, end);
        assert!(over.is_over() && over.show_buttons());
        assert_eq!(over.status().describe(zone()), text(S::Invite_Over));
        assert!(over.accessible_name(zone()).contains(text(S::Invite_Over)));
        // An invitation to a series carries only its first meeting's times.
        let series = MeetingBand::new(MeetingInvitation { is_series: true, ..meeting(can()) }, &[], false, None, end);
        assert!(!series.is_over() && series.status().is_free());
    }
}
