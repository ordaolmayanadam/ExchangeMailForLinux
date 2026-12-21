//! Event reminders (C# `ReminderWatcher`, `ReminderTiming`): which are due, and how long to snooze them.

pub mod timing;
pub mod watcher;

use postaci_ews::model::EventReminder;

/// A reminder that is due, with the online meeting to join when the event links to one.
#[derive(Debug, Clone, PartialEq)]
pub struct DueReminder {
    pub reminder: EventReminder,
    pub join_url: Option<String>,
}

impl DueReminder {
    /// Identifies the reminder of this event (occurrence), whatever reminder time Exchange reports for it.
    pub fn key(&self) -> String {
        key_of(&self.reminder)
    }
}

/// The item and the start of the event: Exchange can report a different reminder time for the same reminder from one
/// check to the next, which must not make it a new one.
pub fn key_of(r: &EventReminder) -> String {
    format!("{}|{}", r.item_id.id, r.start.timestamp())
}
