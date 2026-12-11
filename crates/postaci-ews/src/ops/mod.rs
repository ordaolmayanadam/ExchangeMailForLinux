//! The EWS operations, one file per area, as `impl EwsClient` blocks.

pub mod autoreply;
pub mod calendar;
pub mod contacts;
pub mod conversations;
pub mod folders;
pub mod items;
pub mod reminders;
pub mod streaming;
pub mod send;

#[cfg(test)]
pub(crate) mod testing {
    /// The Windows tests' `WellKnownResponse`: ids for the well-known folders, junk e-mail missing.
    pub const WELL_KNOWN_RESPONSE: &str = concat!(
        "<m:GetFolderResponse><m:ResponseMessages>",
        r#"<m:GetFolderResponseMessage ResponseClass="Success"><m:ResponseCode>NoError</m:ResponseCode><m:Folders><t:Folder><t:FolderId Id="ROOT" /></t:Folder></m:Folders></m:GetFolderResponseMessage>"#,
        r#"<m:GetFolderResponseMessage ResponseClass="Success"><m:ResponseCode>NoError</m:ResponseCode><m:Folders><t:Folder><t:FolderId Id="INBOX" /></t:Folder></m:Folders></m:GetFolderResponseMessage>"#,
        r#"<m:GetFolderResponseMessage ResponseClass="Success"><m:ResponseCode>NoError</m:ResponseCode><m:Folders><t:Folder><t:FolderId Id="DRAFTS" /></t:Folder></m:Folders></m:GetFolderResponseMessage>"#,
        r#"<m:GetFolderResponseMessage ResponseClass="Success"><m:ResponseCode>NoError</m:ResponseCode><m:Folders><t:Folder><t:FolderId Id="SENT" /></t:Folder></m:Folders></m:GetFolderResponseMessage>"#,
        r#"<m:GetFolderResponseMessage ResponseClass="Success"><m:ResponseCode>NoError</m:ResponseCode><m:Folders><t:Folder><t:FolderId Id="DELETED" /></t:Folder></m:Folders></m:GetFolderResponseMessage>"#,
        r#"<m:GetFolderResponseMessage ResponseClass="Error"><m:MessageText>not found</m:MessageText><m:ResponseCode>ErrorFolderNotFound</m:ResponseCode></m:GetFolderResponseMessage>"#,
        r#"<m:GetFolderResponseMessage ResponseClass="Success"><m:ResponseCode>NoError</m:ResponseCode><m:Folders><t:Folder><t:FolderId Id="OUTBOX" /></t:Folder></m:Folders></m:GetFolderResponseMessage>"#,
        "</m:ResponseMessages></m:GetFolderResponse>"
    );

    pub fn element_names(el: &crate::xml::El) -> Vec<String> {
        el.elements().map(|e| e.name.clone()).collect()
    }
}

/// A sort key that orders names as Turkish does, ignoring case: "Arşiv" < "Çöp" < "Dosyalar", "ı" before "i".
/// The Windows version sorts with the current culture; Postacı's users are Turkish first.
pub(crate) fn turkish_sort_key(s: &str) -> Vec<u32> {
    const ALPHABET: &str = "abcçdefgğhıijklmnoöprsştuüvyz";
    s.chars()
        .flat_map(|c| match c {
            'I' => vec!['ı'],
            'İ' => vec!['i'],
            c => c.to_lowercase().collect(),
        })
        .map(|c| match ALPHABET.chars().position(|a| a == c) {
            Some(p) => 0x60 + p as u32, // letters sort among themselves, after digits and punctuation
            None if (c as u32) < 0x60 => c as u32,
            None => 0x1_0000 + c as u32,
        })
        .collect()
}

#[cfg(test)]
mod sort_tests {
    #[test]
    fn turkish_names_sort_in_alphabet_order_ignoring_case() {
        let mut names = vec!["inci", "Çöp", "ılık", "arşiv", "Dosyalar", "Ilgaz", "İzmir"];
        names.sort_by_key(|n| super::turkish_sort_key(n));
        assert_eq!(names, ["arşiv", "Çöp", "Dosyalar", "Ilgaz", "ılık", "inci", "İzmir"]);
    }
}
