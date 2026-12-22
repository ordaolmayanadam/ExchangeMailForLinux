//! What is given of an event, as JSON.

use crate::calendar::link::find_meeting_link;
use crate::clock::Zone;
use crate::message_html::html_to_plain_text;
use crate::notifications::text::clean;
use crate::strings::{text, S};
use postaci_ews::model::{Attendee, CalendarEvent, CalendarEventDetail, FreeBusyStatus, MailboxAddress, ResponseType, Time};
use regex::Regex;
use serde::Serialize;
use std::sync::LazyLock;
use unicode_segmentation::UnicodeSegmentation;

/// The most of a description that is given, in characters.
pub const MAX_DESCRIPTION: usize = 20_000;
/// Exchange gives at most this many events at once.
pub const MAX_EVENTS: usize = 1000;

#[derive(Serialize)]
struct List {
    events: Vec<Listed>,
    truncated: bool,
}

#[derive(Serialize)]
struct Listed {
    id: String,
    title: String,
    start: String,
    end: String,
    all_day: bool,
    location: String,
    status: &'static str,
    my_response: &'static str,
    is_meeting: bool,
    is_recurring: bool,
    is_cancelled: bool,
    is_private: bool,
}

#[derive(Serialize)]
struct Detailed {
    #[serde(flatten)]
    event: Listed,
    /// None for a private event: nothing more is given.
    #[serde(flatten)]
    more: Option<More>,
}

#[derive(Serialize)]
struct More {
    organizer: Option<Person>,
    required_attendees: Vec<Invited>,
    optional_attendees: Vec<Invited>,
    description: String,
    description_truncated: bool,
    join_url: Option<String>,
    attachment_names: Vec<String>,
}

#[derive(Serialize)]
struct Person {
    name: Option<String>,
    address: String,
}

#[derive(Serialize)]
struct Invited {
    #[serde(flatten)]
    person: Person,
    response: &'static str,
}

fn listed(e: &CalendarEvent, zone: Zone) -> Listed {
    let time = |t: &Time| t.with_timezone(&zone).to_rfc3339_opts(chrono::SecondsFormat::Secs, false);
    Listed {
        id: e.item_id.id.clone(),
        title: if e.is_private { text(S::Calendar_LinuxPrivateEvent).to_owned() } else { given(&e.subject) },
        start: time(&e.start),
        end: time(&e.end),
        all_day: e.is_all_day,
        location: if e.is_private { String::new() } else { given(&e.location) },
        status: match e.free_busy {
            FreeBusyStatus::Free => "free",
            FreeBusyStatus::Tentative => "tentative",
            FreeBusyStatus::Busy => "busy",
            FreeBusyStatus::OOF => "out_of_office",
            FreeBusyStatus::WorkingElsewhere => "working_elsewhere",
            FreeBusyStatus::NoData => "unknown",
        },
        my_response: response(e.my_response),
        is_meeting: e.is_meeting,
        is_recurring: e.is_recurring,
        is_cancelled: e.is_cancelled,
        is_private: e.is_private,
    }
}

fn response(r: ResponseType) -> &'static str {
    match r {
        ResponseType::Organizer => "organizer",
        ResponseType::Tentative => "tentative",
        ResponseType::Accept => "accepted",
        ResponseType::Decline => "declined",
        ResponseType::NoResponseReceived => "not_responded",
        ResponseType::Unknown => "unknown",
    }
}

fn person(p: &MailboxAddress) -> Person {
    Person { name: p.name.as_deref().map(clean), address: clean(&p.address) }
}

fn invited(list: &[Attendee]) -> Vec<Invited> {
    list.iter().map(|a| Invited { person: person(&a.mailbox), response: response(a.response) }).collect()
}

/// Text from an event as it is given.
fn given(text: &str) -> String {
    without_queries(&clean(text))
}

/// The text cut to `max` characters, an emoji whole or not at all; whether it was cut.
fn cut(text: String, max: usize) -> (String, bool) {
    if text.chars().count() <= max {
        return (text, false);
    }
    let mut length = 0;
    let kept = text.graphemes(true).take_while(|g| {
        length += g.chars().count();
        length <= max
    });
    (kept.collect(), true)
}

/// The events: when, what, where and how the time counts.
pub fn list(events: &[CalendarEvent], zone: Zone) -> String {
    json(&List { events: events.iter().map(|e| listed(e, zone)).collect(), truncated: events.len() >= MAX_EVENTS })
}

