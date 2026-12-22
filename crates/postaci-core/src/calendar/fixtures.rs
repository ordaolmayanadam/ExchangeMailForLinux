//! Canned calendar answers for the calendar's tests, at +03:00 (Istanbul) so they read the same on any machine.

#![allow(dead_code)] // Used as the calendar view model and band tests grow.

use crate::clock::Zone;
use chrono::{FixedOffset, TimeZone};
use postaci_ews::fake::ok_body;
use postaci_ews::model::{CalendarEvent, FreeBusyStatus, ItemId, ResponseType, Time};

pub fn offset() -> FixedOffset {
    FixedOffset::east_opt(3 * 3600).unwrap()
}

pub fn zone() -> Zone {
    Zone::Fixed(offset())
}

pub fn at(y: i32, m: u32, d: u32, h: u32, min: u32) -> Time {
    offset().with_ymd_and_hms(y, m, d, h, min, 0).unwrap()
}

/// An own appointment (no meeting), busy.
pub fn event(id: &str, subject: &str, start: Time, end: Time) -> CalendarEvent {
    CalendarEvent {
        item_id: ItemId::new(id, Some("ck".into())),
        subject: subject.into(),
        start,
        end,
        is_all_day: false,
        location: String::new(),
        organizer: None,
        my_response: ResponseType::Organizer,
        is_meeting: false,
        is_cancelled: false,
        is_recurring: false,
        is_private: false,
        free_busy: FreeBusyStatus::Busy,
    }
}

fn response_name(r: ResponseType) -> &'static str {
    match r {
        ResponseType::Organizer => "Organizer",
        ResponseType::Tentative => "Tentative",
        ResponseType::Accept => "Accept",
        ResponseType::Decline => "Decline",
        ResponseType::NoResponseReceived => "NoResponseReceived",
        ResponseType::Unknown => "Unknown",
    }
}

fn free_busy_name(s: FreeBusyStatus) -> &'static str {
    match s {
        FreeBusyStatus::Free => "Free",
        FreeBusyStatus::Tentative => "Tentative",
        FreeBusyStatus::Busy => "Busy",
        FreeBusyStatus::OOF => "OOF",
        FreeBusyStatus::WorkingElsewhere => "WorkingElsewhere",
        FreeBusyStatus::NoData => "NoData",
    }
}

fn utc(t: &Time) -> String {
    t.with_timezone(&chrono::Utc).format("%Y-%m-%dT%H:%M:%SZ").to_string()
}

/// A calendar item as EWS writes it, with `extra` (attendees, body…) inside.
fn item(e: &CalendarEvent, extra: &str) -> String {
    let organizer = e
        .organizer
        .as_ref()
        .map(|o| format!("<t:Organizer><t:Mailbox><t:Name>{}</t:Name><t:EmailAddress>{}</t:EmailAddress></t:Mailbox></t:Organizer>", o.name.as_deref().unwrap_or(""), o.address))
        .unwrap_or_default();
    format!(
        r#"<t:CalendarItem><t:ItemId Id="{id}" ChangeKey="{ck}" /><t:Subject>{subject}</t:Subject><t:Sensitivity>{sensitivity}</t:Sensitivity>{extra}<t:Start>{start}</t:Start><t:End>{end}</t:End><t:IsAllDayEvent>{all_day}</t:IsAllDayEvent><t:LegacyFreeBusyStatus>{fb}</t:LegacyFreeBusyStatus><t:Location>{location}</t:Location><t:IsMeeting>{meeting}</t:IsMeeting><t:IsCancelled>{cancelled}</t:IsCancelled><t:IsRecurring>{recurring}</t:IsRecurring><t:MyResponseType>{response}</t:MyResponseType>{organizer}</t:CalendarItem>"#,
        id = e.item_id.id,
        ck = e.item_id.change_key.as_deref().unwrap_or(""),
        subject = e.subject,
        sensitivity = if e.is_private { "Private" } else { "Normal" },
        start = utc(&e.start),
        end = utc(&e.end),
        all_day = e.is_all_day,
        fb = free_busy_name(e.free_busy),
        location = e.location,
        meeting = e.is_meeting,
        cancelled = e.is_cancelled,
        recurring = e.is_recurring,
        response = response_name(e.my_response),
    )
}

/// `FindItem` with a `CalendarView` answering these events.
pub fn calendar_view(events: &[CalendarEvent]) -> String {
    let items: String = events.iter().map(|e| item(e, "")).collect();
    ok_body(
        "FindItem",
        &format!(r#"<m:RootFolder TotalItemsInView="{}" IncludesLastItemInRange="true"><t:Items>{items}</t:Items></m:RootFolder>"#, events.len()),
    )
}

/// `GetItem` answering the event's details; `extra` holds the body, attendees and attachments.
pub fn appointment(e: &CalendarEvent, extra: &str) -> String {
    ok_body("GetItem", &format!("<m:Items>{}</m:Items>", item(e, extra)))
}
