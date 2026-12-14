//! Dates, sizes and recipient lines (C# `MailFormat`). Times are shown in `now`'s time zone: the app passes the local
//! clock, tests a fixed offset. Formats follow [`culture()`](super::culture).

use super::{culture, Culture};
use chrono::{DateTime, Datelike, NaiveDate, NaiveDateTime, TimeZone, Timelike};
use postaci_ews::model::{MailboxAddress, Time};
use regex::Regex;
use std::sync::LazyLock;
use crate::strings::{fmt, S};

/// `value` on `now`'s clock.
pub(crate) fn on_clock<Tz: TimeZone>(value: &Time, now: &DateTime<Tz>) -> NaiveDateTime {
    value.with_timezone(&now.timezone()).naive_local()
}

fn two(n: u32) -> String {
    format!("{n:02}")
}

/// The short date ("d"): "20.11.2026", "20/11/2026", "11/20/2026".
pub(crate) fn short_date(c: Culture, d: NaiveDate) -> String {
    match c {
        Culture::Tr => format!("{}.{}.{}", d.day(), two(d.month()), d.year()),
        Culture::EnGb => format!("{}/{}/{}", two(d.day()), two(d.month()), d.year()),
        Culture::EnUs => format!("{}/{}/{}", d.month(), d.day(), d.year()),
    }
}

/// The short time ("t"): "20:05", or "8:05 PM" in the US.
pub(crate) fn short_time(c: Culture, t: NaiveDateTime) -> String {
    if c == Culture::EnUs {
        let (pm, hour) = t.hour12();
        format!("{hour}:{} {}", two(t.minute()), if pm { "PM" } else { "AM" })
    } else {
        format!("{}:{}", two(t.hour()), two(t.minute()))
    }
}

fn hour_minute(t: NaiveDateTime) -> String {
    format!("{}:{}", two(t.hour()), two(t.minute()))
}

/// The date at the end of a row: the time alone today, and yesterday under its own "Dün" heading
/// (`under_own_day`); a weekday and time within the week; the date before that. A message opened under a newer
/// conversation sits under the conversation's heading, so it names its day.
pub fn list_date<Tz: TimeZone>(value: &Time, now: &DateTime<Tz>, under_own_day: bool) -> String {
    list_date_in(culture(), value, now, under_own_day)
}

pub(crate) fn list_date_in<Tz: TimeZone>(c: Culture, value: &Time, now: &DateTime<Tz>, under_own_day: bool) -> String {
    let local = on_clock(value, now);
    let today = now.naive_local().date();
    let day = local.date();
    let yesterday = today.pred_opt().unwrap_or(today);
    if day == today || (under_own_day && day == yesterday) {
        return hour_minute(local);
    }
    if day > today - chrono::Days::new(7) {
        return format!("{} {}", c.short_day_name(day.weekday()), hour_minute(local));
    }
    short_date(c, day)
}

/// The full date and time ("f"), in `zone`: "30 Kasım 2026 Pazartesi 20:05"; empty without a date.
pub fn long_date<Tz: TimeZone>(value: Option<&Time>, zone: &Tz) -> String {
    long_date_in(culture(), value, zone)
}

pub(crate) fn long_date_in<Tz: TimeZone>(c: Culture, value: Option<&Time>, zone: &Tz) -> String {
    let Some(v) = value else { return String::new() };
    let t = v.with_timezone(zone).naive_local();
    format!("{} {}", long_day_in(c, t.date()), short_time(c, t))
}

/// The long date ("D"): "30 Kasım 2026 Pazartesi", "Monday, 30 November 2026", "Monday, November 30, 2026".
pub fn long_day(d: NaiveDate) -> String {
    long_day_in(culture(), d)
}

pub(crate) fn long_day_in(c: Culture, d: NaiveDate) -> String {
    let (day, month) = (c.day_name(d.weekday()), c.month_name(d.month()));
    match c {
        Culture::Tr => format!("{} {month} {} {day}", d.day(), d.year()),
        Culture::EnGb => format!("{day}, {} {month} {}", d.day(), d.year()),
        Culture::EnUs => format!("{day}, {month} {}, {}", d.day(), d.year()),
    }
}

/// The short time ("t") in the current culture: "14:00", "2:00 PM".
pub fn time_of_day(t: NaiveDateTime) -> String {
    short_time(culture(), t)
}