/// One event with its people and description; a private one only as in the list. `hosts`: the organization's own
/// meeting servers.
pub fn detail(detail: &CalendarEventDetail, hosts: &[String], zone: Zone) -> String {
    let e = &detail.event;
    let more = (!e.is_private).then(|| {
        let body = if detail.is_html { html_to_plain_text(&detail.body) } else { detail.body.trim().replace("\r\n", "\n") };
        let (description, description_truncated) = cut(given(&body), MAX_DESCRIPTION);
        let join = find_meeting_link(detail.join_url.as_deref(), Some(&e.location), Some(&detail.body), hosts).or_else(|| detail.join_url.clone());
        More {
            organizer: e.organizer.as_ref().map(person),
            required_attendees: invited(&detail.required_attendees),
            optional_attendees: invited(&detail.optional_attendees),
            description,
            description_truncated,
            join_url: join.map(|j| given(&j)),
            attachment_names: detail.attachments.iter().flatten().map(|a| clean(&a.name)).collect(),
        }
    });
    json(&Detailed { event: listed(e, zone), more })
}

fn json(value: &impl Serialize) -> String {
    serde_json::to_string(value).expect("plain structs of texts")
}

/// A run of text without spaces: an address is one, or part of one.
static WORD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"[^\s<>"]+"#).unwrap());
/// Where an address's query, fragment or path parameter begins, also written as `%3F` in an address inside another.
static CUT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)[?#]|%(?:25)*(?:3f|23)|;[a-z0-9_.-]+=").unwrap());
/// What makes a word an address: `://`, a scheme, or a dot between letters or digits.
static ADDRESS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)://|\w\.\w|^\W*[a-z][a-z0-9+.-]*:\S").unwrap());
/// A host without a dot and a path (`meet/oda`): an address only with a query that has a value.
static SHORT_ADDRESS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\w(?::\d+)?/").unwrap());
static USER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"://[^/\s@?#]*@").unwrap());

/// The text with every address in it cut before its query and fragment, and without a user's name and password:
/// meeting services put the password there. Where it is not sure that a word is an address, it is cut.
pub fn without_queries(text: &str) -> String {
    WORD.replace_all(text, |word: &regex::Captures| {
        let word = USER.replace_all(&word[0], "://");
        let kept = address_end(&word).unwrap_or(word.len());
        word[..kept].to_owned()
    })
    .into_owned()
}

