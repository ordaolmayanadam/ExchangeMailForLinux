//! A meeting reminder's timing (C# `ReminderTiming`): how long until the meeting starts ("10 dk sonra"), and snoozing
//! until a few minutes before it starts rather than for a fixed time.

use crate::calendar::format::duration;
use crate::strings::{fmt, text, S};
use postaci_ews::model::Time;
use std::time::Duration;

/// A choice of the snooze list: what is sent back, and what it shows.
#[derive(Debug, Clone, PartialEq)]
pub struct SnoozeChoice {
    pub value: String,
    pub label: String,
}

/// "10 dk sonra", "Şimdi" (within a minute of the start), "5 dk önce başladı".
pub fn starts_in(start: Time, now: Time) -> String {
    let left = start - now;
    if left.num_seconds().abs() < 60 {
        return text(S::Reminder_Now).to_owned();
    }
    // Both on the clock's zone (Exchange's times come in UTC).
    let start = start.with_timezone(&now.timezone());
    let (from, to) = if left > chrono::Duration::zero() { (now, start) } else { (start, now) };
    let length = duration(from.naive_local(), to.naive_local(), false);
    fmt(if left > chrono::Duration::zero() { S::Reminder_StartsIn } else { S::Reminder_StartedAgo }, &[&length])
}

const MINUTES_BEFORE_START: [i64; 4] = [15, 10, 5, 0];
const SNOOZE_MINUTES: [u64; 5] = [5, 10, 15, 30, 60];
const BEFORE: &str = "before:";
const FOR: &str = "for:";

/// The snooze list and the chosen one: for a meeting still ahead, until 15, 10 or 5 minutes before it starts or until
/// it starts (those still more than a minute away), 5 minutes before by default; otherwise (a task, a meeting under
/// way) for 5 to 60 minutes.
pub fn snooze_choices(start: Time, now: Time, is_meeting: bool) -> (Vec<SnoozeChoice>, String) {
    if is_meeting {
        let before: Vec<SnoozeChoice> = MINUTES_BEFORE_START
            .into_iter()
            .filter(|m| start - chrono::Duration::minutes(*m) > now + chrono::Duration::minutes(1))
            .map(|m| SnoozeChoice {
                value: format!("{BEFORE}{m}"),
                label: if m == 0 { text(S::Reminder_SnoozeAtStart).to_owned() } else { fmt(S::Reminder_SnoozeBefore, &[&m]) },
            })
            .collect();
        if let Some(first) = before.first() {
            let selected = before.iter().find(|c| c.value == format!("{BEFORE}5")).unwrap_or(first).value.clone();
            return (before, selected);
        }
    }
    let fixed = SNOOZE_MINUTES
        .into_iter()
        .map(|m| SnoozeChoice {
            value: format!("{FOR}{m}"),
            label: if m == 60 { text(S::Reminder_SnoozeHour).to_owned() } else { fmt(S::Reminder_SnoozeMinutes, &[&m]) },
        })
        .collect();
    (fixed, format!("{FOR}5"))
}

/// How long to snooze for the chosen `value`, worked out when Snooze is clicked: until the chosen time before the start
/// (at least a minute), or the chosen minutes. A plain number is minutes; anything else, 5 minutes.
pub fn snooze_delay(value: Option<&str>, start: Time, now: Time) -> Duration {
    const MINUTE: Duration = Duration::from_secs(60);
    if let Some(before) = value.and_then(|v| v.strip_prefix(BEFORE)).and_then(|m| m.parse::<i64>().ok()) {
        let delay = (start - chrono::Duration::minutes(before) - now).to_std().unwrap_or_default();
        return delay.max(MINUTE);
    }
    let minutes = value.map(|v| v.strip_prefix(FOR).unwrap_or(v));
    match minutes.and_then(|m| m.parse::<u64>().ok()) {
        Some(m) if m > 0 => MINUTE * m as u32,
        _ => MINUTE * 5,
    }
}

