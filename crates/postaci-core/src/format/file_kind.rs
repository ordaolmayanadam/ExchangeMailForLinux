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
}
