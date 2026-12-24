//! Getting ready for a meeting (C# `MeetingPrep`, `AttendeeMark`, `AttendancePill`): how the attendees answered.

use super::format::AttendanceKind;
use crate::format::accessible_join;
use crate::strings::{fmt, text, S};
use postaci_ews::model::{Attendee, ResponseType};

const MAX_NAMES: usize = 6;

/// One count of the attendance ("5 kabul") and its kind.
#[derive(Debug, Clone, PartialEq)]
pub struct AttendancePill {
    pub kind: AttendanceKind,
    pub text: String,
}

/// An attendee in a meeting's details: the name after a dot in the color of their answer, then a faint role
/// ("düzenleyen", "siz") when there is one.
#[derive(Debug, Clone, PartialEq)]
pub struct AttendeeMark {
    pub name: String,
    pub kind: AttendanceKind,
    pub answer: String,
    pub role: String,
}

impl AttendeeMark {
    /// `self_address` is the signed-in user's, whose row says "siz". The organizer first, then by answer: accepted,
    /// tentative, declined and, last, no answer; within one the invitation's order stays.
    pub fn from(attendees: &[Attendee], self_address: Option<&str>) -> Vec<AttendeeMark> {
        let mut people: Vec<&Attendee> = attendees.iter().collect();
        people.sort_by_key(|a| match a.response {
            ResponseType::Organizer => 0,
            ResponseType::Accept => 1,
            ResponseType::Tentative => 2,
            ResponseType::Decline => 3,
            ResponseType::NoResponseReceived | ResponseType::Unknown => 4,
        });
        people
            .into_iter()
            .map(|a| {
                let mut roles = Vec::new();
                if a.response == ResponseType::Organizer {
                    roles.push(text(S::Calendar_OrganizerRole));
                }
                if self_address.is_some_and(|s| !s.is_empty() && s.eq_ignore_ascii_case(&a.mailbox.address)) {
                    roles.push(text(S::Calendar_YouRole));
                }
                let (kind, answer) = match a.response {
                    ResponseType::Accept => (AttendanceKind::Accepted, text(S::Response_Accepted)),
                    ResponseType::Tentative => (AttendanceKind::Tentative, text(S::Response_Tentative)),
                    ResponseType::Decline => (AttendanceKind::Declined, text(S::Response_Declined)),
                    // The organizer goes as accepted; the rest have not answered.
                    ResponseType::Organizer => (AttendanceKind::Accepted, ""),
                    _ => (AttendanceKind::NoResponse, text(S::Response_NotResponded)),
                };
                AttendeeMark { name: a.mailbox.display().to_owned(), kind, answer: answer.to_owned(), role: roles.join(" · ") }
            })
            .collect()
    }

    /// "Elif Kaya, düzenleyen, Kabul edildi": what screen readers say instead of the dot's color.
    pub fn accessible_name(&self) -> String {
        accessible_join(&[&self.name, &self.role, &self.answer])
    }
}

/// The counts one by one, each with its kind (the organizer and zeros left out).
pub fn attendance_pills(attendees: &[Attendee]) -> Vec<AttendancePill> {
    let answers: Vec<ResponseType> = attendees.iter().map(|a| a.response).filter(|r| *r != ResponseType::Organizer).collect();
    let count = |f: &dyn Fn(ResponseType) -> bool| answers.iter().filter(|r| f(**r)).count();
    [
        (AttendanceKind::Accepted, count(&|r| r == ResponseType::Accept), S::Prep_Accepted),
        (AttendanceKind::Tentative, count(&|r| r == ResponseType::Tentative), S::Prep_Tentative),
        (AttendanceKind::Declined, count(&|r| r == ResponseType::Decline), S::Prep_Declined),
        (AttendanceKind::NoResponse, count(&is_unanswered), S::Prep_NoResponse),
    ]
    .into_iter()
    .filter(|(_, n, _)| *n > 0)
    .map(|(kind, n, format)| AttendancePill { kind, text: fmt(format, &[&n]) })
    .collect()
}

/// "5 kabul, 1 belirsiz, 1 reddetti, 2 yanıt yok", or none without attendees.
pub fn attendance_text(attendees: &[Attendee]) -> Option<String> {
    let pills = attendance_pills(attendees);
    (!pills.is_empty()).then(|| pills.into_iter().map(|p| p.text).collect::<Vec<_>>().join(", "))
}

/// "Reddeden: Burak · Yanıt yok: Mert, Deniz" (at most six names, then "+N"), or none when nobody declined or is
/// silent.
pub fn pending_text(attendees: &[Attendee]) -> Option<String> {
    let names = |f: &dyn Fn(ResponseType) -> bool| -> Vec<&str> { attendees.iter().filter(|a| f(a.response)).map(|a| a.mailbox.display()).collect() };
    let (declined, unanswered) = (names(&|r| r == ResponseType::Decline), names(&is_unanswered));
    let mut budget = MAX_NAMES;
    let mut shown = |names: &[&str]| {
        let shown = &names[..names.len().min(budget)];
        budget -= shown.len();
        let text = shown.join(", ");
        if names.len() > shown.len() { format!("{text} +{}", names.len() - shown.len()) } else { text }
    };
    let mut parts = Vec::new();
    if !declined.is_empty() {
        parts.push(fmt(S::Prep_DeclinedBy, &[&shown(&declined)]));
    }
    if !unanswered.is_empty() {
        parts.push(fmt(S::Prep_NoResponseFrom, &[&shown(&unanswered)]));
    }
    (!parts.is_empty()).then(|| parts.join(" · "))
}