/// What the notification's Snooze button does (Linux: a freedesktop notification has no list to choose from): the
/// list's default choice.
pub fn default_snooze(start: Time, now: Time, is_meeting: bool) -> Duration {
    let (_, selected) = snooze_choices(start, now, is_meeting);
    snooze_delay(Some(&selected), start, now)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{FixedOffset, TimeZone};

    fn now() -> Time {
        FixedOffset::east_opt(3 * 3600).unwrap().with_ymd_and_hms(2026, 12, 2, 9, 48, 0).unwrap()
    }

    fn start() -> Time {
        now() + chrono::Duration::minutes(12) // 10:00
    }

    fn mins(m: i64) -> chrono::Duration {
        chrono::Duration::minutes(m)
    }

    #[test]
    fn the_reminder_says_how_long_until_the_start() {
        assert_eq!(starts_in(start(), now()), "12 dk sonra");
        assert_eq!(starts_in(start() + chrono::Duration::hours(1), now()), "1 sa 12 dk sonra");
        assert_eq!(starts_in(start(), start() - chrono::Duration::seconds(20)), "Şimdi");
        assert_eq!(starts_in(start(), start() + mins(5)), "5 dk önce başladı");
    }

    #[test]
    fn the_time_until_the_start_does_not_depend_on_the_zones_it_comes_in() {
        // Exchange gives times in UTC; the clock is local.
        let utc = FixedOffset::east_opt(0).unwrap();
        assert_eq!(starts_in(start().with_timezone(&utc), now()), "12 dk sonra");
        assert_eq!(starts_in(now().with_timezone(&utc) - chrono::Duration::minutes(80), now()), "1 sa 20 dk önce başladı");
    }

    #[test]
    fn a_meeting_ahead_snoozes_until_minutes_before_it_starts() {
        let (choices, selected) = snooze_choices(start(), now(), true);
        // 15 minutes before has passed already; the rest are still ahead.
        let labels: Vec<_> = choices.iter().map(|c| c.label.as_str()).collect();
        assert_eq!(labels, ["Başlamasına 10 dk kala", "Başlamasına 5 dk kala", "Başladığında"]);
        assert_eq!(selected, choices[1].value); // 5 minutes before
        assert_eq!(snooze_delay(Some(&choices[1].value), start(), now()), Duration::from_secs(7 * 60)); // until 9:55
        assert_eq!(snooze_delay(Some(&choices[2].value), start(), now()), Duration::from_secs(12 * 60));
        // Clicked late: never less than a minute.
        assert_eq!(snooze_delay(Some(&choices[0].value), start(), now() + mins(4)), Duration::from_secs(60));
    }

    #[test]
    fn a_meeting_under_way_or_a_task_snoozes_for_a_while() {
        let (started, selected) = snooze_choices(start(), start() + mins(2), true);
        let labels: Vec<_> = started.iter().map(|c| c.label.as_str()).collect();
        assert_eq!(labels, ["5 dakika", "10 dakika", "15 dakika", "30 dakika", "1 saat"]);
        assert_eq!(snooze_delay(Some(&selected), start(), now()), Duration::from_secs(5 * 60));
        let (task, _) = snooze_choices(start(), now(), false);
        assert_eq!(snooze_delay(Some(&task[3].value), start(), now()), Duration::from_secs(30 * 60));
        // Plain minutes.
        assert_eq!(snooze_delay(Some("15"), start(), now()), Duration::from_secs(15 * 60));
        assert_eq!(snooze_delay(None, start(), now()), Duration::from_secs(5 * 60));
    }

    #[test]
    fn the_snooze_button_takes_the_default_choice() {
        assert_eq!(default_snooze(start(), now(), true), Duration::from_secs(7 * 60)); // 5 minutes before the start
        assert_eq!(default_snooze(start(), start() + mins(2), true), Duration::from_secs(5 * 60)); // under way
        assert_eq!(default_snooze(start(), now(), false), Duration::from_secs(5 * 60)); // a task
        // Only "at the start" is still ahead: that one.
        assert_eq!(default_snooze(start(), start() - mins(3), true), Duration::from_secs(3 * 60));
    }
}
