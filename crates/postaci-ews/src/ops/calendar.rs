//! Calendar, availability and meeting answers: the Windows version's `EwsClient.Calendar.cs`.

use chrono::{Local, NaiveDate, SecondsFormat, Utc};

use crate::client::{
    distinguished_folder, field, item_id_el, mailbox_el, ok, parse_item_id, parse_mailbox, response_messages, single, ChildExt,
    EwsClient,
};
use crate::error::{EwsError, InputProblem};
use crate::model::{
    Attendee, AttendeeAvailability, BusyInterval, CalendarEvent, CalendarEventDetail, FreeBusyStatus, ItemId, MeetingInvitation,
    MeetingResponse, NewAppointment, RecurrenceKind, RecurrencePattern, ResponseType, Time,
};
use crate::ops::items::parse_attachments;
use crate::xml::{m, ns, t, El};

const CALENDAR_SUMMARY_FIELDS: [&str; 12] = [
    "item:Subject",
    "item:Sensitivity",
    "calendar:Start",
    "calendar:End",
    "calendar:IsAllDayEvent",
    "calendar:Location",
    "calendar:Organizer",
    "calendar:MyResponseType",
    "calendar:IsMeeting",
    "calendar:IsCancelled",
    "calendar:IsRecurring",
    "calendar:LegacyFreeBusyStatus",
];

/// `2026-10-27T11:00:00Z`: the time in UTC, as EWS takes it.
pub(crate) fn ews_date(value: Time) -> String {
    value.with_timezone(&Utc).to_rfc3339_opts(SecondsFormat::Secs, true)
}

/// The UTC wall clock without a zone, as the availability service's UTC "time zone" takes it.
fn utc_wall_clock(value: Time) -> String {
    value.with_timezone(&Utc).format("%Y-%m-%dT%H:%M:%S").to_string()
}

fn parse_response_type(s: Option<String>) -> ResponseType {
    match s.as_deref() {
        Some("Organizer") => ResponseType::Organizer,
        Some("Tentative") => ResponseType::Tentative,
        Some("Accept") => ResponseType::Accept,
        Some("Decline") => ResponseType::Decline,
        Some("NoResponseReceived") => ResponseType::NoResponseReceived,
        _ => ResponseType::Unknown,
    }
}

fn parse_free_busy(s: Option<String>) -> Option<FreeBusyStatus> {
    Some(match s?.as_str() {
        "Free" => FreeBusyStatus::Free,
        "Tentative" => FreeBusyStatus::Tentative,
        "Busy" => FreeBusyStatus::Busy,
        "OOF" => FreeBusyStatus::OOF,
        "WorkingElsewhere" => FreeBusyStatus::WorkingElsewhere,
        "NoData" => FreeBusyStatus::NoData,
        _ => return None,
    })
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

fn min_time() -> Time {
    chrono::DateTime::<Utc>::MIN_UTC.fixed_offset()
}

fn parse_calendar_event(item: &El) -> Result<CalendarEvent, EwsError> {
    Ok(CalendarEvent {
        item_id: parse_item_id(item.get(ns::T, "ItemId"))?,
        subject: item.t_str("Subject").unwrap_or_default(),
        start: item.t_time("Start").unwrap_or_else(min_time),
        end: item.t_time("End").unwrap_or_else(min_time),
        is_all_day: item.t_bool("IsAllDayEvent").unwrap_or(false),
        location: item.t_str("Location").unwrap_or_default(),
        organizer: parse_mailbox(item.get(ns::T, "Organizer").and_then(|o| o.get(ns::T, "Mailbox"))),
        my_response: parse_response_type(item.t_str("MyResponseType")),
        is_meeting: item.t_bool("IsMeeting").unwrap_or(false),
        is_cancelled: item.t_bool("IsCancelled").unwrap_or(false),
        is_recurring: item.t_bool("IsRecurring").unwrap_or(false),
        is_private: item.t_str("Sensitivity").as_deref() != Some("Normal"),
        free_busy: parse_free_busy(item.t_str("LegacyFreeBusyStatus")).unwrap_or(FreeBusyStatus::Busy),
    })
}

fn parse_attendees(list: Option<&El>) -> Vec<Attendee> {
    list.map(|l| {
        l.all(ns::T, "Attendee")
            .filter_map(|a| {
                Some(Attendee { mailbox: parse_mailbox(a.get(ns::T, "Mailbox"))?, response: parse_response_type(a.t_str("ResponseType")) })
            })
            .collect()
    })
    .unwrap_or_default()
}

fn attendees(name: &str, addresses: &[String]) -> Option<El> {
    (!addresses.is_empty()).then(|| t(name).children(addresses.iter().map(|a| t("Attendee").child(mailbox_el(a)))))
}

fn html_body(html: &str) -> El {
    t("Body").attr("BodyType", "HTML").text(html)
}

fn reminder_is_set(a: &NewAppointment) -> El {
    t("ReminderIsSet").text(if a.reminder_minutes.is_some() { "true" } else { "false" })
}

fn bool_text(b: bool) -> &'static str {
    if b { "true" } else { "false" }
}

/// The recurrence of a series whose first occurrence is on `first_day` (local), which gives the weekday, day of the
/// month and month. The times of day come from the item's Start and End.
fn recurrence_el(pattern: &RecurrencePattern, first_day: NaiveDate) -> El {
    let day_of_month = || t("DayOfMonth").text(first_day.format("%-d").to_string());
    let rule = match pattern.kind {
        RecurrenceKind::Daily => t("DailyRecurrence").child(t("Interval").text("1")),
        RecurrenceKind::Weekdays => t("WeeklyRecurrence")
            .child(t("Interval").text("1"))
            .child(t("DaysOfWeek").text("Monday Tuesday Wednesday Thursday Friday")),
        RecurrenceKind::Weekly => {
            t("WeeklyRecurrence").child(t("Interval").text("1")).child(t("DaysOfWeek").text(first_day.format("%A").to_string()))
        }
        RecurrenceKind::Monthly => t("AbsoluteMonthlyRecurrence").child(t("Interval").text("1")).child(day_of_month()),
        RecurrenceKind::Yearly => {
            t("AbsoluteYearlyRecurrence").child(day_of_month()).child(t("Month").text(first_day.format("%B").to_string()))
        }
    };
    let start = t("StartDate").text(first_day.format("%Y-%m-%d").to_string());
    let range = match pattern.until {
        Some(until) => t("EndDateRecurrence").child(start).child(t("EndDate").text(until.format("%Y-%m-%d").to_string())),
        None => t("NoEndRecurrence").child(start),
    };
    t("Recurrence").child(rule).child(range)
}

