//! Dates, names, sizes and headings as the list and the reading pane show them (C# `MailFormat`, `RecipientParser`,
//! `AvatarColor`, `FileKinds`, `MessageGroups`, `AccessibleText`).

pub mod avatar;
pub mod file_kind;
pub mod groups;
pub mod mail_format;
pub mod recipients;

mod culture;

pub use culture::{compare_text, culture, culture_for, set_culture, Culture};

/// The non-empty parts, comma-separated: names read out for list rows (screen readers pause at commas).
pub fn accessible_join(parts: &[&str]) -> String {
    parts.iter().map(|p| p.trim()).filter(|p| !p.is_empty()).collect::<Vec<_>>().join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accessible_text_leaves_out_empty_parts() {
        assert_eq!(accessible_join(&["Ali", " ", "", "Teklif"]), "Ali, Teklif");
        assert_eq!(accessible_join(&[]), "");
    }
}