/// Where the address in `word` ends and its query begins. One pass over the word: anybody can send a long one.
fn address_end(word: &str) -> Option<usize> {
    let sure = ADDRESS.find(word).map(|m| m.end());
    let short = SHORT_ADDRESS.find(word).map(|m| m.end());
    let (last_value, last_letter) = (word.rfind('='), word.rfind(char::is_alphanumeric));
    CUT.find_iter(word).find_map(|cut| {
        let after = |at: Option<usize>| at.is_some_and(|at| at <= cut.start());
        let followed = |by: Option<usize>| by.is_some_and(|by| by >= cut.end());
        let is_address = after(sure) && followed(last_letter) || after(short) && followed(last_value);
        is_address.then_some(cut.start())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calendar::fixtures::{at, event, zone};
    use postaci_ews::model::{Attendee, AttachmentInfo, FreeBusyStatus, MailboxAddress, ResponseType};
    use serde_json::{json, Value};

    fn person(name: &str, address: &str) -> MailboxAddress {
        MailboxAddress { name: Some(name.into()), address: address.into() }
    }

    fn meeting() -> CalendarEventDetail {
        CalendarEventDetail {
            event: CalendarEvent {
                location: "Oda 3".into(),
                organizer: Some(person("Elif Yıldız", "elif@sirket.example")),
                my_response: ResponseType::Accept,
                is_meeting: true,
                is_recurring: true,
                ..event("E1", "Planlama", at(2026, 12, 22, 14, 0), at(2026, 12, 22, 15, 0))
            },
            body: "<p>Gündem</p><p>Bütçe &amp; plan</p>".into(),
            is_html: true,
            required_attendees: vec![Attendee { mailbox: person("Burak Şahin", "burak@sirket.example"), response: ResponseType::Decline }],
            optional_attendees: vec![Attendee {
                mailbox: MailboxAddress { name: None, address: "selin@sirket.example".into() },
                response: ResponseType::Unknown,
            }],
            reminder_minutes: Some(15),
            join_url: Some("https://teams.microsoft.com/l/meetup-join/abc?p=gizli".into()),
            attachments: Some(vec![AttachmentInfo {
                id: "A1".into(),
                name: "sunum.pdf".into(),
                content_type: None,
                content_id: None,
                size: 10,
                is_inline: false,
                is_item_attachment: false,
            }]),
        }
    }

    fn read(json: &str) -> Value {
        serde_json::from_str(json).unwrap()
    }

    #[test]
    fn a_listed_event_has_these_fields_and_no_others() {
        let away = CalendarEvent {
            is_all_day: true,
            is_cancelled: true,
            free_busy: FreeBusyStatus::OOF,
            ..event("E2", "İzin", at(2026, 12, 23, 0, 0), at(2026, 12, 24, 0, 0))
        };
        assert_eq!(
            read(&list(&[meeting().event, away], zone())),
            json!({
                "events": [
                    {
                        "id": "E1", "title": "Planlama", "start": "2026-12-22T14:00:00+03:00", "end": "2026-12-22T15:00:00+03:00",
                        "all_day": false, "location": "Oda 3", "status": "busy", "my_response": "accepted",
                        "is_meeting": true, "is_recurring": true, "is_cancelled": false, "is_private": false
                    },
                    {
                        "id": "E2", "title": "İzin", "start": "2026-12-23T00:00:00+03:00", "end": "2026-12-24T00:00:00+03:00",
                        "all_day": true, "location": "", "status": "out_of_office", "my_response": "organizer",
                        "is_meeting": false, "is_recurring": false, "is_cancelled": true, "is_private": false
                    }
                ],
                "truncated": false
            })
        );
    }

    #[test]
    fn times_are_given_on_the_local_clock() {
        // Exchange answers in UTC.
        let utc = |h| chrono::TimeZone::with_ymd_and_hms(&chrono::Utc, 2026, 12, 22, h, 0, 0).unwrap().fixed_offset();
        let given = read(&list(&[event("E", "Planlama", utc(11), utc(12))], zone()));
        assert_eq!(given["events"][0]["start"], "2026-12-22T14:00:00+03:00");
    }

    #[test]
    fn a_full_answer_says_there_may_be_more() {
        let one = event("E", "x", at(2026, 12, 22, 14, 0), at(2026, 12, 22, 15, 0));
        assert_eq!(read(&list(&vec![one.clone(); MAX_EVENTS], zone()))["truncated"], true);
        assert_eq!(read(&list(&vec![one; MAX_EVENTS - 1], zone()))["truncated"], false);
    }

    #[test]
    fn an_events_details_add_its_people_and_description() {
        let given = read(&detail(&meeting(), &[], zone()));
        assert_eq!(given["title"], "Planlama");
        assert_eq!(given["organizer"], json!({ "name": "Elif Yıldız", "address": "elif@sirket.example" }));
        assert_eq!(given["required_attendees"], json!([{ "name": "Burak Şahin", "address": "burak@sirket.example", "response": "declined" }]));
        assert_eq!(given["optional_attendees"], json!([{ "name": null, "address": "selin@sirket.example", "response": "unknown" }]));
        assert_eq!(given["description"], "Gündem\nBütçe & plan");
        assert_eq!(given["description_truncated"], false);
        assert_eq!(given["join_url"], "https://teams.microsoft.com/l/meetup-join/abc");
        assert_eq!(given["attachment_names"], json!(["sunum.pdf"]));
        assert_eq!(given.as_object().unwrap().len(), 12 + 7);
    }

    #[test]
    fn a_private_event_gives_only_its_time_and_status() {
        let mut private = meeting();
        private.event.is_private = true;
        for given in [list(std::slice::from_ref(&private.event), zone()), detail(&private, &[], zone())] {
            for hidden in ["Planlama", "Oda 3", "Elif", "elif@", "Burak", "burak@", "selin@", "Gündem", "Bütçe", "teams", "sunum"] {
                assert!(!given.contains(hidden), "{hidden} in {given}");
            }
            assert!(given.contains("Özel etkinlik") && given.contains("2026-12-22T14:00:00+03:00") && given.contains(r#""status":"busy""#), "{given}");
        }
        assert_eq!(
            read(&detail(&private, &[], zone())),
            read(&list(&[private.event], zone()))["events"][0],
            "the details say no more than the list"
        );
    }

    #[test]
    fn links_lose_their_query_and_fragment() {
        for (text, left) in [
            ("https://sirket.zoom.us/j/123?pwd=gizli#success", "https://sirket.zoom.us/j/123"),
            ("Katıl: meet.sirket.example/oda?p=gizli sonra", "Katıl: meet.sirket.example/oda sonra"),
            ("https://meet.sirket.example#config.password=gizli", "https://meet.sirket.example"),
            ("zoommtg://zoom.us/join?confno=1&pwd=gizli", "zoommtg://zoom.us/join"),
            ("<https://a.example/x?y=gizli> ve HTTPS://B.example/z#gizli", "<https://a.example/x> ve HTTPS://B.example/z"),
            ("Geliyor musun? Salon #3, 14.30/15.00", "Geliyor musun? Salon #3, 14.30/15.00"),
            ("C#/.NET, Blok A/Kat#2, 1/2? Evet/Hayır?", "C#/.NET, Blok A/Kat#2, 1/2? Evet/Hayır?"),
            // A host alone, an address without a dot or with one that is not plain letters.
            ("meet.sirket.example?pwd=gizli", "meet.sirket.example"),
            ("meet.sirket.example:8443?pwd=gizli", "meet.sirket.example:8443"),
            ("10.0.0.5/oda?pwd=gizli", "10.0.0.5/oda"),
            ("meet/oda?pwd=gizli", "meet/oda"),
            ("toplantı.example/oda?p=gizli", "toplantı.example/oda"),
            ("https://[2001:db8::1]/oda?pwd=gizli", "https://[2001:db8::1]/oda"),
            // A user's password before the host.
            ("https://ali:gizli@meet.sirket.example/oda", "https://meet.sirket.example/oda"),
            // Another address inside, as mail filters write it.
            ("https://filtre.example/1/https%3A%2F%2Fmeet.example%2Foda%3Fpwd%3Dgizli", "https://filtre.example/1/https%3A%2F%2Fmeet.example%2Foda"),
            ("https://filtre.example/1/x%253Fpwd%253Dgizli", "https://filtre.example/1/x"),
            // Quotes, schemes without slashes, parameters of the path.
            ("https://a.example/it's?pwd=gizli", "https://a.example/it's"),
            ("https://a.example/x?n='q'&pwd=gizli", "https://a.example/x"),
            ("msteams:/l/meeting?p=gizli", "msteams:/l/meeting"),
            ("sip:oda@a.example?pin=gizli", "sip:oda@a.example"),
            ("https://a.example/x;pwd=gizli", "https://a.example/x"),
            ("Nerede?https://a.example/x?pwd=gizli", "Nerede?https://a.example/x"),
        ] {
            assert_eq!(without_queries(text), left);
        }
        let mut meeting = meeting();
        meeting.event.subject = "Ara https://a.example/1?k=gizli".into();
        meeting.event.location = "https://sirket.zoom.us/j/2?pwd=gizli".into();
        meeting.body = "<p>https://sirket.zoom.us/j/3?pwd=gizli</p>".into();
        meeting.join_url = None;
        let given = detail(&meeting, &[], zone());
        assert!(!given.contains("gizli"), "{given}");
        // Without Exchange's own join address, the one the app's Join button would open.
        assert_eq!(read(&given)["join_url"], "https://sirket.zoom.us/j/2");
    }

    #[test]
    fn the_organizations_own_meeting_server_is_found() {
        let mut meeting = meeting();
        meeting.join_url = None;
        meeting.event.location = "toplanti.sirket.example/oda".into();
        assert_eq!(read(&detail(&meeting, &[], zone()))["join_url"], Value::Null);
        assert_eq!(read(&detail(&meeting, &["toplanti.sirket.example".into()], zone()))["join_url"], "https://toplanti.sirket.example/oda");
    }

    #[test]
    fn a_long_description_is_cut_between_characters() {
        let mut meeting = meeting();
        meeting.is_html = false;
        meeting.body = format!("{}👨‍👩‍👧 devamı", "a".repeat(MAX_DESCRIPTION - 2));
        let given = read(&detail(&meeting, &[], zone()));
        assert_eq!(given["description"], "a".repeat(MAX_DESCRIPTION - 2));
        assert_eq!(given["description_truncated"], true);
    }
}