/// The short date alone ("d"): "14.12.2026", as a date picker shows its day.
pub fn short_day(d: NaiveDate) -> String {
    short_day_in(culture(), d)
}

pub fn short_day_in(c: Culture, d: NaiveDate) -> String {
    short_date(c, d)
}

/// The short date and time ("g"): "30.11.2026 20:05".
pub fn date_time(t: NaiveDateTime) -> String {
    date_time_in(culture(), t)
}

pub(crate) fn date_time_in(c: Culture, t: NaiveDateTime) -> String {
    format!("{} {}", short_date(c, t.date()), short_time(c, t))
}

/// The month and year ("Y") in the current culture: "Aralık 2026".
pub fn month_year(year: i32, month: u32) -> String {
    year_month(culture(), year, month)
}

/// The day's name ("dddd"): "Pazartesi".
pub fn weekday_name(d: NaiveDate) -> &'static str {
    culture().day_name(d.weekday())
}

/// The day's short name ("ddd"): "Pzt".
pub fn short_weekday_name(d: NaiveDate) -> &'static str {
    culture().short_day_name(d.weekday())
}

/// The date beside the sender in the reading pane, short enough for one line: "Pzt 30 Kasım, 20:00"; another
/// year's with the year: "30 Kasım 2025, 20:00". The full date is [`long_date`].
pub fn header_date<Tz: TimeZone>(value: Option<&Time>, now: &DateTime<Tz>) -> String {
    header_date_in(culture(), value, now)
}

pub(crate) fn header_date_in<Tz: TimeZone>(c: Culture, value: Option<&Time>, now: &DateTime<Tz>) -> String {
    let Some(v) = value else { return String::new() };
    let local = on_clock(v, now);
    let d = local.date();
    let day = if d.year() == now.naive_local().year() {
        format!("{} {}", c.short_day_name(d.weekday()), day_month_in(c, d))
    } else {
        day_month_year_in(c, d)
    };
    format!("{day}, {}", short_time(c, local))
}

/// Day and month in the culture's order: "3 Mart", "3 March" or "March 3".
pub fn day_month(d: NaiveDate) -> String {
    day_month_in(culture(), d)
}

pub(crate) fn day_month_in(c: Culture, d: NaiveDate) -> String {
    if c.day_first() { format!("{} {}", d.day(), c.month_name(d.month())) } else { format!("{} {}", c.month_name(d.month()), d.day()) }
}

/// [`day_month`] with the year: "3 Mart 2026" or "March 3, 2026".
pub fn day_month_year(d: NaiveDate) -> String {
    day_month_year_in(culture(), d)
}

/// A day typed into a date box: the short date ("14.12.2026") or the date with the month's name ("14 Aralık 2026"),
/// in the current culture's order; none for anything else or a day that does not exist.
pub fn parse_day(text: &str) -> Option<NaiveDate> {
    parse_day_in(culture(), text)
}

pub(crate) fn parse_day_in(c: Culture, text: &str) -> Option<NaiveDate> {
    let text = text.trim();
    let parts: Vec<&str> = text.split(['.', '/', '-']).collect();
    if parts.len() == 3 && parts.iter().all(|p| !p.is_empty() && p.chars().all(|ch| ch.is_ascii_digit())) {
        let n: Vec<u32> = parts.iter().map(|p| p.parse().ok()).collect::<Option<_>>()?;
        let (day, month) = if c.day_first() { (n[0], n[1]) } else { (n[1], n[0]) };
        return NaiveDate::from_ymd_opt(i32::try_from(n[2]).ok()?, month, day);
    }
    // "14 Aralık 2026", "14 December 2026" or "December 14, 2026".
    let words: Vec<String> = text.replace(',', " ").split_whitespace().map(str::to_lowercase).collect();
    if words.len() != 3 {
        return None;
    }
    let month_of = |w: &str| (1..=12).find(|m| c.month_name(*m).to_lowercase() == w);
    let (day, month) = match month_of(&words[1]) {
        Some(m) => (&words[0], m),
        None => (&words[1], month_of(&words[0])?),
    };
    NaiveDate::from_ymd_opt(words[2].parse().ok()?, month, day.parse().ok()?)
}

pub(crate) fn day_month_year_in(c: Culture, d: NaiveDate) -> String {
    if c.day_first() {
        format!("{} {} {}", d.day(), c.month_name(d.month()), d.year())
    } else {
        format!("{} {}, {}", c.month_name(d.month()), d.day(), d.year())
    }
}

