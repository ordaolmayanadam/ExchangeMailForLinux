//! Message bodies for the reading pane (C# `MailFormat`'s HTML side).

/// Whether the body shows the inline picture with this content id ("cid:logo@01"), whatever the case.
pub fn references_content_id(html: &str, content_id: Option<&str>) -> bool {
    let id = content_id.unwrap_or("").trim_matches(['<', '>']);
    !id.is_empty() && html.to_lowercase().contains(&format!("cid:{}", id.to_lowercase()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_body_references_a_picture_by_its_content_id() {
        assert!(references_content_id("<img src=\"CID:logo@01\">", Some("<logo@01>")));
        assert!(!references_content_id("<img src=\"cid:logo@02\">", Some("logo@01")));
        assert!(!references_content_id("<img src=\"cid:logo@01\">", None));
        assert!(!references_content_id("<img>", Some("")));
    }
}