fn set_calendar_field(uri: &str, value: El) -> El {
    t("SetItemField").child(field(uri)).child(t("CalendarItem").child(value))
}

fn first_item(msg: &El) -> Option<&El> {
    msg.get(ns::M, "Items").and_then(|i| i.elements().next())
}

/// Without the change key: the change goes to the item as it is now (a list or a notification may be older than the
/// latest change to it).
fn current(id: &ItemId) -> ItemId {
    ItemId::new(id.id.clone(), None)
}

impl EwsClient {
    /// Calendar items overlapping [start, end); recurring meetings are expanded into occurrences. Sorted by start.
    pub async fn find_appointments(&self, start: Time, end: Time) -> Result<Vec<CalendarEvent>, EwsError> {
        let request = m("FindItem")
            .attr("Traversal", "Shallow")
            .child(
                m("ItemShape")
                    .child(t("BaseShape").text("IdOnly"))
                    .child(t("AdditionalProperties").children(CALENDAR_SUMMARY_FIELDS.into_iter().map(field))),
            )
            .child(
                m("CalendarView").attr("MaxEntriesReturned", "1000").attr("StartDate", ews_date(start)).attr("EndDate", ews_date(end)),
            )
            .child(m("ParentFolderIds").child(distinguished_folder("calendar")));
        let response = self.execute(request, true).await?;
        let msg = single(&response)?;
        let mut events = msg
            .get(ns::M, "RootFolder")
            .and_then(|r| r.get(ns::T, "Items"))
            .map(|items| items.elements().map(parse_calendar_event).collect::<Result<Vec<_>, _>>())
            .transpose()?
            .unwrap_or_default();
        events.sort_by_key(|e| e.start);
        Ok(events)
    }

    pub async fn get_appointment(&self, id: &ItemId) -> Result<CalendarEventDetail, EwsError> {
        self.appointment(item_id_el(id, "ItemId")).await
    }

    /// The series (recurring master) an occurrence belongs to. Its id edits or deletes the whole series; its start and
    /// end are those of the first occurrence.
    pub async fn get_recurring_master(&self, occurrence: &ItemId) -> Result<CalendarEventDetail, EwsError> {
        self.appointment(t("RecurringMasterItemId").attr("OccurrenceId", occurrence.id.clone())).await
    }

    async fn appointment(&self, item_id: El) -> Result<CalendarEventDetail, EwsError> {
        let more = [
            "item:Body",
            "calendar:RequiredAttendees",
            "calendar:OptionalAttendees",
            "item:ReminderIsSet",
            "item:ReminderMinutesBeforeStart",
            "calendar:JoinOnlineMeetingUrl",
            "item:Attachments",
        ];
        let request = m("GetItem")
            .child(
                m("ItemShape")
                    .child(t("BaseShape").text("IdOnly"))
                    .child(t("BodyType").text("HTML"))
                    .child(t("FilterHtmlContent").text("true"))
                    .child(t("AdditionalProperties").children(CALENDAR_SUMMARY_FIELDS.into_iter().chain(more).map(field))),
            )
            .child(m("ItemIds").child(item_id));
        let response = self.execute(request, true).await?;
        let item = first_item(single(&response)?).ok_or_else(|| EwsError::Server {
            code: Some("ErrorItemNotFound".into()),
            message: "The event was not found.".into(),
        })?;
        let body = item.get(ns::T, "Body");
        Ok(CalendarEventDetail {
            event: parse_calendar_event(item)?,
            body: body.map(El::value).unwrap_or_default(),
            is_html: !body.and_then(|b| b.attr_value("BodyType")).is_some_and(|v| v.eq_ignore_ascii_case("Text")),
            required_attendees: parse_attendees(item.get(ns::T, "RequiredAttendees")),
            optional_attendees: parse_attendees(item.get(ns::T, "OptionalAttendees")),
            reminder_minutes: (item.t_bool("ReminderIsSet") == Some(true))
                .then(|| item.t_i32("ReminderMinutesBeforeStart").unwrap_or(15)),
            join_url: item.t_str("JoinOnlineMeetingUrl").filter(|j| !j.is_empty()),
            attachments: Some(parse_attachments(item).into_iter().filter(|a| !a.is_inline).collect()),
        })
    }

    /// Updates an appointment or a meeting you organize. With `notify_attendees` attendees receive the update. The
    /// body, the attendee list and the times are only written when the caller says they changed, so formatting and
    /// optional attendees set in Outlook are preserved, and so are the changed occurrences of a series.
    pub async fn update_appointment(
        &self,
        id: &ItemId,
        appointment: &NewAppointment,
        update_body: bool,
        update_attendees: bool,
        update_times: bool,
        notify_attendees: bool,
    ) -> Result<(), EwsError> {
        if appointment.end <= appointment.start {
            return Err(EwsError::InvalidInput(InputProblem::EndBeforeStart));
        }
        let mut updates = vec![
            set_calendar_field("item:Subject", t("Subject").text(appointment.subject.as_str())),
            set_calendar_field("item:ReminderIsSet", reminder_is_set(appointment)),
        ];
        if update_times {
            updates.push(set_calendar_field("calendar:Start", t("Start").text(ews_date(appointment.start))));
            updates.push(set_calendar_field("calendar:End", t("End").text(ews_date(appointment.end))));
            updates.push(set_calendar_field("calendar:IsAllDayEvent", t("IsAllDayEvent").text(bool_text(appointment.is_all_day))));
        }
        updates.push(set_calendar_field(
            "calendar:LegacyFreeBusyStatus",
            t("LegacyFreeBusyStatus").text(free_busy_name(appointment.free_busy)),
        ));
        updates.push(if appointment.location.trim().is_empty() {
            t("DeleteItemField").child(field("calendar:Location"))
        } else {
            set_calendar_field("calendar:Location", t("Location").text(appointment.location.as_str()))
        });
        if let Some(minutes) = appointment.reminder_minutes {
            updates.push(set_calendar_field("item:ReminderMinutesBeforeStart", t("ReminderMinutesBeforeStart").text(minutes.to_string())));
        }
        if update_body {
            updates.push(set_calendar_field("item:Body", html_body(&appointment.html_body)));
        }
        if update_attendees {
            updates.push(match attendees("RequiredAttendees", &appointment.required_attendees) {
                Some(list) => set_calendar_field("calendar:RequiredAttendees", list),
                None => t("DeleteItemField").child(field("calendar:RequiredAttendees")),
            });
        }
        self.update_calendar_item(id, updates, notify_attendees).await
    }