fn is_unanswered(r: ResponseType) -> bool {
    matches!(r, ResponseType::NoResponseReceived | ResponseType::Unknown)
}

#[cfg(test)]
mod tests {
    use super::*;
    use postaci_ews::model::MailboxAddress;

    fn a(name: &str, response: ResponseType) -> Attendee {
        Attendee { mailbox: MailboxAddress { name: Some(name.into()), address: format!("{}@sirket.com", name.to_lowercase()) }, response }
    }

    #[test]
    fn attendance_counts_without_the_organizer_and_zeros() {
        let attendees = [
            a("Can", ResponseType::Organizer),
            a("Elif", ResponseType::Accept),
            a("Ayşe", ResponseType::Accept),
            a("Mert", ResponseType::NoResponseReceived),
            a("Deniz", ResponseType::Unknown),
            a("Burak", ResponseType::Decline),
        ];
        assert_eq!(attendance_text(&attendees).as_deref(), Some("2 kabul, 1 reddetti, 2 yanıt yok"));
        assert_eq!(attendance_text(&[a("Can", ResponseType::Organizer)]), None);
    }

    #[test]
    fn attendance_as_pills() {
        let attendees =
            [a("Can", ResponseType::Organizer), a("Elif", ResponseType::Accept), a("Ayşe", ResponseType::Tentative), a("Mert", ResponseType::Unknown)];
        let pills = attendance_pills(&attendees);
        assert_eq!(pills.iter().map(|p| p.kind).collect::<Vec<_>>(), [AttendanceKind::Accepted, AttendanceKind::Tentative, AttendanceKind::NoResponse]);
        assert_eq!(pills.iter().map(|p| p.text.as_str()).collect::<Vec<_>>(), ["1 kabul", "1 belirsiz", "1 yanıt yok"]);
        assert!(attendance_pills(&[a("Can", ResponseType::Organizer)]).is_empty());
    }

    #[test]
    fn who_declined_and_who_has_not_answered() {
        let attendees =
            [a("Burak", ResponseType::Decline), a("Mert", ResponseType::NoResponseReceived), a("Deniz", ResponseType::Unknown), a("Elif", ResponseType::Accept)];
        assert_eq!(pending_text(&attendees).as_deref(), Some("Reddeden: Burak · Yanıt yok: Mert, Deniz"));
        assert_eq!(pending_text(&[a("Elif", ResponseType::Accept)]), None);
        let many: Vec<_> = (1..=9).map(|i| a(&format!("Kişi{i}"), ResponseType::NoResponseReceived)).collect();
        assert_eq!(pending_text(&many).as_deref(), Some("Yanıt yok: Kişi1, Kişi2, Kişi3, Kişi4, Kişi5, Kişi6 +3"));
    }

    #[test]
    fn the_name_budget_is_shared_between_declined_and_silent() {
        let mut list: Vec<_> = (1..=4).map(|i| a(&format!("Ret{i}"), ResponseType::Decline)).collect();
        list.extend((1..=4).map(|i| a(&format!("Sessiz{i}"), ResponseType::NoResponseReceived)));
        assert_eq!(pending_text(&list).as_deref(), Some("Reddeden: Ret1, Ret2, Ret3, Ret4 · Yanıt yok: Sessiz1, Sessiz2 +2"));
    }

    #[test]
    fn those_who_accepted_come_first_and_the_silent_last() {
        let attendees = [
            a("Mert", ResponseType::Unknown),
            a("Burak", ResponseType::Decline),
            a("Elif", ResponseType::Accept),
            a("Deniz", ResponseType::NoResponseReceived),
            a("Can", ResponseType::Organizer),
            a("Selin", ResponseType::Tentative),
            a("Ayşe", ResponseType::Accept),
        ];
        let marks = AttendeeMark::from(&attendees, None);
        // The organizer leads; within an answer the invitation's own order stays.
        assert_eq!(marks.iter().map(|m| m.name.as_str()).collect::<Vec<_>>(), ["Can", "Elif", "Ayşe", "Selin", "Burak", "Mert", "Deniz"]);
        let kinds = attendance_pills(&attendees).iter().map(|p| p.kind).collect::<Vec<_>>();
        assert_eq!(kinds, [AttendanceKind::Accepted, AttendanceKind::Tentative, AttendanceKind::Declined, AttendanceKind::NoResponse], "the counts too");
    }

    #[test]
    fn marks_name_the_organizer_and_you() {
        let attendees = [a("Can", ResponseType::Organizer), a("Elif", ResponseType::Accept), a("Mert", ResponseType::Unknown)];
        let marks = AttendeeMark::from(&attendees, Some("ELIF@sirket.com"));
        assert_eq!(marks[0], AttendeeMark { name: "Can".into(), kind: AttendanceKind::Accepted, answer: String::new(), role: "düzenleyen".into() });
        assert_eq!(marks[1].role, "siz");
        assert_eq!(marks[1].accessible_name(), "Elif, siz, Kabul edildi");
        assert_eq!((marks[2].kind, marks[2].answer.as_str(), marks[2].role.as_str()), (AttendanceKind::NoResponse, "Yanıt bekleniyor", ""));
        assert_eq!(marks[0].accessible_name(), "Can, düzenleyen");
    }
}