/// The month and year ("Y"): "Kasım 2026".
pub(crate) fn year_month(c: Culture, year: i32, month: u32) -> String {
    format!("{} {year}", c.month_name(month))
}

/// A span of days, naming the month and year once where they are shared: "23–29 Kasım 2026" or
/// "November 23–29, 2026"; "30 Kasım – 6 Aralık 2026"; across years both dates in full.
pub fn day_range(first: NaiveDate, last: NaiveDate) -> String {
    day_range_in(culture(), first, last)
}

pub(crate) fn day_range_in(c: Culture, first: NaiveDate, last: NaiveDate) -> String {
    if first.year() != last.year() {
        return format!("{} – {}", day_month_year_in(c, first), day_month_year_in(c, last));
    }
    if first.month() != last.month() {
        return format!("{} – {}", day_month_in(c, first), day_month_year_in(c, last));
    }
    let month = c.month_name(last.month());
    if c.day_first() {
        format!("{}–{} {month} {}", first.day(), last.day(), last.year())
    } else {
        format!("{month} {}–{}, {}", first.day(), last.day(), last.year())
    }
}

/// "900 B", "353,3 KB", "5,3 MB": one decimal at most, in the culture's separator.
pub fn file_size(bytes: u64) -> String {
    file_size_in(culture(), bytes)
}

pub(crate) fn file_size_in(c: Culture, bytes: u64) -> String {
    let (value, unit) = match bytes {
        b if b < 1024 => return format!("{b} B"),
        b if b < 1024 * 1024 => (b as f64 / 1024.0, "KB"),
        b => (b as f64 / (1024.0 * 1024.0), "MB"),
    };
    let mut text = format!("{value:.1}");
    if text.ends_with(".0") {
        text.truncate(text.len() - 2);
    }
    format!("{} {unit}", text.replace('.', &c.decimal_separator().to_string()))
}

/// How many names a recipient line shows before "and N more": all of up to four, else the first three (so the rest
/// is always at least two people).
pub fn shown_recipients(count: usize) -> usize {
    if count > 4 { 3 } else { count }
}

/// Recipients as the list joins them: "A, B, C ve 3 kişi daha".
pub fn recipient_line(people: &[MailboxAddress]) -> String {
    let shown = shown_recipients(people.len());
    let line = people[..shown].iter().map(MailboxAddress::display).collect::<Vec<_>>().join(", ");
    if shown == people.len() { line } else { format!("{line} {}", fmt(S::Mail_MoreRecipients, &[&(people.len() - shown)])) }
}

static REPLY_PREFIXES: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^\s*(?:(?:re|fw|fwd|ynt|ilt|\x{130}lt|aw|wg|sv|vs)\s*(?:\[\d+\])?\s*:\s*)+").unwrap()
});