    /// Gives an appointment a new start and end (moved or resized in the calendar grid).
    pub async fn move_appointment(&self, id: &ItemId, start: Time, end: Time, notify_attendees: bool) -> Result<(), EwsError> {
        let updates = vec![
            set_calendar_field("calendar:Start", t("Start").text(ews_date(start))),
            set_calendar_field("calendar:End", t("End").text(ews_date(end))),
        ];
        self.update_calendar_item(id, updates, notify_attendees).await
    }

    async fn update_calendar_item(&self, id: &ItemId, updates: Vec<El>, notify_attendees: bool) -> Result<(), EwsError> {
        let request = m("UpdateItem")
            .attr("ConflictResolution", "AlwaysOverwrite")
            .attr("SendMeetingInvitationsOrCancellations", if notify_attendees { "SendToAllAndSaveCopy" } else { "SendToNone" })
            .child(m("ItemChanges").child(t("ItemChange").child(item_id_el(&current(id), "ItemId")).child(t("Updates").children(updates))));
        let response = self.execute(request, true).await?;
        response_messages(&response).try_for_each(|msg| ok(msg).map(|_| ()))
    }

    /// Free/busy blocks of the given people (and rooms) between `start` and `end`. Free blocks are left out. A person
    /// the server could not answer for has `error` set: the server's text, or empty when it gave none.
    pub async fn get_availability(&self, addresses: &[String], start: Time, end: Time) -> Result<Vec<AttendeeAvailability>, EwsError> {
        if addresses.is_empty() {
            return Ok(Vec::new());
        }
        // The legacy TimeZone element is mandatory; describing UTC lets us exchange UTC times. Both transitions keep a
        // bias of 0 (so the clock never moves), but on different dates: Exchange rejects a zone whose standard and
        // daylight transitions are the same ("The specified time zone isn't valid").
        let utc_rule = |name: &str, day_order: &str, month: &str| {
            t(name)
                .child(t("Bias").text("0"))
                .child(t("Time").text("02:00:00"))
                .child(t("DayOrder").text(day_order))
                .child(t("Month").text(month))
                .child(t("DayOfWeek").text("Sunday"))
        };
        let request = m("GetUserAvailabilityRequest")
            .child(t("TimeZone").child(t("Bias").text("0")).child(utc_rule("StandardTime", "5", "10")).child(utc_rule("DaylightTime", "5", "3")))
            .child(m("MailboxDataArray").children(addresses.iter().map(|a| {
                t("MailboxData")
                    .child(t("Email").child(t("Address").text(a.as_str())))
                    .child(t("AttendeeType").text("Required"))
                    .child(t("ExcludeConflicts").text("false"))
            })))
            .child(
                t("FreeBusyViewOptions")
                    .child(t("TimeWindow").child(t("StartTime").text(utc_wall_clock(start))).child(t("EndTime").text(utc_wall_clock(end))))
                    .child(t("MergedFreeBusyIntervalInMinutes").text("30"))
                    .child(t("RequestedView").text("FreeBusy")),
            );
        let response = self.execute(request, false).await?;
        let results: Vec<&El> = response.descendants().into_iter().filter(|e| e.local() == "FreeBusyResponse").collect();
        let mut list = Vec::with_capacity(addresses.len());
        for (i, address) in addresses.iter().enumerate() {
            let r = results.get(i);
            let message = r.and_then(|r| r.elements().find(|e| e.local() == "ResponseMessage"));
            let failed = message.and_then(|m| m.attr_value("ResponseClass")) == Some("Error");
            let Some(r) = r.filter(|_| !failed) else {
                let text = message.and_then(|m| m.elements().find(|e| e.local() == "MessageText")).map(El::value);
                list.push(AttendeeAvailability { address: address.clone(), busy: Vec::new(), error: Some(text.unwrap_or_default()) });
                continue;
            };
            let mut busy = Vec::new();
            for e in r.descendants().into_iter().filter(|e| e.is(ns::T, "CalendarEvent")) {
                let (Some(start), Some(end)) = (e.t_time("StartTime"), e.t_time("EndTime")) else {
                    return Err(EwsError::Malformed("free/busy block without its times".into()));
                };
                let status = parse_free_busy(e.t_str("BusyType")).unwrap_or(FreeBusyStatus::Busy);
                if status != FreeBusyStatus::Free {
                    busy.push(BusyInterval { start, end, status });
                }
            }
            list.push(AttendeeAvailability { address: address.clone(), busy, error: None });
        }
        Ok(list)
    }

    /// Creates an appointment; when attendees are given it becomes a meeting and invitations are sent.
    pub async fn create_appointment(&self, appointment: &NewAppointment) -> Result<ItemId, EwsError> {
        if appointment.end <= appointment.start {
            return Err(EwsError::InvalidInput(InputProblem::EndBeforeStart));
        }
        let is_meeting = appointment.required_attendees.len() + appointment.optional_attendees.len() > 0;
        // A series starts on the start's day where the user is.
        let first_day = appointment.start.with_timezone(&Local).date_naive();
        // Element order follows the EWS schema (ItemType fields, then CalendarItemType fields).
        let item = t("CalendarItem")
            .child(t("Subject").text(appointment.subject.as_str()))
            .child(html_body(&appointment.html_body))
            .child(reminder_is_set(appointment))
            .opt(appointment.reminder_minutes.map(|m| t("ReminderMinutesBeforeStart").text(m.to_string())))
            .child(t("Start").text(ews_date(appointment.start)))
            .child(t("End").text(ews_date(appointment.end)))
            .child(t("IsAllDayEvent").text(bool_text(appointment.is_all_day)))
            .child(t("LegacyFreeBusyStatus").text(free_busy_name(appointment.free_busy)))
            .opt((!appointment.location.trim().is_empty()).then(|| t("Location").text(appointment.location.as_str())))
            .opt(attendees("RequiredAttendees", &appointment.required_attendees))
            .opt(attendees("OptionalAttendees", &appointment.optional_attendees))
            .opt(appointment.recurrence.as_ref().map(|r| recurrence_el(r, first_day)));
        let request = m("CreateItem")
            .attr("SendMeetingInvitations", if is_meeting { "SendToAllAndSaveCopy" } else { "SendToNone" })
            .child(m("SavedItemFolderId").child(distinguished_folder("calendar")))
            .child(m("Items").child(item));
        let response = self.execute(request, true).await?;
        parse_item_id(first_item(single(&response)?).and_then(|i| i.get(ns::T, "ItemId")))
    }

    /// Deletes an appointment. For meetings you organize, attendees receive a cancellation when asked.
    pub async fn delete_appointment(&self, id: &ItemId, send_cancellations: bool) -> Result<(), EwsError> {
        let request = m("DeleteItem")
            .attr("DeleteType", "MoveToDeletedItems")
            .attr("SendMeetingCancellations", if send_cancellations { "SendToAllAndSaveCopy" } else { "SendToNone" })
            .child(m("ItemIds").child(item_id_el(&current(id), "ItemId")));
        let response = self.execute(request, false).await?;
        response_messages(&response).try_for_each(|msg| ok(msg).map(|_| ()))
    }

