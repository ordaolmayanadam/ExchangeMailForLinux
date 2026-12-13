//! What an attachment is, for its icon (C# `FileKind`, `FileKinds`).

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileKind {
    Other,
    Excel,
    Word,
    PowerPoint,
    Pdf,
    Image,
    Archive,
    /// An attached message, contact or appointment.
    Item,
}

/// The kind from the file name's extension, whatever its case.
pub fn kind_of(name: &str, is_item: bool) -> FileKind {
    if is_item {
        return FileKind::Item;
    }
    let file = name.rsplit(['/', '\\']).next().unwrap_or(name);
    let extension = file.rfind('.').map_or(String::new(), |i| file[i..].to_lowercase());
    match extension.as_str() {
        ".xlsx" | ".xls" | ".xlsm" | ".xlsb" | ".csv" => FileKind::Excel,
        ".docx" | ".doc" | ".docm" | ".rtf" => FileKind::Word,
        ".pptx" | ".ppt" | ".pptm" | ".ppsx" => FileKind::PowerPoint,
        ".pdf" => FileKind::Pdf,
        ".png" | ".jpg" | ".jpeg" | ".gif" | ".bmp" | ".webp" | ".heic" => FileKind::Image,
        ".zip" | ".7z" | ".rar" => FileKind::Archive,
        _ => FileKind::Other,
    }
}

/// The small colored tag's letters ("X", "PDF"), or none for kinds shown as a plain icon.
pub fn tag(kind: FileKind) -> Option<&'static str> {
    match kind {
        FileKind::Excel => Some("X"),
        FileKind::Word => Some("W"),
        FileKind::PowerPoint => Some("P"),
        FileKind::Pdf => Some("PDF"),
        _ => None,
    }
}

/// The tags' colors (C# `FileExcelBrush` … `FileTagTextBrush`, the same in both themes): the Office apps' own, so
/// they come with the file kinds rather than with a color set.
const TAG_COLORS: [(&str, &str); 5] = [
    ("excel", "#107C41"),
    ("word", "#185ABD"),
    ("powerpoint", "#C43E1C"),
    ("pdf", "#C42B1C"),
    ("tag-text", "#FFFFFF"),
];

/// The tags' colors as CSS variables (`--file-excel` …), for the window's root.
pub fn css_variables() -> String {
    TAG_COLORS.iter().map(|(key, color)| format!("--file-{key}: {color};")).collect::<Vec<_>>().join(" ")
}

/// The kind's name in the page's classes (`file-icon excel`).
pub fn css_class(kind: FileKind) -> &'static str {
    match kind {
        FileKind::Other => "other",
        FileKind::Excel => "excel",
        FileKind::Word => "word",
        FileKind::PowerPoint => "powerpoint",
        FileKind::Pdf => "pdf",
        FileKind::Image => "image",
        FileKind::Archive => "archive",
        FileKind::Item => "item",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_get_a_colored_tag_only_for_office_and_pdf() {
        for (name, kind, t) in [
            ("Rapor.XLSX", FileKind::Excel, Some("X")),
            ("teklif.docx", FileKind::Word, Some("W")),
            ("sunum.pptx", FileKind::PowerPoint, Some("P")),
            ("sozlesme.pdf", FileKind::Pdf, Some("PDF")),
            ("foto.jpg", FileKind::Image, None),
            ("arsiv.zip", FileKind::Archive, None),
            ("notlar", FileKind::Other, None),
            ("klasor.d/notlar", FileKind::Other, None),
            ("nokta.", FileKind::Other, None),
        ] {
            assert_eq!(kind_of(name, false), kind, "{name}");
            assert_eq!(tag(kind), t, "{name}");
        }
    }

    #[test]
    fn an_attached_message_is_an_item_whatever_its_name() {
        assert_eq!(kind_of("Toplanti.pdf", true), FileKind::Item);
    }

    #[test]
    fn file_tags_take_the_office_colors() {
        let css = css_variables();
        assert!(css.contains("--file-excel: #107C41;"));
        assert!(css.contains("--file-word: #185ABD;"));
        assert!(css.contains("--file-powerpoint: #C43E1C;"));
        assert!(css.contains("--file-pdf: #C42B1C;"));
        assert!(css.contains("--file-tag-text: #FFFFFF;"));
        assert_eq!(css_class(FileKind::Excel), "excel");
        assert_eq!(css_class(FileKind::Item), "item");
    }
}
