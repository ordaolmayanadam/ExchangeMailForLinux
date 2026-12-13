//! The file name an attachment is saved or opened as (C# `MailPage.AttachmentFileName` and `FreePath`).

use crate::strings::{text, S};
use postaci_ews::model::AttachmentInfo;
use std::collections::HashSet;

/// The file name an attachment is saved as in a folder whose names (lowercased) are `taken`: only its last part (no
/// way out of the folder), no characters a file system refuses, a message attached to one as an `.eml` file, and
/// "ad (2).pdf" when the name is taken.
pub fn file_name_for(attachment: &AttachmentInfo, taken: &HashSet<String>) -> String {
    let last = attachment.name.rsplit(['/', '\\']).next().unwrap_or("");
    let cleaned: String = last.chars().map(|c| if c.is_control() || ":*?\"<>|".contains(c) { '_' } else { c }).collect();
    // Dots at the ends make "..", hidden files, or names Windows drives refuse.
    let mut name = cleaned.trim_matches(|c: char| c.is_whitespace() || c == '.').to_owned();
    if name.is_empty() {
        name = text(S::Mail_FileType).to_owned();
    }
    if attachment.is_item_attachment && !name.to_lowercase().ends_with(".eml") {
        name.push_str(".eml");
    }
    if !taken.contains(&name.to_lowercase()) {
        return name;
    }
    let (stem, extension) = match name.rfind('.') {
        Some(dot) if dot > 0 => (&name[..dot], &name[dot..]),
        _ => (name.as_str(), ""),
    };
    (2..).map(|n| format!("{stem} ({n}){extension}")).find(|candidate| !taken.contains(&candidate.to_lowercase())).unwrap_or(name.clone())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    fn info(name: &str, item: bool) -> AttachmentInfo {
        AttachmentInfo {
            id: "a".into(),
            name: name.into(),
            content_type: None,
            content_id: None,
            size: 1,
            is_inline: false,
            is_item_attachment: item,
        }
    }

    #[test]
    fn attachment_file_names_stay_inside_the_folder_and_do_not_collide() {
        let mut taken = HashSet::new();
        let mut save = |name: &str, item: bool| {
            let n = file_name_for(&info(name, item), &taken);
            taken.insert(n.to_lowercase());
            n
        };
        assert_eq!(save("../../x.txt", false), "x.txt");
        assert_eq!(save("a/b.pdf", false), "b.pdf");
        assert_eq!(save("a\\c.pdf", false), "c.pdf");
        assert_eq!(save("con:fig", false), "con_fig");
        assert_eq!(save("", false), "Dosya");
        assert_eq!(save("..", false), "Dosya (2)");
        assert_eq!(save(" .gizli ", false), "gizli");
        assert_eq!(save("rapor.pdf", false), "rapor.pdf");
        assert_eq!(save("rapor.pdf", false), "rapor (2).pdf");
        assert_eq!(save("Rapor.pdf", false), "Rapor (3).pdf"); // taken ignoring case, as on a FAT or NTFS drive
        assert_eq!(save("Eski ileti", true), "Eski ileti.eml");
        assert_eq!(save("Kayıt.EML", true), "Kayıt.EML");
        assert_eq!(save("a\u{1}b.txt", false), "a_b.txt");
        for name in taken.iter() {
            assert!(!name.contains('/') && !name.contains('\\') && name != "." && name != "..");
        }
    }
}