/// A subject without the reply and forward prefixes clients add ("RE:", "FW:", Outlook's Turkish ones, German
/// "AW:"/"WG:", …), however many: a conversation's topic. The subject itself when nothing is left.
pub fn conversation_topic(subject: &str) -> String {
    let topic = REPLY_PREFIXES.replace(subject, "");
    let topic = topic.trim();
    if topic.is_empty() { subject.to_owned() } else { topic.to_owned() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::format::Culture;
    use chrono::{DateTime, FixedOffset, NaiveDate, TimeZone};
    use postaci_ews::model::MailboxAddress;

    fn at(year: i32, month: u32, day: u32, hour: u32, minute: u32) -> DateTime<FixedOffset> {
        FixedOffset::east_opt(3 * 3600).unwrap().with_ymd_and_hms(year, month, day, hour, minute, 0).unwrap()
    }

    /// Thursday, 3 December 2026, in the afternoon (C# `MessageGroupsTests.Now`).
    fn now() -> DateTime<FixedOffset> {
        at(2026, 12, 3, 14, 0)
    }

    #[test]
    fn a_row_names_its_day_only_where_the_heading_does_not() {
        assert_eq!(list_date(&at(2026, 12, 3, 9, 0), &now(), true), "09:00");
        assert_eq!(list_date(&at(2026, 12, 2, 16, 0), &now(), true), "16:00"); // under "Dün" the heading names the day
        assert_eq!(list_date(&at(2026, 12, 1, 16, 0), &now(), true), "Sal 16:00");
        assert_eq!(list_date(&at(2026, 11, 20, 16, 0), &now(), true), "20.11.2026");
    }

    #[test]
    fn a_message_opened_under_a_newer_conversation_keeps_its_day() {
        // It sits under "Bugün" with its conversation, so "16:00" alone would read as today.
        assert_eq!(list_date(&at(2026, 12, 2, 16, 0), &now(), false), "Çar 16:00");
    }

    #[test]
    fn list_time_shows_only_the_hour_today_and_yesterday() {
        assert_eq!(list_date(&at(2026, 12, 3, 0, 5), &now(), true), "00:05");
        assert_eq!(list_date(&at(2026, 12, 2, 23, 59), &now(), true), "23:59");
    }

    #[test]
    fn list_time_shows_day_and_hour_within_a_week() {
        assert_eq!(list_date(&at(2026, 11, 27, 8, 30), &now(), true), "Cum 08:30");
        assert_eq!(list_date_in(Culture::EnUs, &at(2026, 11, 27, 20, 30), &now(), true), "Fri 20:30");
    }

    #[test]
    fn list_time_shows_short_date_after_a_week() {
        assert_eq!(list_date(&at(2026, 11, 26, 8, 30), &now(), true), "26.11.2026");
        assert_eq!(list_date_in(Culture::EnGb, &at(2026, 11, 6, 8, 30), &now(), true), "06/11/2026");
        assert_eq!(list_date_in(Culture::EnUs, &at(2026, 11, 6, 8, 30), &now(), true), "11/6/2026");
    }

    #[test]
    fn the_list_date_is_in_the_clocks_time_zone() {
        // 23:30 UTC on 2 December is 02:30 on the 3rd in Istanbul: today.
        let utc = FixedOffset::east_opt(0).unwrap().with_ymd_and_hms(2026, 12, 2, 23, 30, 0).unwrap();
        assert_eq!(list_date(&utc, &now(), true), "02:30");
    }

    #[test]
    fn the_reading_pane_date_is_short_and_names_the_year_only_when_another() {
        let now = at(2026, 11, 30, 21, 0);
        assert_eq!(header_date(Some(&at(2026, 11, 30, 20, 0)), &now), "Pzt 30 Kasım, 20:00");
        assert_eq!(header_date(Some(&at(2025, 3, 3, 9, 0)), &now), "3 Mart 2025, 09:00");
        assert_eq!(header_date(None, &now), "");
        assert_eq!(header_date_in(Culture::EnUs, Some(&at(2026, 11, 30, 20, 5)), &now), "Mon November 30, 8:05 PM");
    }

    #[test]
    fn the_long_date_names_the_weekday_and_time() {
        let zone = FixedOffset::east_opt(3 * 3600).unwrap();
        let d = at(2026, 11, 30, 20, 5);
        assert_eq!(long_date(Some(&d), &zone), "30 Kasım 2026 Pazartesi 20:05");
        assert_eq!(long_date_in(Culture::EnGb, Some(&d), &zone), "Monday, 30 November 2026 20:05");
        assert_eq!(long_date_in(Culture::EnUs, Some(&d), &zone), "Monday, November 30, 2026 8:05 PM");
        assert_eq!(long_date(None, &zone), "");
    }

    #[test]
    fn the_general_date_is_the_short_date_and_time() {
        let t = NaiveDate::from_ymd_opt(2026, 11, 30).unwrap().and_hms_opt(20, 5, 0).unwrap();
        assert_eq!(date_time(t), "30.11.2026 20:05");
        assert_eq!(date_time_in(Culture::EnGb, t), "30/11/2026 20:05");
        assert_eq!(date_time_in(Culture::EnUs, t), "11/30/2026 8:05 PM");
    }

    #[test]
    fn the_date_box_shows_the_short_date() {
        let d = NaiveDate::from_ymd_opt(2026, 12, 4).unwrap();
        assert_eq!(short_day_in(Culture::Tr, d), "4.12.2026");
        assert_eq!(short_day_in(Culture::EnGb, d), "04/12/2026");
        assert_eq!(short_day_in(Culture::EnUs, d), "12/4/2026");
        // What it shows reads back.
        for c in [Culture::Tr, Culture::EnGb, Culture::EnUs] {
            assert_eq!(parse_day_in(c, &short_day_in(c, d)), Some(d));
        }
    }

    #[test]
    fn typed_days_are_read_in_both_forms() {
        let day = NaiveDate::from_ymd_opt(2026, 12, 14).unwrap();
        assert_eq!(parse_day("14.12.2026"), Some(day));
        assert_eq!(parse_day(" 14 Aralık 2026 "), Some(day));
        assert_eq!(parse_day("14 aralık 2026"), Some(day));
        assert_eq!(parse_day(""), None);
        assert_eq!(parse_day("31.02.2026"), None);
        assert_eq!(parse_day("yarın"), None);
        // Each culture reads back what it shows.
        for c in [Culture::Tr, Culture::EnGb, Culture::EnUs] {
            assert_eq!(parse_day_in(c, &short_date(c, day)), Some(day));
            assert_eq!(parse_day_in(c, &day_month_year_in(c, day)), Some(day));
        }
    }

    #[test]
    fn day_and_month_follow_the_culture_order() {
        let day = NaiveDate::from_ymd_opt(2026, 3, 9).unwrap();
        assert_eq!(day_month(day), "9 Mart");
        assert_eq!(day_month_year(day), "9 Mart 2026");
        assert_eq!(day_month_in(Culture::EnUs, day), "March 9");
        assert_eq!(day_month_year_in(Culture::EnUs, day), "March 9, 2026");
        assert_eq!(day_month_in(Culture::EnGb, day), "9 March");
        assert_eq!(day_month_year_in(Culture::EnGb, day), "9 March 2026");
    }

    #[test]
    fn a_span_of_days_names_a_shared_month_and_year_once() {
        let d = |y, m, d| NaiveDate::from_ymd_opt(y, m, d).unwrap();
        assert_eq!(day_range(d(2026, 11, 23), d(2026, 11, 29)), "23–29 Kasım 2026");
        assert_eq!(day_range(d(2026, 11, 30), d(2026, 12, 6)), "30 Kasım – 6 Aralık 2026");
        assert_eq!(day_range(d(2026, 12, 28), d(2027, 1, 3)), "28 Aralık 2026 – 3 Ocak 2027");
        assert_eq!(day_range_in(Culture::EnUs, d(2026, 11, 23), d(2026, 11, 29)), "November 23–29, 2026");
        assert_eq!(day_range_in(Culture::EnUs, d(2026, 11, 30), d(2026, 12, 6)), "November 30 – December 6, 2026");
    }

    #[test]
    fn file_sizes_use_the_cultures_decimal_separator() {
        assert_eq!(file_size(900), "900 B");
        assert_eq!(file_size(361_779), "353,3 KB");
        assert_eq!(file_size(2048), "2 KB");
        assert_eq!(file_size(5 * 1024 * 1024 + 300 * 1024), "5,3 MB");
        assert_eq!(file_size_in(Culture::EnGb, 361_779), "353.3 KB");
    }

    #[test]
    fn a_recipient_line_names_up_to_four_then_counts_the_rest() {
        let people = |n: usize| -> Vec<MailboxAddress> {
            (0..n).map(|i| MailboxAddress { name: Some(format!("K{i}")), address: format!("k{i}@x.example") }).collect()
        };
        assert_eq!(
            recipient_line(&[
                MailboxAddress { name: Some("Deniz".into()), address: "d@x.example".into() },
                MailboxAddress { name: Some("Burak".into()), address: "b@x.example".into() },
            ]),
            "Deniz, Burak"
        );
        assert_eq!(recipient_line(&people(4)), "K0, K1, K2, K3");
        assert_eq!(recipient_line(&people(6)), "K0, K1, K2 ve 3 kişi daha");
        assert_eq!(shown_recipients(4), 4);
        assert_eq!(shown_recipients(5), 3);
        assert_eq!(shown_recipients(40), 3);
        assert_eq!(shown_recipients(1), 1);
    }

    #[test]
    fn a_conversation_title_leaves_out_reply_prefixes() {
        assert_eq!(conversation_topic("RE: Weekly agenda"), "Weekly agenda");
        assert_eq!(conversation_topic("Re: FW: RE: Weekly agenda"), "Weekly agenda");
        assert_eq!(conversation_topic("YNT: İLT: Haftalık gündem"), "Haftalık gündem");
        assert_eq!(conversation_topic("AW[2]: Termin"), "Termin");
        assert_eq!(conversation_topic("Regarding the shipment"), "Regarding the shipment");
        assert_eq!(conversation_topic("RE:"), "RE:");
    }
}
