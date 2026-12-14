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

    /// Two texts in the culture's alphabetical order, case aside (C# `StringComparison.CurrentCultureIgnoreCase`):
    /// Turkish puts Ç after C, Ğ after G, I before İ, Ö after O, Ş after S and Ü after U; English reads accented
    /// letters as their plain ones. Signs and digits come before letters.
    pub fn compare_text(self, a: &str, b: &str) -> std::cmp::Ordering {
        // The letters first; an accent only decides between otherwise equal texts.
        let (ka, kb) = (a.chars().map(|c| self.sort_weight(c)), b.chars().map(|c| self.sort_weight(c)));
        ka.clone().map(|w| w.0).cmp(kb.clone().map(|w| w.0)).then_with(|| ka.map(|w| w.1).cmp(kb.map(|w| w.1)))
    }

    /// Where a character sorts: (primary place, the character itself as a tie-break).
    fn sort_weight(self, c: char) -> (u32, u32) {
        const TR_ALPHABET: &str = "abcçdefgğhıijklmnoöpqrsştuüvwxyz";
        const EN_ALPHABET: &str = "abcdefghijklmnopqrstuvwxyz";
        const LETTERS: u32 = 0x10000;
        let lower = match (self, c) {
            (Culture::Tr, 'I') => 'ı',
            (Culture::Tr, 'İ') => 'i',
            _ => c.to_lowercase().next().unwrap_or(c),
        };
        if !lower.is_alphabetic() {
            return (u32::from(lower), 0);
        }
        let (alphabet, letter) = if self == Culture::Tr { (TR_ALPHABET, lower) } else { (EN_ALPHABET, fold_accent(lower)) };
        match alphabet.chars().position(|l| l == letter) {
            Some(at) => (LETTERS + at as u32, u32::from(lower)),
            None => (LETTERS + 100 + u32::from(fold_accent(lower)), u32::from(lower)),
        }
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

/// A Latin letter without its accent ("é" → "e", "ç" → "c"), for English sorting.
fn fold_accent(c: char) -> char {
    match c {
        'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' => 'a',
        'ç' => 'c',
        'è' | 'é' | 'ê' | 'ë' => 'e',
        'ì' | 'í' | 'î' | 'ï' | 'ı' => 'i',
        'ñ' => 'n',
        'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' => 'o',
        'ù' | 'ú' | 'û' | 'ü' => 'u',
        'ý' | 'ÿ' => 'y',
        'ğ' => 'g',
        'ş' => 's',
        _ => c,
    }
}

/// [`Culture::compare_text`] in the culture in use.
pub fn compare_text(a: &str, b: &str) -> std::cmp::Ordering {
    culture().compare_text(a, b)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cmp::Ordering::{Greater, Less};

    #[test]
    fn turkish_letters_sort_in_alphabet_order() {
        let tr = Culture::Tr;
        assert_eq!(tr.compare_text("Can", "Çağrı"), Less);
        assert_eq!(tr.compare_text("Çağrı", "Deniz"), Less);
        assert_eq!(tr.compare_text("Irmak", "İlker"), Less);
        assert_eq!(tr.compare_text("İlker", "Jale"), Less);
        assert_eq!(tr.compare_text("Selin", "Şule"), Less);
        assert_eq!(tr.compare_text("Şule", "Tuna"), Less);
        assert_eq!(tr.compare_text("cem", "Can"), Greater); // case does not count
        assert_eq!(tr.compare_text("#", "A"), Less);
        assert_eq!(Culture::EnGb.compare_text("Zoe", "émile"), Greater);
    }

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
