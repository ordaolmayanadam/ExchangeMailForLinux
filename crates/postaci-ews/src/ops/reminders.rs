//! Reminders kept in the mailbox: the Windows version's `EwsClient.Reminders.cs`.

use crate::client::{ok, parse_item_id, ChildExt, EwsClient};
use crate::error::EwsError;
use crate::model::{EventReminder, ItemId, Time};
use crate::ops::calendar::ews_date;
use crate::xml::{m, ns, t, El};

fn min_time() -> Time {
    chrono::DateTime::<chrono::Utc>::MIN_UTC.fixed_offset()
}

/// Without the change key: a notification may be older than the latest change to the event.
fn current_id(id: &ItemId) -> El {
    t("ItemId").attr("Id", id.id.clone())
}

impl EwsClient {
    /// The mailbox's reminders that are not dismissed and whose time falls between `begin` and `end`; snoozed ones
    /// come back at their new time.
    pub async fn get_reminders(&self, begin: Time, end: Time) -> Result<Vec<EventReminder>, EwsError> {
        // ReminderType is All, Current or Old; Exchange rejects anything else as an invalid request. All with a
        // window is what Microsoft recommends; Current would add every appointment's reminder, however old.
        let request = m("GetReminders")
            .child(m("BeginTime").text(ews_date(begin)))
            .child(m("EndTime").text(ews_date(end)))
            .child(m("MaxItems").text("100"))
            .child(m("ReminderType").text("All"));
        let response = self.execute(request, false).await?;
        let response = ok(&response)?;
        let Some(list) = response.get(ns::M, "Reminders") else { return Ok(Vec::new()) };
        list.all(ns::T, "Reminder")
            .map(|r| {
                Ok(EventReminder {
                    item_id: parse_item_id(r.get(ns::T, "ItemId"))?,
                    subject: r.t_str("Subject").unwrap_or_default(),
                    location: r.t_str("Location").unwrap_or_default(),
                    start: r.t_time("StartDate").unwrap_or_else(min_time),
                    end: r.t_time("EndDate").unwrap_or_else(min_time),
                    reminder_time: r.t_time("ReminderTime").unwrap_or_else(min_time),
                    is_calendar: r.t_str("ReminderGroup").as_deref() != Some("Task"),
                })
            })
            .collect()
    }

    /// Dismisses a reminder in the mailbox, so Outlook and phones no longer show it either. Returns whether Exchange
    /// reported the item as changed.
    pub async fn dismiss_reminder(&self, id: &ItemId) -> Result<bool, EwsError> {
        self.perform_reminder_action(t("ReminderItemAction").child(t("ActionType").text("Dismiss")).child(current_id(id))).await
    }

    /// Snoozes a reminder in the mailbox until `until`. Returns whether Exchange reported the item as changed.
    pub async fn snooze_reminder(&self, id: &ItemId, until: Time) -> Result<bool, EwsError> {
        self.perform_reminder_action(
            t("ReminderItemAction")
                .child(t("ActionType").text("Snooze"))
                .child(current_id(id))
                .child(t("NewReminderTime").text(ews_date(until))),
        )
        .await
    }

    async fn perform_reminder_action(&self, action: El) -> Result<bool, EwsError> {
        let request = m("PerformReminderAction").child(m("ReminderItemActions").child(action));
        let response = self.execute(request, false).await?;
        Ok(ok(&response)?.get(ns::M, "UpdatedItemIds").is_some_and(|u| u.elements().next().is_some()))
    }
}

#[cfg(test)]
mod tests {
    use chrono::{Duration, FixedOffset, TimeZone};

    use crate::fake::FakeEwsServer;
    use crate::model::*;
    use crate::ops::testing::element_names;
    use crate::xml::ns;

    fn now() -> Time {
        FixedOffset::east_opt(3 * 3600).unwrap().with_ymd_and_hms(2026, 10, 28, 10, 0, 0).unwrap() // a Wednesday
    }

