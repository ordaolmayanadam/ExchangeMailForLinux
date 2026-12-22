//! Quiet hours (C# `QuietHours`): when new mail shows no notification (mail still arrives; reminders are not
//! affected). Quiet by the clock (a daily range, which may cross midnight), on weekends, or while the calendar shows
//! the user busy.

use crate::preferences::UserPreferences;
use chrono::{Datelike, NaiveDateTime, NaiveTime, Weekday};
use postaci_ews::model::{CalendarEvent, FreeBusyStatus, Importance, MailSummary, Time};

/// Whether a notification would disturb now. `busy` None: the calendar was not asked or could not be.
pub fn is_quiet(p: &UserPreferences, now: NaiveDateTime, busy: Option<bool>) -> bool {
    quiet_by_clock(p, now) || (p.quiet_in_meetings && busy == Some(true))
}

/// Whether the calendar has to be asked to decide (only for meetings, and only when the clock does not decide).
pub fn needs_calendar(p: &UserPreferences, now: NaiveDateTime) -> bool {
    p.quiet_in_meetings && !quiet_by_clock(p, now)
}

/// The mail to notify about: all of it, or while quiet only high importance mail if that is allowed.
pub fn to_notify(items: &[MailSummary], quiet: bool, high_importance: bool) -> Vec<MailSummary> {
    match (quiet, high_importance) {
        (false, _) => items.to_vec(),
        (true, true) => items.iter().filter(|i| i.importance == Importance::High).cloned().collect(),
        (true, false) => Vec::new(),
    }
}

/// Whether an event marks the user busy or away at `now` (tentative and free do not).
pub fn is_busy(events: &[CalendarEvent], now: Time) -> bool {
    events.iter().any(|e| {
        !e.is_cancelled && matches!(e.free_busy, FreeBusyStatus::Busy | FreeBusyStatus::OOF) && e.start <= now && e.end > now
    })
}

fn quiet_by_clock(p: &UserPreferences, now: NaiveDateTime) -> bool {
    if p.quiet_weekends && matches!(now.weekday(), Weekday::Sat | Weekday::Sun) {
        return true;
    }
    let (Some(start), Some(end)) = (parse(&p.quiet_start), parse(&p.quiet_end)) else { return false };
    if !p.quiet_hours_enabled || start == end {
        return false;
    }
    let time = now.time();
    if start < end { time >= start && time < end } else { time >= start || time < end }
}

