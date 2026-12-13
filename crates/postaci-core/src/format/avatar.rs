//! Initials and their soft colors (C# `AvatarColor`).

use super::{culture, Culture};
use regex::Regex;
use std::sync::LazyLock;

/// How many initials colors there are (the palette's `avatar0`..`avatar5`).
pub const COUNT: usize = 6;

/// The light theme's fill and text colors, for initials drawn inside a message body (a conversation's messages);
/// a dark page adapts them as it does the message's own colors.
pub const LIGHT_COLORS: [(&str, &str); COUNT] = [
    ("#DBE7F6", "#1D4A85"),
    ("#DCF1E2", "#1A6634"),
    ("#FBE6D2", "#874710"),
    ("#ECE1F6", "#682D8C"),
    ("#F9DEE3", "#982236"),
    ("#F5ECC8", "#6E5600"),
];

/// The dark theme's fill and text colors (C# `App.xaml` `AvatarFill0`..`AvatarText5`, dark dictionary).
pub const DARK_COLORS: [(&str, &str); COUNT] = [
    ("#1F3550", "#C7DCF5"),
    ("#1E3B27", "#BFE6CB"),
    ("#45301C", "#F5D3B3"),
    ("#392A4A", "#DFCBF0"),
    ("#48262D", "#F4C7D0"),
    ("#3F3615", "#EADBA0"),
];

/// The initials colors as CSS variables for the theme (`--avatar-fill-0`, `--avatar-text-0`, …), next to the
/// palette's: the same six colors in every palette, as on Windows.
pub fn css_variables(dark: bool) -> String {
    let colors = if dark { &DARK_COLORS } else { &LIGHT_COLORS };
    colors
        .iter()
        .enumerate()
        .map(|(i, (fill, text))| format!("--avatar-fill-{i}: {fill}; --avatar-text-{i}: {text};"))
        .collect::<Vec<_>>()
        .join(" ")
}

static BRACKETED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[\(\[\{<][^\)\]\}>]*[\)\]\}>]").unwrap());

/// The first letters of the first and last words, leaving out what is in parentheses or brackets
/// ("Emma Clarke (Operations)" → "EC"); one letter for a single word.
pub fn initials(name: &str) -> String {
    initials_in(culture(), name)
}

pub(crate) fn initials_in(c: Culture, name: &str) -> String {
    let text = BRACKETED.replace_all(name, " ");
    let words: Vec<char> =
        text.split_whitespace().filter_map(|w| w.chars().next()).filter(|ch| ch.is_alphanumeric()).collect();
    match words.as_slice() {
        [] => String::new(),
        [one] => c.upper(*one),
        [first, .., last] => c.upper(*first) + &c.upper(*last),
    }
}

/// 0 to [`COUNT`] - 1, the same for a person in every list and card and on Windows: FNV-1a over the lower-case text
/// (UTF-16, as .NET reads it), then the high bits (FNV's low bits follow single characters).
pub fn color_index(key: &str) -> usize {
    let key = key.trim();
    if key.is_empty() {
        return 0;
    }
    let mut hash: u32 = 2_166_136_261;
    let lower: String = key.chars().map(|ch| ch.to_lowercase().next().unwrap_or(ch)).collect();
    for unit in lower.encode_utf16() {
        hash ^= u32::from(unit);
        hash = hash.wrapping_mul(16_777_619);
    }
    ((u64::from(hash) * COUNT as u64) >> 32) as usize
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::format::Culture;

    #[test]
    fn a_person_keeps_one_initials_color_whatever_the_case() {
        let index = color_index("Elif.Kaya@Sirket.com");
        assert_eq!(index, color_index(" elif.kaya@sirket.com "));
        assert!(index < COUNT);
        assert_eq!(color_index(""), 0);
        // People of one company spread over the colors: no color for more than a third of them.
        let people: Vec<usize> = [
            "ali.veli", "ayse.kaya", "mert.demir", "deniz.yilmaz", "can.oz", "selin.ak", "burak.tas", "zeynep.acar",
            "emre.sahin", "ece.koc", "omer.cetin", "ipek.aydin",
        ]
        .iter()
        .map(|n| color_index(&format!("{n}@sirket.com.tr")))
        .collect();
        let mut distinct = people.clone();
        distinct.sort_unstable();
        distinct.dedup();
        assert!(distinct.len() >= 5, "colors: {people:?}");
        assert!(distinct.iter().all(|c| people.iter().filter(|p| *p == c).count() <= 4), "colors: {people:?}");
    }

    #[test]
    fn the_color_matches_the_windows_version() {
        // FNV-1a over the lower-case text, high bits: the values the C# AvatarColor.Index gives.
        assert_eq!(color_index("elif.kaya@sirket.com"), 0);
        assert_eq!(color_index("ali.veli@sirket.com.tr"), 3);
    }

    #[test]
    fn initials_are_the_first_and_last_words_first_letters() {
        assert_eq!(initials("Emma Clarke"), "EC");
        assert_eq!(initials("Emma Clarke (Operations)"), "EC");
        assert_eq!(initials("emma"), "E");
        assert_eq!(initials("Ali Veli Uzun"), "AU");
        assert_eq!(initials(""), "");
        assert_eq!(initials("- ."), "");
    }

    #[test]
    fn turkish_initials_keep_the_dotted_capital() {
        assert_eq!(initials("ilker ışık"), "İI");
        assert_eq!(initials_in(Culture::EnGb, "ilker ışık"), "II");
    }

    #[test]
    fn there_are_six_light_colors() {
        assert_eq!(LIGHT_COLORS.len(), COUNT);
        assert_eq!(LIGHT_COLORS[0], ("#DBE7F6", "#1D4A85"));
    }

    #[test]
    fn initials_colors_follow_the_theme() {
        let light = css_variables(false);
        assert!(light.contains("--avatar-fill-0: #DBE7F6;"), "{light}");
        assert!(light.contains("--avatar-text-5: #6E5600;"), "{light}");
        let dark = css_variables(true);
        assert!(dark.contains("--avatar-fill-0: #1F3550;"), "{dark}");
        assert!(dark.contains("--avatar-text-4: #F4C7D0;"), "{dark}");
        assert_eq!(dark.matches("--avatar-").count(), 2 * COUNT);
    }
}