    /// Accepts, tentatively accepts or declines a meeting (calendar item or meeting request message).
    pub async fn respond_to_meeting(&self, id: &ItemId, response: MeetingResponse, send_response: bool) -> Result<(), EwsError> {
        let reference = self.current_item_id(id).await?;
        let name = match response {
            MeetingResponse::Accept => "AcceptItem",
            MeetingResponse::Tentative => "TentativelyAcceptItem",
            MeetingResponse::Decline => "DeclineItem",
        };
        let request = m("CreateItem")
            .attr("MessageDisposition", if send_response { "SendAndSaveCopy" } else { "SaveOnly" })
            .child(m("Items").child(t(name).child(item_id_el(&reference, "ReferenceItemId"))));
        single(&self.execute(request, false).await?)?;
        Ok(())
    }

    /// The meeting a meeting invitation or cancellation is for: when, where, who organizes it, and its calendar item.
    /// A cancellation from a server before Exchange 2013 carries no times; they are read from its calendar item then.
    /// None when neither has them.
    pub async fn get_meeting_invitation(&self, message_id: &ItemId) -> Result<Option<MeetingInvitation>, EwsError> {
        let mut item = self.meeting_fields(message_id, &["meeting:AssociatedCalendarItemId"]).await?;
        let calendar_item = item
            .as_ref()
            .and_then(|i| i.get(ns::T, "AssociatedCalendarItemId"))
            .map(|c| parse_item_id(Some(c)))
            .transpose()?;
        if item.as_ref().and_then(|i| i.get(ns::T, "Start")).is_none()
            && let Some(cal) = &calendar_item
        {
            item = self.meeting_fields(cal, &[]).await?;
        }
        let Some(item) = item else { return Ok(None) };
        let (Some(start), Some(end)) = (item.t_time("Start"), item.t_time("End")) else { return Ok(None) };
        Ok(Some(MeetingInvitation {
            start,
            end,
            is_all_day: item.t_bool("IsAllDayEvent").unwrap_or(false),
            location: item.t_str("Location").unwrap_or_default(),
            organizer: parse_mailbox(item.get(ns::T, "Organizer").and_then(|o| o.get(ns::T, "Mailbox"))),
            calendar_item_id: calendar_item,
            is_series: item.t_str("CalendarItemType").as_deref() == Some("RecurringMaster"),
        }))
    }

    /// A meeting message's or calendar item's times, place and organizer (the fields its type has).
    async fn meeting_fields(&self, id: &ItemId, more: &[&str]) -> Result<Option<El>, EwsError> {
        let fields = ["calendar:Start", "calendar:End", "calendar:IsAllDayEvent", "calendar:Location", "calendar:Organizer", "calendar:CalendarItemType"];
        let request = m("GetItem")
            .child(
                m("ItemShape")
                    .child(t("BaseShape").text("IdOnly"))
                    .child(t("AdditionalProperties").children(fields.iter().chain(more).map(|f| field(f)))),
            )
            .child(m("ItemIds").child(item_id_el(&current(id), "ItemId")));
        let response = self.execute(request, true).await?;
        Ok(first_item(single(&response)?).cloned())
    }

