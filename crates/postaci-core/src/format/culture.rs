//! The date and number conventions in use. The Windows version formats with the system's culture when its language is
//! the interface language, else with tr-TR or en-GB (`Loc.Apply`); here the system's culture is the `LC_TIME` locale.

use crate::strings::Lang;
use chrono::Weekday;
use std::sync::atomic::{AtomicU8, Ordering};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Culture {
    /// tr-TR: "30.11.2026", "30 Kasım", 24-hour clock, weeks start on Monday.
    Tr,
    /// en-GB: "30/11/2026", "30 November", 24-hour clock, weeks start on Monday.
    EnGb,
    /// en-US: "11/30/2026", "November 30", 12-hour clock, weeks start on Sunday.
    EnUs,
}

/// tr-TR until the app sets it, so the library's tests see Turkish formats (as the Windows tests do).
static CURRENT: AtomicU8 = AtomicU8::new(0);

pub fn set_culture(culture: Culture) {
    CURRENT.store(culture as u8, Ordering::Relaxed);
}

pub fn culture() -> Culture {
    match CURRENT.load(Ordering::Relaxed) {
        1 => Culture::EnGb,
        2 => Culture::EnUs,
        _ => Culture::Tr,
    }
}

/// The culture for an interface language and the system's time locale (`LC_TIME`, else `LANG`): English in a US
/// locale formats the US way, any other English as en-GB, Turkish as tr-TR.
pub fn culture_for(lang: Lang, time_locale: Option<&str>) -> Culture {
    match lang {
        Lang::Tr => Culture::Tr,
        Lang::En if time_locale.is_some_and(|l| l.to_ascii_lowercase().starts_with("en_us")) => Culture::EnUs,
        Lang::En => Culture::EnGb,
    }
}

const TR_DAYS: [&str; 7] = ["Pazar", "Pazartesi", "Salı", "Çarşamba", "Perşembe", "Cuma", "Cumartesi"];
const TR_SHORT_DAYS: [&str; 7] = ["Paz", "Pzt", "Sal", "Çar", "Per", "Cum", "Cmt"];
const TR_MONTHS: [&str; 12] =
    ["Ocak", "Şubat", "Mart", "Nisan", "Mayıs", "Haziran", "Temmuz", "Ağustos", "Eylül", "Ekim", "Kasım", "Aralık"];
const TR_SHORT_MONTHS: [&str; 12] = ["Oca", "Şub", "Mar", "Nis", "May", "Haz", "Tem", "Ağu", "Eyl", "Eki", "Kas", "Ara"];
const EN_SHORT_MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
const EN_DAYS: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
const EN_SHORT_DAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
const EN_MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

impl Culture {
    pub(crate) fn day_name(self, day: Weekday) -> &'static str {
        let i = day.num_days_from_sunday() as usize;
        if self == Culture::Tr { TR_DAYS[i] } else { EN_DAYS[i] }
    }

    pub(crate) fn short_day_name(self, day: Weekday) -> &'static str {
        let i = day.num_days_from_sunday() as usize;
        if self == Culture::Tr { TR_SHORT_DAYS[i] } else { EN_SHORT_DAYS[i] }
    }

    /// `month` is 1 to 12.
    pub(crate) fn month_name(self, month: u32) -> &'static str {
        let i = (month as usize).clamp(1, 12) - 1;
        if self == Culture::Tr { TR_MONTHS[i] } else { EN_MONTHS[i] }
    }

    /// The abbreviated month ("MMM"): "Ara", "Dec". `month` is 1 to 12.
    pub(crate) fn short_month_name(self, month: u32) -> &'static str {
        let i = (month as usize).clamp(1, 12) - 1;
        if self == Culture::Tr { TR_SHORT_MONTHS[i] } else { EN_SHORT_MONTHS[i] }
    }

    pub(crate) fn first_day_of_week(self) -> Weekday {
        if self == Culture::EnUs { Weekday::Sun } else { Weekday::Mon }
    }

    /// Whether the day comes before the month ("9 Mart", "9 March") or after it ("March 9").
    pub(crate) fn day_first(self) -> bool {
        self != Culture::EnUs
    }

    pub(crate) fn decimal_separator(self) -> char {
        if self == Culture::Tr { ',' } else { '.' }
    }

    /// Upper case as the culture writes it: Turkish "i" is "İ".
    pub(crate) fn upper(self, c: char) -> String {
        if self == Culture::Tr && c == 'i' {
            return "İ".to_owned();
        }
        let mut up = c.to_uppercase();
        match (up.next(), up.next()) {
            (Some(u), None) => u.to_string(),
            _ => c.to_string(), // .NET maps one character to one: "ß" stays
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn english_follows_a_us_time_locale_and_is_british_otherwise() {
        assert_eq!(culture_for(Lang::En, Some("en_US.UTF-8")), Culture::EnUs);
        assert_eq!(culture_for(Lang::En, Some("en_GB.UTF-8")), Culture::EnGb);
        assert_eq!(culture_for(Lang::En, Some("tr_TR.UTF-8")), Culture::EnGb);
        assert_eq!(culture_for(Lang::En, None), Culture::EnGb);
        assert_eq!(culture_for(Lang::Tr, Some("en_US.UTF-8")), Culture::Tr);
    }

    #[test]
    fn turkish_upper_case_keeps_the_dot() {
        assert_eq!(Culture::Tr.upper('i'), "İ");
        assert_eq!(Culture::EnGb.upper('i'), "I");
        assert_eq!(Culture::Tr.upper('ş'), "Ş");
        assert_eq!(Culture::Tr.upper('ß'), "ß");
    }
}
