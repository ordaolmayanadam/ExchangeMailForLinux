//! The interface's texts in Turkish and English, from the Windows version's resource files (`tools/gen-strings.ps1`).

mod generated;

pub use generated::S;

use std::sync::atomic::{AtomicU8, Ordering};

/// The interface language.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    Tr,
    En,
}

/// Turkish until the app sets it: tests assert Turkish texts, as the Windows tests do (`TestCulture`).
static CURRENT: AtomicU8 = AtomicU8::new(0);

pub fn set_language(lang: Lang) {
    CURRENT.store(if lang == Lang::En { 1 } else { 0 }, Ordering::Relaxed);
}

pub fn language() -> Lang {
    if CURRENT.load(Ordering::Relaxed) == 1 { Lang::En } else { Lang::Tr }
}

/// The language preference ("tr", "en", or empty for the system's), else the environment's `LANG`: Turkish if it
/// starts with "tr", English otherwise (the Windows `Loc` rule).
pub fn lang_from_preference(pref: &str, env_lang: Option<&str>) -> Lang {
    match pref.trim().to_ascii_lowercase().as_str() {
        "tr" => Lang::Tr,
        "en" => Lang::En,
        _ if env_lang.is_some_and(|l| l.to_ascii_lowercase().starts_with("tr")) => Lang::Tr,
        _ => Lang::En,
    }
}

/// Every key, in the generated order.
pub fn all() -> &'static [S] {
    &generated::ALL
}

pub fn text_in(s: S, lang: Lang) -> &'static str {
    let i = s as usize;
    if lang == Lang::En { generated::EN[i] } else { generated::TR[i] }
}

/// The text in the current language.
pub fn text(s: S) -> &'static str {
    text_in(s, language())
}

/// The text with `{0}`, `{1}`, … filled in, in the current language.
pub fn fmt(s: S, args: &[&dyn std::fmt::Display]) -> String {
    fmt_in(s, language(), args)
}

/// The count in the text for one or for more ("1 ek", "3 ek"; "1 attachment", "3 attachments").
pub fn count(n: i64, one: S, other: S) -> String {
    count_in(language(), n, one, other)
}

pub fn count_in(lang: Lang, n: i64, one: S, other: S) -> String {
    fmt_in(if n == 1 { one } else { other }, lang, &[&n])
}

pub fn fmt_in(s: S, lang: Lang, args: &[&dyn std::fmt::Display]) -> String {
    let template = text_in(s, lang);
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(start) = rest.find('{') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        let index = after.find('}').and_then(|end| after[..end].parse::<usize>().ok().map(|i| (i, end)));
        match index {
            Some((i, end)) if i < args.len() => {
                out.push_str(&args[i].to_string());
                rest = &after[end + 1..];
            }
            _ => {
                out.push('{');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    fn placeholders(s: &str) -> BTreeSet<String> {
        let mut found = BTreeSet::new();
        let mut rest = s;
        while let Some(start) = rest.find('{') {
            let after = &rest[start + 1..];
            match after.find('}') {
                Some(end) if after[..end].chars().all(|c| c.is_ascii_digit()) && end > 0 => {
                    found.insert(after[..end].to_owned());
                    rest = &after[end + 1..];
                }
                _ => rest = after,
            }
        }
        found
    }

    #[test]
    fn every_key_has_turkish_and_english_text() {
        for s in all() {
            assert!(!text_in(*s, Lang::Tr).is_empty(), "{s:?} has no Turkish text");
            assert!(!text_in(*s, Lang::En).is_empty(), "{s:?} has no English text");
        }
    }

    #[test]
    fn placeholders_match_between_languages() {
        for s in all() {
            assert_eq!(placeholders(text_in(*s, Lang::Tr)), placeholders(text_in(*s, Lang::En)), "{s:?}");
        }
    }

    #[test]
    fn fmt_fills_numbered_placeholders() {
        // "{0} eklenemedi: {1}"
        let s = all().iter().copied().find(|s| text_in(*s, Lang::Tr) == "{0} eklenemedi: {1}").unwrap();
        assert_eq!(fmt_in(s, Lang::Tr, &[&"rapor.pdf", &"çok büyük"]), "rapor.pdf eklenemedi: çok büyük");
    }

    #[test]
    fn a_count_picks_the_one_text_for_one() {
        assert_eq!(count_in(Lang::En, 1, S::Mail_AttachmentCount_One, S::Mail_AttachmentCount), "1 attachment");
        assert_eq!(count_in(Lang::En, 3, S::Mail_AttachmentCount_One, S::Mail_AttachmentCount), "3 attachments");
        assert_eq!(count(2, S::Mail_AttachmentCount_One, S::Mail_AttachmentCount), "2 ek");
    }

    #[test]
    fn language_follows_preference_then_environment() {
        assert_eq!(lang_from_preference("", Some("tr_TR.UTF-8")), Lang::Tr);
        assert_eq!(lang_from_preference("", Some("de_DE.UTF-8")), Lang::En);
        assert_eq!(lang_from_preference("", None), Lang::En);
        assert_eq!(lang_from_preference("en", Some("tr_TR.UTF-8")), Lang::En);
        assert_eq!(lang_from_preference("tr", Some("en_US.UTF-8")), Lang::Tr);
    }
}