    /// Takes a cancelled meeting off the calendar, as Outlook's "Remove from Calendar" does: the cancellation is
    /// answered with RemoveItem. Nothing is sent to the organizer.
    pub async fn remove_meeting_from_calendar(&self, cancellation_id: &ItemId) -> Result<(), EwsError> {
        let reference = self.current_item_id(cancellation_id).await?;
        let request = m("CreateItem")
            .attr("MessageDisposition", "SaveOnly")
            .child(m("Items").child(t("RemoveItem").child(item_id_el(&reference, "ReferenceItemId"))));
        single(&self.execute(request, false).await?)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use chrono::{Duration, FixedOffset, Local, NaiveDate, TimeZone};

    use crate::fake::{ok_body, FakeEwsServer};
    use crate::model::*;
    use crate::ops::testing::element_names;
    use crate::xml::{ns, El};
    use crate::{EwsError, InputProblem};

    fn at(y: i32, mo: u32, d: u32, h: u32, mi: u32, offset_hours: i32) -> Time {
        FixedOffset::east_opt(offset_hours * 3600).unwrap().with_ymd_and_hms(y, mo, d, h, mi, 0).unwrap()
    }

    fn field_uris(req: &El) -> Vec<String> {
        req.descendants().into_iter().filter(|e| e.is(ns::T, "FieldURI")).map(|f| f.attr_value("FieldURI").unwrap().to_owned()).collect()
    }

    fn all<'a>(req: &'a El, local: &str) -> Vec<&'a El> {
        req.descendants().into_iter().filter(|e| e.is(ns::T, local)).collect()
    }

    fn tz_of(server: &FakeEwsServer, i: usize) -> Option<String> {
        let h = server.headers()[i].clone()?;
        let tz = h.get(ns::T, "TimeZoneContext")?.get(ns::T, "TimeZoneDefinition")?.attr_value("Id")?.to_owned();
        Some(tz)
    }

    const UPDATE_OK: &str = r#"<m:UpdateItemResponse><m:ResponseMessages><m:UpdateItemResponseMessage ResponseClass="Success"><m:ResponseCode>NoError</m:ResponseCode><m:Items /></m:UpdateItemResponseMessage></m:ResponseMessages></m:UpdateItemResponse>"#;

    #[tokio::test]
    async fn find_appointments_uses_calendar_view_with_time_zone_and_parses_events() {
        let server = FakeEwsServer::new();
        server.on(
            "FindItem",
            &ok_body(
                "FindItem",
                r#"<m:RootFolder TotalItemsInView="2" IncludesLastItemInRange="true"><t:Items>
                  <t:CalendarItem><t:ItemId Id="B" ChangeKey="c" /><t:Subject>Sprint</t:Subject>
                    <t:Start>2026-10-26T09:00:00Z</t:Start><t:End>2026-10-26T10:00:00Z</t:End><t:IsAllDayEvent>false</t:IsAllDayEvent>
                    <t:LegacyFreeBusyStatus>Tentative</t:LegacyFreeBusyStatus><t:Location>Toplantı 3</t:Location>
                    <t:IsMeeting>true</t:IsMeeting><t:IsCancelled>false</t:IsCancelled><t:IsRecurring>true</t:IsRecurring>
                    <t:MyResponseType>NoResponseReceived</t:MyResponseType>
                    <t:Organizer><t:Mailbox><t:Name>Ali</t:Name><t:EmailAddress>ali@sirket.com</t:EmailAddress></t:Mailbox></t:Organizer>
                  </t:CalendarItem>
                  <t:CalendarItem><t:ItemId Id="A" ChangeKey="c" /><t:Subject>Bayram</t:Subject>
                    <t:Start>2026-10-25T21:00:00Z</t:Start><t:End>2026-10-26T21:00:00Z</t:End><t:IsAllDayEvent>true</t:IsAllDayEvent></t:CalendarItem>
                </t:Items></m:RootFolder>"#,
            ),
        );
        let client = server.client();
        client.set_time_zone_id(Some("Turkey Standard Time".into()));
        let events = client.find_appointments(at(2026, 10, 26, 0, 0, 3), at(2026, 11, 2, 0, 0, 3)).await.unwrap();
        let ids: Vec<_> = events.iter().map(|e| e.item_id.id.as_str()).collect();
        assert_eq!(ids, ["A", "B"]); // sorted by start
        let sprint = &events[1];
        assert_eq!(sprint.my_response, ResponseType::NoResponseReceived);
        assert_eq!(sprint.free_busy, FreeBusyStatus::Tentative);
        assert_eq!(sprint.organizer.as_ref().unwrap().address, "ali@sirket.com");
        assert!(sprint.is_meeting && sprint.is_recurring);
        assert!(events[0].is_all_day);
        let req = server.request("FindItem");
        let view = req.get(ns::M, "CalendarView").unwrap();
        assert_eq!(view.attr_value("StartDate"), Some("2026-10-25T21:00:00Z"));
        assert_eq!(view.attr_value("EndDate"), Some("2026-11-01T21:00:00Z"));
        let folders = all(&req, "DistinguishedFolderId");
        assert_eq!(folders.len(), 1);
        assert_eq!(folders[0].attr_value("Id"), Some("calendar"));
        assert_eq!(tz_of(&server, 0).as_deref(), Some("Turkey Standard Time"));
    }

    /// What Exchange answers for one event, with `sensitivity` in it.
    async fn private_when(sensitivity: &str) -> bool {
        let server = FakeEwsServer::new();
        server.on(
            "FindItem",
            &ok_body(
                "FindItem",
                &format!(
                    r#"<m:RootFolder TotalItemsInView="1" IncludesLastItemInRange="true"><t:Items>
                      <t:CalendarItem><t:ItemId Id="A" ChangeKey="c" /><t:Subject>Sprint</t:Subject>{sensitivity}
                        <t:Start>2026-10-26T09:00:00Z</t:Start><t:End>2026-10-26T10:00:00Z</t:End></t:CalendarItem>
                    </t:Items></m:RootFolder>"#
                ),
            ),
        );
        let events = server.client().find_appointments(at(2026, 10, 26, 0, 0, 3), at(2026, 11, 2, 0, 0, 3)).await.unwrap();
        assert!(field_uris(&server.request("FindItem")).contains(&"item:Sensitivity".to_owned()));
        events[0].is_private
    }

    #[tokio::test]
    async fn the_calendar_asks_for_and_reads_the_sensitivity() {
        assert!(!private_when("<t:Sensitivity>Normal</t:Sensitivity>").await);
        for marked in ["Personal", "Private", "Confidential", "SomethingNew"] {
            assert!(private_when(&format!("<t:Sensitivity>{marked}</t:Sensitivity>")).await, "{marked}");
        }
    }

    #[tokio::test]
    async fn an_event_without_a_sensitivity_counts_as_private() {
        assert!(private_when("").await);
    }

    #[tokio::test]
    async fn create_appointment_with_attendees_sends_invitations_in_schema_order() {
        let server = FakeEwsServer::new();
        server.on("CreateItem", &ok_body("CreateItem", r#"<m:Items><t:CalendarItem><t:ItemId Id="N" ChangeKey="c" /></t:CalendarItem></m:Items>"#));
        let id = server
            .client()
            .create_appointment(&NewAppointment {
                subject: "Planlama".into(),
                location: "Salon".into(),
                start: at(2026, 10, 27, 14, 0, 3),
                end: at(2026, 10, 27, 15, 0, 3),
                required_attendees: vec!["ayse@sirket.com".into()],
                reminder_minutes: Some(10),
                ..Default::default()
            })
            .await
            .unwrap();
        assert_eq!(id, ItemId::new("N", Some("c".into())));
        let req = server.request("CreateItem");
        assert_eq!(req.attr_value("SendMeetingInvitations"), Some("SendToAllAndSaveCopy"));
        let item = req.get(ns::M, "Items").unwrap().get(ns::T, "CalendarItem").unwrap();
        assert_eq!(
            element_names(item),
            ["Subject", "Body", "ReminderIsSet", "ReminderMinutesBeforeStart", "Start", "End", "IsAllDayEvent", "LegacyFreeBusyStatus", "Location", "RequiredAttendees"]
        );
        assert_eq!(item.get(ns::T, "Start").unwrap().value(), "2026-10-27T11:00:00Z");
        let emails: Vec<_> = all(item, "EmailAddress").into_iter().map(El::value).collect();
        assert_eq!(emails, ["ayse@sirket.com"]);
    }

    #[tokio::test]
    async fn create_appointment_rejects_end_before_start() {
        let server = FakeEwsServer::new();
        let now = at(2026, 10, 27, 14, 0, 3);
        let r = server.client().create_appointment(&NewAppointment { start: now, end: now, ..Default::default() }).await;
        assert_eq!(r, Err(EwsError::InvalidInput(InputProblem::EndBeforeStart)));
        assert!(server.requests().is_empty());
    }

    #[tokio::test]
    async fn respond_to_meeting_accepts_with_fresh_change_key() {
        let server = FakeEwsServer::new();
        server.on("GetItem", &ok_body("GetItem", r#"<m:Items><t:MeetingRequest><t:ItemId Id="MR" ChangeKey="FRESH" /></t:MeetingRequest></m:Items>"#));
        server.on("CreateItem", &ok_body("CreateItem", "<m:Items />"));
        server.client().respond_to_meeting(&ItemId::new("MR", Some("OLD".into())), MeetingResponse::Tentative, true).await.unwrap();
        let create = server.request("CreateItem");
        assert_eq!(create.attr_value("MessageDisposition"), Some("SendAndSaveCopy"));
        let reference = create.get(ns::M, "Items").unwrap().get(ns::T, "TentativelyAcceptItem").unwrap().get(ns::T, "ReferenceItemId").unwrap();
        assert_eq!(reference.attr_value("ChangeKey"), Some("FRESH"));
    }

    async fn created_recurrence(kind: RecurrenceKind) -> El {
        let server = FakeEwsServer::new();
        server.on("CreateItem", &ok_body("CreateItem", r#"<m:Items><t:CalendarItem><t:ItemId Id="S1" ChangeKey="c" /></t:CalendarItem></m:Items>"#));
        let start = Local.with_ymd_and_hms(2026, 10, 28, 9, 0, 0).unwrap().fixed_offset(); // a Wednesday
        server
            .client()
            .create_appointment(&NewAppointment {
                subject: "Planlama".into(),
                start,
                end: start + Duration::minutes(30),
                recurrence: Some(RecurrencePattern {
                    kind,
                    until: (kind == RecurrenceKind::Daily).then(|| NaiveDate::from_ymd_opt(2026, 11, 6).unwrap()),
                }),
                ..Default::default()
            })
            .await
            .unwrap();
        let item = server.request("CreateItem").get(ns::M, "Items").unwrap().get(ns::T, "CalendarItem").unwrap().clone();
        // The schema puts Recurrence after the attendees, as the last field written here.
        assert_eq!(element_names(&item).last().map(String::as_str), Some("Recurrence"));
        item.get(ns::T, "Recurrence").unwrap().clone()
    }

    #[tokio::test]
    async fn a_new_series_sends_its_recurrence_from_the_start_date() {
        let cases: [(RecurrenceKind, &str, Option<&str>, Option<&str>); 5] = [
            (RecurrenceKind::Daily, "DailyRecurrence", None, None),
            (RecurrenceKind::Weekdays, "WeeklyRecurrence", Some("Monday Tuesday Wednesday Thursday Friday"), None),
            (RecurrenceKind::Weekly, "WeeklyRecurrence", Some("Wednesday"), None),
            (RecurrenceKind::Monthly, "AbsoluteMonthlyRecurrence", None, Some("28")),
            (RecurrenceKind::Yearly, "AbsoluteYearlyRecurrence", None, Some("28")),
        ];
        for (kind, rule, days, day_of_month) in cases {
            let recurrence = created_recurrence(kind).await;
            let pattern = recurrence.elements().next().unwrap();
            assert_eq!(pattern.local(), rule, "{kind:?}");
            assert_eq!(pattern.child_value(ns::T, "DaysOfWeek").as_deref(), days, "{kind:?}");
            assert_eq!(pattern.child_value(ns::T, "DayOfMonth").as_deref(), day_of_month, "{kind:?}");
            if kind == RecurrenceKind::Yearly {
                assert_eq!(pattern.child_value(ns::T, "Month").as_deref(), Some("October"));
            }
            let range = recurrence.elements().last().unwrap();
            let daily = kind == RecurrenceKind::Daily;
            assert_eq!(range.local(), if daily { "EndDateRecurrence" } else { "NoEndRecurrence" });
            assert_eq!(range.child_value(ns::T, "StartDate").as_deref(), Some("2026-10-28"));
            if daily {
                assert_eq!(range.child_value(ns::T, "EndDate").as_deref(), Some("2026-11-06"));
            }
        }
    }

    #[tokio::test]
    async fn series_master_is_requested_by_occurrence_id() {
        let server = FakeEwsServer::new();
        server.on("GetItem", &ok_body("GetItem", r#"<m:Items><t:CalendarItem><t:ItemId Id="MASTER" ChangeKey="c" /><t:Subject>Seri</t:Subject><t:IsRecurring>true</t:IsRecurring></t:CalendarItem></m:Items>"#));
        let master = server.client().get_recurring_master(&ItemId::new("OCC", Some("c".into()))).await.unwrap();
        assert_eq!(master.event.item_id.id, "MASTER");
        let req = server.request("GetItem");
        let ids = all(&req, "RecurringMasterItemId");
        assert_eq!(ids.len(), 1);
        assert_eq!(ids[0].attr_value("OccurrenceId"), Some("OCC"));
    }

    #[tokio::test]
    async fn unchanged_times_are_not_written() {
        let server = FakeEwsServer::new();
        server.on("UpdateItem", UPDATE_OK);
        let start = at(2026, 10, 30, 15, 0, 3);
        let a = NewAppointment { subject: "Yeni ad".into(), start, end: start + Duration::hours(1), ..Default::default() };
        server.client().update_appointment(&ItemId::new("MASTER", Some("c".into())), &a, false, false, false, true).await.unwrap();
        let uris = field_uris(&server.request("UpdateItem"));
        assert!(uris.contains(&"item:Subject".into()));
        for f in ["calendar:Start", "calendar:End", "calendar:IsAllDayEvent"] {
            assert!(!uris.contains(&f.to_string()), "{f}");
        }
    }

    #[tokio::test]
    async fn get_appointment_reads_body_attendees_reminder_join_link_and_files() {
        let server = FakeEwsServer::new();
        server.on(
            "GetItem",
            &ok_body(
                "GetItem",
                r#"<m:Items><t:CalendarItem><t:ItemId Id="E1" ChangeKey="c" /><t:Subject>Planlama</t:Subject>
                  <t:Body BodyType="HTML">&lt;p&gt;Gündem&lt;/p&gt;</t:Body>
                  <t:Attachments>
                    <t:FileAttachment><t:AttachmentId Id="A1" /><t:Name>sunum.pdf</t:Name><t:Size>10</t:Size><t:IsInline>false</t:IsInline></t:FileAttachment>
                    <t:FileAttachment><t:AttachmentId Id="A2" /><t:Name>logo.png</t:Name><t:IsInline>true</t:IsInline></t:FileAttachment>
                  </t:Attachments>
                  <t:ReminderIsSet>true</t:ReminderIsSet>
                  <t:Start>2026-10-28T07:00:00Z</t:Start><t:End>2026-10-28T08:00:00Z</t:End>
                  <t:RequiredAttendees>
                    <t:Attendee><t:Mailbox><t:Name>Ayşe</t:Name><t:EmailAddress>ayse@sirket.com</t:EmailAddress></t:Mailbox><t:ResponseType>Accept</t:ResponseType></t:Attendee>
                    <t:Attendee><t:ResponseType>Accept</t:ResponseType></t:Attendee>
                  </t:RequiredAttendees>
                  <t:JoinOnlineMeetingUrl></t:JoinOnlineMeetingUrl>
                </t:CalendarItem></m:Items>"#,
            ),
        );
        let d = server.client().get_appointment(&ItemId::new("E1", Some("c".into()))).await.unwrap();
        assert_eq!(d.body, "<p>Gündem</p>");
        assert!(d.is_html);
        assert_eq!(d.required_attendees.len(), 1); // an attendee without a mailbox is left out
        assert_eq!(d.required_attendees[0].response, ResponseType::Accept);
        assert_eq!(d.reminder_minutes, Some(15)); // set, without minutes: Exchange's default
        assert_eq!(d.join_url, None); // empty is none
        let files: Vec<_> = d.attachments.unwrap().into_iter().map(|a| a.name).collect();
        assert_eq!(files, ["sunum.pdf"]);
        assert!(field_uris(&server.request("GetItem")).contains(&"calendar:JoinOnlineMeetingUrl".into()));
    }

    #[tokio::test]
    async fn a_missing_appointment_is_item_not_found() {
        let server = FakeEwsServer::new();
        server.on("GetItem", &ok_body("GetItem", "<m:Items />"));
        let r = server.client().get_appointment(&ItemId::new("E1", None)).await;
        assert_eq!(r.unwrap_err().response_code(), Some("ErrorItemNotFound"));
    }

    #[tokio::test]
    async fn updating_a_meeting_notifies_attendees_and_keeps_body_unless_changed() {
        let server = FakeEwsServer::new();
        server.on("UpdateItem", &ok_body("UpdateItem", "<m:Items />"));
        let a = NewAppointment {
            subject: "Yeni konu".into(),
            start: at(2026, 10, 28, 10, 0, 3),
            end: at(2026, 10, 28, 11, 0, 3),
            reminder_minutes: None,
            ..Default::default()
        };
        server.client().update_appointment(&ItemId::new("E1", Some("c".into())), &a, false, false, true, true).await.unwrap();
        let req = server.request("UpdateItem");
        assert_eq!(req.attr_value("SendMeetingInvitationsOrCancellations"), Some("SendToAllAndSaveCopy"));
        let uris = field_uris(&req);
        assert!(uris.contains(&"calendar:Start".into()));
        assert!(!uris.contains(&"item:Body".into()));
        assert!(!uris.contains(&"calendar:RequiredAttendees".into()));
        let reminder: Vec<_> = all(&req, "ReminderIsSet").into_iter().map(El::value).collect();
        assert_eq!(reminder, ["false"]);
        let start: Vec<_> = all(&req, "Start").into_iter().map(El::value).collect();
        assert_eq!(start, ["2026-10-28T07:00:00Z"]);
        // The update goes to the item as it is now, not to the version this client last saw.
        assert_eq!(all(&req, "ItemId")[0].attr_value("ChangeKey"), None);
    }

    #[tokio::test]
    async fn moving_an_appointment_only_changes_start_and_end() {
        let server = FakeEwsServer::new();
        server.on("UpdateItem", &ok_body("UpdateItem", "<m:Items />"));
        let start = at(2026, 10, 29, 14, 0, 0);
        server.client().move_appointment(&ItemId::new("E1", Some("c".into())), start, start + Duration::minutes(45), false).await.unwrap();
        let req = server.request("UpdateItem");
        assert_eq!(req.attr_value("SendMeetingInvitationsOrCancellations"), Some("SendToNone"));
        assert_eq!(field_uris(&req), ["calendar:Start", "calendar:End"]);
        let end: Vec<_> = all(&req, "End").into_iter().map(El::value).collect();
        assert_eq!(end, ["2026-10-29T14:45:00Z"]);
    }

    #[tokio::test]
    async fn availability_is_requested_in_utc_and_parsed_per_attendee() {
        let server = FakeEwsServer::new();
        server.on(
            "GetUserAvailabilityRequest",
            r#"<GetUserAvailabilityResponse xmlns="http://schemas.microsoft.com/exchange/services/2006/messages">
              <FreeBusyResponseArray>
                <FreeBusyResponse>
                  <ResponseMessage ResponseClass="Success"><ResponseCode>NoError</ResponseCode></ResponseMessage>
                  <FreeBusyView>
                    <FreeBusyViewType xmlns="http://schemas.microsoft.com/exchange/services/2006/types">FreeBusy</FreeBusyViewType>
                    <CalendarEventArray xmlns="http://schemas.microsoft.com/exchange/services/2006/types">
                      <CalendarEvent><StartTime>2026-10-28T07:00:00</StartTime><EndTime>2026-10-28T08:00:00</EndTime><BusyType>Busy</BusyType></CalendarEvent>
                      <CalendarEvent><StartTime>2026-10-28T09:00:00</StartTime><EndTime>2026-10-28T09:30:00</EndTime><BusyType>Free</BusyType></CalendarEvent>
                      <CalendarEvent><StartTime>2026-10-28T11:00:00</StartTime><EndTime>2026-10-28T12:00:00</EndTime><BusyType>Tentative</BusyType></CalendarEvent>
                    </CalendarEventArray>
                  </FreeBusyView>
                </FreeBusyResponse>
                <FreeBusyResponse>
                  <ResponseMessage ResponseClass="Error"><MessageText>Mailbox not found.</MessageText><ResponseCode>ErrorMailRecipientNotFound</ResponseCode></ResponseMessage>
                </FreeBusyResponse>
              </FreeBusyResponseArray>
            </GetUserAvailabilityResponse>"#,
        );
        let start = at(2026, 10, 28, 0, 0, 3);
        let result = server
            .client()
            .get_availability(&["ali@sirket.com".into(), "yok@sirket.com".into()], start, start + Duration::days(1))
            .await
            .unwrap();
        assert_eq!(result.len(), 2);
        let ali = &result[0];
        assert_eq!(ali.error, None);
        assert_eq!(ali.busy.len(), 2); // "Free" blocks are dropped
        assert_eq!(ali.busy[0].start, at(2026, 10, 28, 7, 0, 0));
        assert_eq!(ali.busy[1].status, FreeBusyStatus::Tentative);
        assert_eq!(result[1].error.as_deref(), Some("Mailbox not found."));

        let req = server.request("GetUserAvailabilityRequest");
        let st: Vec<_> = all(&req, "StartTime").into_iter().map(El::value).collect();
        assert_eq!(st, ["2026-10-27T21:00:00"]);
        assert_eq!(element_names(&req), ["TimeZone", "MailboxDataArray", "FreeBusyViewOptions"]);
        // UTC: no bias anywhere, but two distinct transitions (Exchange refuses identical ones as an invalid zone).
        let zone = req.get(ns::T, "TimeZone").unwrap();
        assert!(all(zone, "Bias").iter().all(|b| b.value() == "0"));
        let transition = |rule: &str| {
            zone.get(ns::T, rule).unwrap().elements().filter(|e| e.local() != "Bias").map(El::value).collect::<Vec<_>>().join("/")
        };
        assert_ne!(transition("StandardTime"), transition("DaylightTime"));
    }

    #[tokio::test]
    async fn availability_for_nobody_asks_nothing() {
        let server = FakeEwsServer::new();
        let start = at(2026, 10, 28, 0, 0, 3);
        assert!(server.client().get_availability(&[], start, start).await.unwrap().is_empty());
        assert!(server.requests().is_empty());
    }

    #[tokio::test]
    async fn removing_from_the_calendar_answers_the_cancellation_with_remove_item() {
        let server = FakeEwsServer::new();
        server.on("GetItem", &ok_body("GetItem", r#"<m:Items><t:MeetingCancellation><t:ItemId Id="MC" ChangeKey="FRESH" /></t:MeetingCancellation></m:Items>"#));
        server.on("CreateItem", &ok_body("CreateItem", "<m:Items />"));
        server.client().remove_meeting_from_calendar(&ItemId::new("MC", Some("OLD".into()))).await.unwrap();
        let create = server.request("CreateItem");
        assert_eq!(create.attr_value("MessageDisposition"), Some("SaveOnly")); // nothing is sent to the organizer
        let r = create.get(ns::M, "Items").unwrap().get(ns::T, "RemoveItem").unwrap().get(ns::T, "ReferenceItemId").unwrap();
        assert_eq!((r.attr_value("Id"), r.attr_value("ChangeKey")), (Some("MC"), Some("FRESH")));
    }

    #[tokio::test]
    async fn a_cancellation_without_the_meetings_times_takes_them_from_its_calendar_item() {
        // Servers before Exchange 2013 give a cancellation no Start or End, only its calendar item.
        let server = FakeEwsServer::new();
        server.on(
            "GetItem",
            &ok_body("GetItem", r#"<m:Items><t:MeetingCancellation><t:ItemId Id="MC" ChangeKey="k" /><t:AssociatedCalendarItemId Id="CAL1" ChangeKey="k" /></t:MeetingCancellation></m:Items>"#),
        );
        server.on(
            "GetItem",
            &ok_body(
                "GetItem",
                r#"<m:Items><t:CalendarItem><t:ItemId Id="CAL1" ChangeKey="k" />
                  <t:Start>2026-10-29T11:00:00Z</t:Start><t:End>2026-10-29T12:00:00Z</t:End><t:IsAllDayEvent>false</t:IsAllDayEvent>
                  <t:Location>Toplantı Odası 2</t:Location>
                  <t:Organizer><t:Mailbox><t:Name>Burak Şahin</t:Name><t:EmailAddress>burak@sirket.com</t:EmailAddress></t:Mailbox></t:Organizer>
                </t:CalendarItem></m:Items>"#,
            ),
        );
        let meeting = server.client().get_meeting_invitation(&ItemId::new("MC", Some("k".into()))).await.unwrap().unwrap();
        assert_eq!(meeting.start, at(2026, 10, 29, 11, 0, 0));
        assert_eq!(meeting.location, "Toplantı Odası 2");
        assert_eq!(meeting.organizer.unwrap().address, "burak@sirket.com");
        assert_eq!(meeting.calendar_item_id.unwrap().id, "CAL1");
    }

    #[tokio::test]
    async fn an_invitation_to_a_series_says_so() {
        for (kind, series) in [("RecurringMaster", true), ("Single", false), ("Occurrence", false)] {
            let server = FakeEwsServer::new();
            server.on(
                "GetItem",
                &ok_body(
                    "GetItem",
                    &format!(
                        r#"<m:Items><t:MeetingRequest><t:ItemId Id="M" ChangeKey="k" /><t:Start>2026-10-29T11:00:00Z</t:Start>
                          <t:End>2026-10-29T12:00:00Z</t:End><t:CalendarItemType>{kind}</t:CalendarItemType></t:MeetingRequest></m:Items>"#
                    ),
                ),
            );
            let meeting = server.client().get_meeting_invitation(&ItemId::new("M", None)).await.unwrap().unwrap();
            assert_eq!(meeting.is_series, series, "{kind}");
            assert!(format!("{:?}", server.request("GetItem")).contains("calendar:CalendarItemType"));
        }
    }

    #[tokio::test]
    async fn an_invitation_without_times_anywhere_is_none() {
        let server = FakeEwsServer::new();
        server.on("GetItem", &ok_body("GetItem", r#"<m:Items><t:Message><t:ItemId Id="M" ChangeKey="k" /></t:Message></m:Items>"#));
        assert_eq!(server.client().get_meeting_invitation(&ItemId::new("M", None)).await.unwrap(), None);
        assert_eq!(server.operations(), ["GetItem"]);
    }

    #[tokio::test]
    async fn delete_appointment_sends_cancellations_when_asked() {
        let server = FakeEwsServer::new();
        server.on("DeleteItem", &ok_body("DeleteItem", ""));
        server.on("DeleteItem", &ok_body("DeleteItem", ""));
        let client = server.client();
        client.delete_appointment(&ItemId::new("E1", Some("c".into())), true).await.unwrap();
        client.delete_appointment(&ItemId::new("E1", Some("c".into())), false).await.unwrap();
        let reqs = server.requests();
        assert_eq!(reqs[0].attr_value("SendMeetingCancellations"), Some("SendToAllAndSaveCopy"));
        assert_eq!(reqs[1].attr_value("SendMeetingCancellations"), Some("SendToNone"));
        assert_eq!(reqs[0].attr_value("DeleteType"), Some("MoveToDeletedItems"));
        assert_eq!(all(&reqs[0], "ItemId")[0].attr_value("ChangeKey"), None);
    }

    #[tokio::test]
    async fn calendar_requests_carry_time_zone() {
        let server = FakeEwsServer::new();
        server.on("FindItem", &ok_body("FindItem", "<m:RootFolder><t:Items /></m:RootFolder>"));
        server.on("CreateItem", &ok_body("CreateItem", r#"<m:Items><t:CalendarItem><t:ItemId Id="N" /></t:CalendarItem></m:Items>"#));
        server.on("GetReminders", r#"<m:GetRemindersResponse ResponseClass="Success"><m:ResponseCode>NoError</m:ResponseCode><m:Reminders /></m:GetRemindersResponse>"#);
        let client = server.client();
        client.set_time_zone_id(Some("Turkey Standard Time".into()));
        let start = at(2026, 10, 28, 9, 0, 3);
        client.find_appointments(start, start + Duration::days(1)).await.unwrap();
        client.create_appointment(&NewAppointment { start, end: start + Duration::hours(1), ..Default::default() }).await.unwrap();
        client.get_reminders(start, start + Duration::days(1)).await.unwrap();
        assert_eq!(tz_of(&server, 0).as_deref(), Some("Turkey Standard Time"));
        assert_eq!(tz_of(&server, 1).as_deref(), Some("Turkey Standard Time"));
        assert_eq!(tz_of(&server, 2), None); // reminders come in UTC, as on Windows
    }
}