/// "HH:mm" exactly, as C# `TryParseExact`; anything else is no time.
fn parse(text: &str) -> Option<NaiveTime> {
    (text.len() == 5).then(|| NaiveTime::parse_from_str(text, "%H:%M").ok()).flatten()
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{FixedOffset, NaiveDate, TimeZone};
    use postaci_ews::model::{FreeBusyStatus, Importance, ItemId, ResponseType};

    fn prefs(enabled: bool, start: &str, end: &str, weekends: bool, meetings: bool) -> UserPreferences {
        UserPreferences {
            quiet_hours_enabled: enabled,
            quiet_start: start.into(),
            quiet_end: end.into(),
            quiet_weekends: weekends,
            quiet_in_meetings: meetings,
            ..UserPreferences::default()
        }
    }

    fn evening() -> UserPreferences {
        prefs(true, "18:00", "09:00", false, false)
    }

    /// 2 December 2026 is a Wednesday.
    fn at(hour: u32, minute: u32, day: u32) -> NaiveDateTime {
        NaiveDate::from_ymd_opt(2026, 12, day).unwrap().and_hms_opt(hour, minute, 0).unwrap()
    }

    #[test]
    fn a_range_over_midnight() {
        for (h, m, quiet) in [(17, 59, false), (18, 0, true), (23, 30, true), (3, 0, true), (8, 59, true), (9, 0, false), (12, 0, false)] {
            assert_eq!(is_quiet(&evening(), at(h, m, 2), None), quiet, "{h}:{m}");
        }
    }

    #[test]
    fn a_range_within_a_day() {
        for (h, m, quiet) in [(12, 59, false), (13, 0, true), (13, 59, true), (14, 0, false)] {
            assert_eq!(is_quiet(&prefs(true, "13:00", "14:00", false, false), at(h, m, 2), None), quiet, "{h}:{m}");
        }
    }

    #[test]
    fn off_means_never_quiet_by_the_clock() {
        assert!(!is_quiet(&prefs(false, "18:00", "09:00", false, false), at(23, 0, 2), None));
    }

    #[test]
    fn the_same_start_and_end_is_no_range() {
        assert!(!is_quiet(&prefs(true, "09:00", "09:00", false, false), at(9, 0, 2), None));
    }

    #[test]
    fn weekends() {
        let saturday_noon = at(12, 0, 5);
        assert!(!is_quiet(&evening(), saturday_noon, None));
        assert!(is_quiet(&prefs(true, "18:00", "09:00", true, false), saturday_noon, None));
        assert!(is_quiet(&prefs(false, "18:00", "09:00", true, false), at(12, 0, 6), None));
    }

    #[test]
    fn meetings() {
        let p = prefs(false, "18:00", "09:00", false, true);
        assert!(is_quiet(&p, at(11, 0, 2), Some(true)));
        assert!(!is_quiet(&p, at(11, 0, 2), Some(false)));
        // Unknown (the calendar could not be asked): not quiet, so nothing is missed.
        assert!(!is_quiet(&p, at(11, 0, 2), None));
        assert!(!is_quiet(&prefs(false, "18:00", "09:00", false, false), at(11, 0, 2), Some(true)));
    }

    #[test]
    fn broken_times_mean_no_range() {
        assert!(!is_quiet(&prefs(true, "akşam", "25:00", false, false), at(23, 0, 2), None));
    }

    #[test]
    fn the_calendar_is_asked_only_when_it_matters() {
        assert!(needs_calendar(&prefs(false, "18:00", "09:00", false, true), at(11, 0, 2)));
        assert!(!needs_calendar(&prefs(true, "18:00", "09:00", false, true), at(23, 0, 2))); // quiet by the clock already
        assert!(!needs_calendar(&prefs(true, "18:00", "09:00", false, false), at(11, 0, 2)));
    }

    fn mail(id: &str, importance: Importance) -> MailSummary {
        MailSummary {
            item_id: ItemId { id: id.into(), change_key: None },
            subject: "s".into(),
            from: None,
            display_to: String::new(),
            received: FixedOffset::east_opt(3 * 3600).unwrap().with_ymd_and_hms(2026, 12, 2, 11, 0, 0).unwrap(),
            is_read: false,
            has_attachments: false,
            importance,
            preview: String::new(),
            item_class: "IPM.Note".into(),
        }
    }

    #[test]
    fn while_quiet_only_high_importance_mail_is_shown_when_allowed() {
        let items = [mail("1", Importance::Normal), mail("2", Importance::High)];
        assert_eq!(to_notify(&items, false, true).len(), 2);
        assert_eq!(to_notify(&items, true, true), vec![items[1].clone()]);
        assert!(to_notify(&items, true, false).is_empty());
    }

    #[test]
    fn defaults() {
        let p = UserPreferences::default();
        assert_eq!(
            (p.quiet_hours_enabled, p.quiet_start.as_str(), p.quiet_end.as_str(), p.quiet_weekends, p.quiet_in_meetings, p.notify_high_importance),
            (false, "18:00", "09:00", false, false, true)
        );
    }

    fn event(start: u32, end: u32, free_busy: FreeBusyStatus, cancelled: bool) -> CalendarEvent {
        let zone = FixedOffset::east_opt(3 * 3600).unwrap();
        let day = NaiveDate::from_ymd_opt(2026, 12, 2).unwrap().and_hms_opt(0, 0, 0).unwrap();
        let time = |h: u32| zone.from_local_datetime(&(day + chrono::Duration::hours(h.into()))).unwrap();
        CalendarEvent {
            item_id: ItemId { id: "e".into(), change_key: None },
            subject: "s".into(),
            start: time(start),
            end: time(end),
            is_all_day: false,
            location: String::new(),
            organizer: None,
            my_response: ResponseType::Accept,
            is_meeting: true,
            is_cancelled: cancelled,
            is_recurring: false,
            is_private: false,
            free_busy,
        }
    }

    #[test]
    fn busy_or_away_now_counts() {
        let now = FixedOffset::east_opt(3 * 3600).unwrap().with_ymd_and_hms(2026, 12, 2, 11, 0, 0).unwrap();
        assert!(is_busy(&[event(10, 12, FreeBusyStatus::Busy, false)], now));
        assert!(is_busy(&[event(0, 24, FreeBusyStatus::OOF, false)], now));
        assert!(!is_busy(&[event(10, 12, FreeBusyStatus::Tentative, false)], now));
        assert!(!is_busy(&[event(10, 12, FreeBusyStatus::Free, false)], now));
        assert!(!is_busy(&[event(10, 12, FreeBusyStatus::Busy, true)], now));
        assert!(!is_busy(&[event(9, 11, FreeBusyStatus::Busy, false)], now)); // just ended
        assert!(!is_busy(&[], now));
    }
}
