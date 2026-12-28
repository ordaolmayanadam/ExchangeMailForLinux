//! What a notification says and which buttons it has (C# `NotificationService.ShowNewMail`, `ShowReminder`,
//! `ShowInfo`). The texts from mail go through [`text`]; the app adds the desktop's details (markup, the click).

use super::text::{clean, shorten};
use crate::calendar::format::when;
use crate::calendar::local;
use crate::clock::Zone;
use crate::format::mail_format::{day_month, time_of_day};
use crate::reminders::timing::starts_in;
use crate::reminders::DueReminder;
use crate::strings::{count, text, S};
use postaci_ews::model::{MailSummary, MeetingInvitation, MeetingResponse, Time};

/// What a button (or the click on the notification itself) asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ActionKey {
    /// A click on the notification.
    Default,
    MarkRead,
    Delete,
    Respond(MeetingResponse),
    Join,
    Snooze,
    Dismiss,
    Prepare,
}

impl ActionKey {
    /// The key the desktop sends back.
    pub fn name(self) -> &'static str {
        match self {
            ActionKey::Default => "default",
            ActionKey::MarkRead => "read",
            ActionKey::Delete => "delete",
            ActionKey::Respond(MeetingResponse::Accept) => "accept",
            ActionKey::Respond(MeetingResponse::Tentative) => "tentative",
            ActionKey::Respond(MeetingResponse::Decline) => "decline",
            ActionKey::Join => "join",
            ActionKey::Snooze => "snooze",
            ActionKey::Dismiss => "dismiss",
            ActionKey::Prepare => "prepare",
        }
    }

    pub fn from_name(name: &str) -> Option<ActionKey> {
        Some(match name {
            "default" => ActionKey::Default,
            "read" => ActionKey::MarkRead,
            "delete" => ActionKey::Delete,
            "accept" => ActionKey::Respond(MeetingResponse::Accept),
            "tentative" => ActionKey::Respond(MeetingResponse::Tentative),
            "decline" => ActionKey::Respond(MeetingResponse::Decline),
            "join" => ActionKey::Join,
            "snooze" => ActionKey::Snooze,
            "dismiss" => ActionKey::Dismiss,
            "prepare" => ActionKey::Prepare,
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Urgency {
    Normal,
    /// Stays on screen until acted on (a reminder).
    Critical,
}

/// A notification: title, lines of text and buttons, in the order shown.
#[derive(Debug, Clone, PartialEq)]
pub struct Notice {
    pub title: String,
    pub body: Vec<String>,
    pub actions: Vec<(ActionKey, String)>,
    pub urgency: Urgency,
    /// The freedesktop category, when there is one.
    pub category: Option<&'static str>,
}

/// New mail: one message (who, what, a line of it; Mark as read and Delete), one meeting invitation (when and where;
/// the three answers), or several (how many, from whom).
pub fn new_mail(items: &[MailSummary], invitation: Option<&MeetingInvitation>, zone: Zone, demo: bool) -> Notice {
    let mut notice = Notice { title: String::new(), body: Vec::new(), actions: Vec::new(), urgency: Urgency::Normal, category: Some("email.arrived") };
    match (items, invitation) {
        ([mail], Some(meeting)) => {
            notice.title = format!("{} · {}", sender(mail), text(S::Mail_MeetingInvitation));
            let when = when(&meeting.start, &meeting.end, meeting.is_all_day, zone);
            let location = clean(&meeting.location);
            let location = location.trim();
            notice.body = vec![subject(&mail.subject), if location.is_empty() { when } else { format!("{when} · {location}") }];
            notice.actions = [
                (MeetingResponse::Accept, S::Meeting_Accept),
                (MeetingResponse::Tentative, S::Response_Tentative),
                (MeetingResponse::Decline, S::Meeting_Decline),
            ]
            .into_iter()
            .map(|(answer, label)| (ActionKey::Respond(answer), text(label).to_owned()))
            .collect();
        }
        ([mail], None) => {
            notice.title = sender(mail);
            notice.body.push(subject(&mail.subject));
            let preview = shorten(&mail.preview, PREVIEW_LENGTH);
            if !preview.is_empty() {
                notice.body.push(preview);
            }
            notice.actions = vec![(ActionKey::MarkRead, text(S::Mail_MarkRead).to_owned()), (ActionKey::Delete, text(S::Common_Delete).to_owned())];
        }
        _ => {
            notice.title = count(items.len() as i64, S::Notification_NewMessages_One, S::Notification_NewMessages);
            let mut senders: Vec<String> = Vec::new();
            for name in items.iter().filter_map(|i| i.from.as_ref()).map(|f| clean(f.display())) {
                if !name.is_empty() && !senders.contains(&name) && senders.len() < MAX_SENDERS {
                    senders.push(name);
                }
            }
            notice.body.push(senders.join(", "));
        }
    }
    mark_demo(notice, demo)
}

/// The preview's length on a notification, in characters.
const PREVIEW_LENGTH: usize = 140;
/// The senders named on a notification of several messages.
const MAX_SENDERS: usize = 3;

fn sender(mail: &MailSummary) -> String {
    let name = mail.from.as_ref().map(|f| clean(f.display())).unwrap_or_default();
    if name.trim().is_empty() { text(S::Notification_NewMessage).to_owned() } else { name }
}

fn subject(subject: &str) -> String {
    let clean = clean(subject);
    if clean.trim().is_empty() { text(S::Common_NoSubject).to_owned() } else { clean }
}

fn mark_demo(mut notice: Notice, demo: bool) -> Notice {
    if demo {
        notice.title = format!("{} {}", notice.title, text(S::Notification_LinuxDemo));
    }
    notice
}

/// "14:00 – 15:00 · Yer", with the date when the event is not today.
fn when_text(start: Time, end: Time, location: &str, now: Time, zone: Zone) -> String {
    let (from, to) = (local(&start, zone), local(&end, zone));
    let mut time = format!("{} – {}", time_of_day(from), time_of_day(to));
    if from.date() != local(&now, zone).date() {
        time = format!("{} {time}", day_month(from.date()));
    }
    let location = clean(location);
    if location.trim().is_empty() { time } else { format!("{time} · {}", location.trim()) }
}

/// An event reminder: its subject; how long until it starts, when and where; how attendees answered when known.
/// Join (with a meeting address), Snooze, Dismiss, then Prepare (a meeting): GNOME shows three buttons at most.
pub fn reminder(due: &DueReminder, attendance: Option<&str>, now: Time, zone: Zone, demo: bool) -> Notice {
    let r = &due.reminder;
    let when = when_text(r.start, r.end, &r.location, now, zone);
    let mut body = vec![if r.is_calendar { format!("{} · {when}", starts_in(r.start, now)) } else { when }];
    if let Some(attendance) = attendance.map(clean).filter(|a| !a.trim().is_empty()) {
        body.push(attendance);
    }
    let mut actions = Vec::new();
    if due.join_url.is_some() {
        actions.push((ActionKey::Join, text(S::Reminder_Join).to_owned()));
    }
    actions.push((ActionKey::Snooze, text(S::Reminder_Snooze).to_owned()));
    actions.push((ActionKey::Dismiss, text(S::Reminder_Dismiss).to_owned()));
    if r.is_calendar {
        actions.push((ActionKey::Prepare, text(S::Reminder_Prepare).to_owned()));
    }
    let notice = Notice { title: subject(&r.subject), body, actions, urgency: Urgency::Critical, category: Some("x-postaci.reminder") };
    mark_demo(notice, demo)
}

/// A plain notice; a click only opens the app.
pub fn info(title: &str, body: &str, demo: bool) -> Notice {
    let notice = Notice { title: title.to_owned(), body: vec![body.to_owned()], actions: Vec::new(), urgency: Urgency::Normal, category: None };
    mark_demo(notice, demo)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{FixedOffset, TimeZone};
    use postaci_ews::model::{EventReminder, Importance, ItemId, MailboxAddress};

    fn zone() -> Zone {
        Zone::Fixed(FixedOffset::east_opt(3 * 3600).unwrap())
    }

    fn at(day: u32, h: u32, m: u32) -> Time {
        FixedOffset::east_opt(3 * 3600).unwrap().with_ymd_and_hms(2026, 12, day, h, m, 0).unwrap()
    }

    fn mail(id: &str, from: Option<&str>, subject: &str, preview: &str) -> MailSummary {
        MailSummary {
            item_id: ItemId { id: id.into(), change_key: None },
            subject: subject.into(),
            from: from.map(|n| MailboxAddress { name: Some(n.into()), address: format!("{id}@ornek.example") }),
            display_to: String::new(),
            received: at(2, 11, 0),
            is_read: false,
            has_attachments: false,
            importance: Importance::Normal,
            preview: preview.into(),
            item_class: "IPM.Note".into(),
        }
    }

    fn labels(n: &Notice) -> Vec<&str> {
        n.actions.iter().map(|(_, l)| l.as_str()).collect()
    }

    #[test]
    fn one_message_says_who_what_and_offers_read_and_delete() {
        let n = new_mail(&[mail("1", Some("Elif Yıldız"), "Gündem", &"x".repeat(200))], None, zone(), false);
        assert_eq!(n.title, "Elif Yıldız");
        assert_eq!(n.body, vec!["Gündem".to_owned(), format!("{}…", "x".repeat(140))]);
        assert_eq!(labels(&n), ["Okundu yap", "Sil"]);
        assert_eq!(n.actions[0].0, ActionKey::MarkRead);
        assert_eq!((n.urgency, n.category), (Urgency::Normal, Some("email.arrived")));
        // No name, no subject, no preview.
        let n = new_mail(&[mail("1", None, "  ", "")], None, zone(), false);
        assert_eq!(n.title, "Yeni ileti");
        assert_eq!(n.body, ["(Konu yok)"]);
    }

    #[test]
    fn an_invitation_says_when_and_where_and_offers_answers() {
        let invitation = MeetingInvitation {
            start: at(3, 14, 0),
            end: at(3, 15, 0),
            is_all_day: false,
            location: "Salon\u{1} 2".into(),
            organizer: None,
            calendar_item_id: None,
            is_series: false,
        };
        let n = new_mail(&[mail("1", Some("Can Öztürk"), "Müşteri ziyareti", "")], Some(&invitation), zone(), false);
        assert_eq!(n.title, "Can Öztürk · Toplantı daveti");
        assert_eq!(n.body[0], "Müşteri ziyareti");
        assert_eq!(n.body[1], format!("{} · Salon 2", when(&invitation.start, &invitation.end, false, zone())));
        assert_eq!(labels(&n), ["Kabul et", "Belki", "Reddet"]);
        assert_eq!(n.actions[2].0, ActionKey::Respond(MeetingResponse::Decline));
    }

    #[test]
    fn several_messages_count_and_name_three_senders() {
        let items = [
            mail("1", Some("Elif"), "a", ""),
            mail("2", Some("Can"), "b", ""),
            mail("3", Some("Elif"), "c", ""),
            mail("4", Some("Ayşe"), "d", ""),
            mail("5", Some("Mert"), "e", ""),
        ];
        let n = new_mail(&items, None, zone(), false);
        assert_eq!(n.title, "5 yeni ileti");
        assert_eq!(n.body, ["Elif, Can, Ayşe"]);
        assert!(n.actions.is_empty(), "a click opens the inbox");
    }

    fn due(is_calendar: bool, join: Option<&str>, start: Time) -> DueReminder {
        DueReminder {
            reminder: EventReminder {
                item_id: ItemId { id: "e1".into(), change_key: Some("ck".into()) },
                subject: "Haftalık <durum>".into(),
                location: "Jitsi".into(),
                start,
                end: start + chrono::Duration::minutes(30),
                reminder_time: start - chrono::Duration::minutes(15),
                is_calendar,
            },
            join_url: join.map(str::to_owned),
        }
    }

    #[test]
    fn a_reminder_says_how_long_until_and_lists_join_snooze_dismiss_prepare() {
        let now = at(2, 9, 48);
        let n = reminder(&due(true, Some("https://meet.jit.si/x"), at(2, 10, 0)), Some("5 kabul, 1 reddetti"), now, zone(), false);
        assert_eq!(n.title, "Haftalık <durum>", "markup is the app's business");
        assert_eq!(n.body, ["12 dk sonra · 10:00 – 10:30 · Jitsi", "5 kabul, 1 reddetti"]);
        assert_eq!(labels(&n), ["Katıl", "Ertele", "Kapat", "Hazırlık"]);
        assert_eq!(n.urgency, Urgency::Critical);
        assert_eq!(n.category, Some("x-postaci.reminder"));
        // No meeting address: no Join. A task: no Prepare, no "how long".
        let n = reminder(&due(true, None, at(2, 10, 0)), None, now, zone(), false);
        assert_eq!(labels(&n), ["Ertele", "Kapat", "Hazırlık"]);
        let n = reminder(&due(false, None, at(2, 10, 0)), None, now, zone(), false);
        assert_eq!(labels(&n), ["Ertele", "Kapat"]);
        assert_eq!(n.body, ["10:00 – 10:30 · Jitsi"]);
        // Not today: the date too.
        let n = reminder(&due(false, None, at(3, 10, 0)), None, now, zone(), false);
        assert_eq!(n.body, [format!("{} 10:00 – 10:30 · Jitsi", day_month(at(3, 10, 0).date_naive()))]);
    }

    #[test]
    fn the_demo_says_so_in_the_title() {
        assert_eq!(new_mail(&[mail("1", Some("Elif"), "a", "")], None, zone(), true).title, "Elif (demo)");
        assert_eq!(info("Postacı çalışıyor", "Tepside.", true).title, "Postacı çalışıyor (demo)");
        assert_eq!(info("Postacı çalışıyor", "Tepside.", false).body, ["Tepside."]);
    }

    #[test]
    fn action_keys_go_and_come_back_by_name() {
        let all = [
            ActionKey::Default,
            ActionKey::MarkRead,
            ActionKey::Delete,
            ActionKey::Respond(MeetingResponse::Accept),
            ActionKey::Respond(MeetingResponse::Tentative),
            ActionKey::Respond(MeetingResponse::Decline),
            ActionKey::Join,
            ActionKey::Snooze,
            ActionKey::Dismiss,
            ActionKey::Prepare,
        ];
        for key in all {
            assert_eq!(ActionKey::from_name(key.name()), Some(key));
        }
        assert_eq!(ActionKey::Default.name(), "default");
        assert_eq!(ActionKey::from_name("başka"), None);
    }
}