    #[tokio::test]
    async fn reminders_are_read_and_snoozed_in_exchange() {
        let server = FakeEwsServer::new();
        server.on(
            "GetReminders",
            r#"<m:GetRemindersResponse ResponseClass="Success"><m:ResponseCode>NoError</m:ResponseCode><m:Reminders>
              <t:Reminder><t:Subject>Planlama</t:Subject><t:Location>Oda 3</t:Location><t:ReminderTime>2026-10-28T06:45:00Z</t:ReminderTime>
                <t:StartDate>2026-10-28T07:00:00Z</t:StartDate><t:EndDate>2026-10-28T08:00:00Z</t:EndDate>
                <t:ItemId Id="E1" ChangeKey="c" /><t:ReminderGroup>Calendar</t:ReminderGroup><t:UID>u</t:UID></t:Reminder>
              <t:Reminder><t:Subject>Görev</t:Subject><t:ReminderTime>2026-10-28T06:00:00Z</t:ReminderTime>
                <t:ItemId Id="T1" ChangeKey="c" /><t:ReminderGroup>Task</t:ReminderGroup></t:Reminder>
            </m:Reminders></m:GetRemindersResponse>"#,
        );
        server.on(
            "PerformReminderAction",
            r#"<m:PerformReminderActionResponse ResponseClass="Success"><m:ResponseCode>NoError</m:ResponseCode><m:UpdatedItemIds /></m:PerformReminderActionResponse>"#,
        );
        let client = server.client();
        let reminders = client.get_reminders(now() - Duration::days(1), now() + Duration::days(1)).await.unwrap();
        let changed = client.snooze_reminder(&reminders[0].item_id, now() + Duration::minutes(10)).await.unwrap();
        assert!(!changed); // UpdatedItemIds is empty

        let first = &reminders[0];
        assert_eq!((first.subject.as_str(), first.location.as_str(), first.is_calendar), ("Planlama", "Oda 3", true));
        assert_eq!(first.reminder_time, now() - Duration::minutes(15));
        assert!(!reminders[1].is_calendar);
        // The schema allows All, Current or Old (any other value is rejected as an invalid request); All with a
        // window gives the reminders whose time falls in it, as Microsoft recommends.
        let req = server.request("GetReminders");
        assert_eq!(req.child_value(ns::M, "ReminderType").as_deref(), Some("All"));
        assert_eq!(element_names(&req), ["BeginTime", "EndTime", "MaxItems", "ReminderType"]);
        assert_eq!(req.child_value(ns::M, "BeginTime").as_deref(), Some("2026-10-27T07:00:00Z"));
        let req = server.request("PerformReminderAction");
        let action = req.descendants().into_iter().find(|e| e.is(ns::T, "ReminderItemAction")).unwrap();
        assert_eq!(action.child_value(ns::T, "ActionType").as_deref(), Some("Snooze"));
        assert_eq!(action.child_value(ns::T, "NewReminderTime").as_deref(), Some("2026-10-28T07:10:00Z"));
        // A notification may be older than the event's last change.
        assert_eq!(action.get(ns::T, "ItemId").unwrap().attr_value("ChangeKey"), None);
    }

    #[tokio::test]
    async fn dismissing_reports_whether_exchange_changed_the_item() {
        let server = FakeEwsServer::new();
        server.on(
            "PerformReminderAction",
            r#"<m:PerformReminderActionResponse ResponseClass="Success"><m:ResponseCode>NoError</m:ResponseCode><m:UpdatedItemIds><t:ItemId Id="E1" ChangeKey="d" /></m:UpdatedItemIds></m:PerformReminderActionResponse>"#,
        );
        assert!(server.client().dismiss_reminder(&ItemId::new("E1", Some("c".into()))).await.unwrap());
        let req = server.request("PerformReminderAction");
        let action = req.descendants().into_iter().find(|e| e.is(ns::T, "ReminderItemAction")).unwrap().clone();
        assert_eq!(element_names(&action), ["ActionType", "ItemId"]);
        assert_eq!(action.child_value(ns::T, "ActionType").as_deref(), Some("Dismiss"));
    }
}
