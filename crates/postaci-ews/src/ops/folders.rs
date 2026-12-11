//! Folders: the tree, the well-known ids, counts. The Windows version's `EwsClient.cs` "Folders" region.

use std::collections::HashMap;

use crate::client::{
    distinguished_folder, field, folder_id_el, ok, response_messages, single, ChildExt, EwsClient, WELL_KNOWN_IDS,
};
use crate::error::EwsError;
use crate::model::{FolderCounts, MailFolder, WellKnownFolder};
use crate::ops::turkish_sort_key;
use crate::xml::{m, ns, t, El};

/// The inbox by its well-known name, for asking for its mail before the folder ids are known (at start-up).
pub const INBOX_FOLDER: &str = "inbox";

fn first_folder_id(msg: &El) -> Option<String> {
    msg.get(ns::M, "Folders")?.elements().next()?.get(ns::T, "FolderId")?.attr_value("Id").map(str::to_owned)
}

impl EwsClient {
    /// The mail folder tree under the mailbox root, well-known folders first.
    pub async fn get_folder_tree(&self) -> Result<Vec<MailFolder>, EwsError> {
        // The tree is asked for under the root's well-known name, alongside the ids that tell which folder is which.
        let request = m("FindFolder")
            .attr("Traversal", "Deep")
            .child(
                m("FolderShape").child(t("BaseShape").text("Default")).child(
                    t("AdditionalProperties")
                        .child(field("folder:FolderClass"))
                        .child(field("folder:ParentFolderId"))
                        // PR_ATTR_HIDDEN: system folders that Outlook does not show.
                        .child(t("ExtendedFieldURI").attr("PropertyTag", "0x10F4").attr("PropertyType", "Boolean")),
                ),
            )
            .child(m("ParentFolderIds").child(distinguished_folder("msgfolderroot")));

        let (well_known, tree) = tokio::join!(self.get_well_known_folder_ids(), self.execute(request, false));
        let well_known = well_known?;
        let tree = tree?;
        let root_id = well_known.get("msgfolderroot").ok_or_else(|| EwsError::Malformed("mailbox root not found".into()))?;

        let message = single(&tree)?;
        let mut order: Vec<String> = Vec::new();
        let mut by_id: HashMap<String, MailFolder> = HashMap::new();
        let folders = message.get(ns::M, "RootFolder").and_then(|r| r.get(ns::T, "Folders"));
        for f in folders.into_iter().flat_map(|fs| fs.all(ns::T, "Folder")) {
            if let Some(class) = f.t_str("FolderClass")
                && !class.to_ascii_lowercase().starts_with("ipf.note")
            {
                continue;
            }
            if f.all(ns::T, "ExtendedProperty").any(|p| p.t_str("Value").as_deref() == Some("true")) {
                continue;
            }
            let Some(id) = f.get(ns::T, "FolderId").and_then(|e| e.attr_value("Id")).map(str::to_owned) else {
                continue;
            };
            order.push(id.clone());
            by_id.insert(
                id.clone(),
                MailFolder {
                    id,
                    parent_id: f.get(ns::T, "ParentFolderId").and_then(|e| e.attr_value("Id")).map(str::to_owned),
                    display_name: f.t_str("DisplayName").unwrap_or_default(),
                    total_count: f.t_i32("TotalCount").unwrap_or(0),
                    unread_count: f.t_i32("UnreadCount").unwrap_or(0),
                    well_known: WellKnownFolder::None,
                    children: Vec::new(),
                },
            );
        }

        for (key, kind) in [
            ("inbox", WellKnownFolder::Inbox),
            ("drafts", WellKnownFolder::Drafts),
            ("sentitems", WellKnownFolder::SentItems),
            ("deleteditems", WellKnownFolder::DeletedItems),
            ("junkemail", WellKnownFolder::JunkEmail),
            ("outbox", WellKnownFolder::Outbox),
        ] {
            if let Some(id) = well_known.get(key)
                && let Some(folder) = by_id.get_mut(id)
            {
                folder.well_known = kind;
            }
        }

        // Children of hidden or filtered folders are dropped on purpose.
        fn take_children(parent: &str, order: &[String], by_id: &mut HashMap<String, MailFolder>) -> Vec<MailFolder> {
            let ids: Vec<String> =
                order.iter().filter(|id| by_id.get(*id).is_some_and(|f| f.parent_id.as_deref() == Some(parent))).cloned().collect();
            let mut out = Vec::new();
            for id in ids {
                if let Some(mut f) = by_id.remove(&id) {
                    f.children = take_children(&id, order, by_id);
                    out.push(f);
                }
            }
            sort(&mut out);
            out
        }
        fn rank(w: WellKnownFolder) -> u32 {
            match w {
                WellKnownFolder::None => u32::MAX,
                w => w as u32,
            }
        }
        fn sort(list: &mut [MailFolder]) {
            list.sort_by(|a, b| {
                rank(a.well_known)
                    .cmp(&rank(b.well_known))
                    .then_with(|| turkish_sort_key(&a.display_name).cmp(&turkish_sort_key(&b.display_name)))
            });
        }
        Ok(take_children(root_id, &order, &mut by_id))
    }

    /// Maps distinguished folder names (inbox, sentitems…) to folder ids. Missing folders are skipped.
    pub async fn get_well_known_folder_ids(&self) -> Result<HashMap<String, String>, EwsError> {
        let request = m("GetFolder")
            .child(m("FolderShape").child(t("BaseShape").text("IdOnly")))
            .child(m("FolderIds").children(WELL_KNOWN_IDS.iter().map(|id| distinguished_folder(id))));
        let response = self.execute(request, false).await?;
        let messages: Vec<&El> = response_messages(&response).collect();
        let mut result = HashMap::new();
        for (i, msg) in messages.iter().enumerate().take(WELL_KNOWN_IDS.len()) {
            if msg.attr_value("ResponseClass") == Some("Error") {
                continue;
            }
            if let Some(id) = first_folder_id(msg) {
                result.insert(WELL_KNOWN_IDS[i].to_owned(), id);
            }
        }
        if result.is_empty() {
            ok(messages.first().ok_or_else(|| EwsError::Malformed("no response message".into()))?)?;
        }
        Ok(result)
    }

    /// The id of one distinguished folder ("calendar", "contacts"…), e.g. to tell its changes in notifications.
    pub async fn get_folder_id(&self, distinguished: &str) -> Result<String, EwsError> {
        let request = m("GetFolder")
            .child(m("FolderShape").child(t("BaseShape").text("IdOnly")))
            .child(m("FolderIds").child(distinguished_folder(distinguished)));
        let response = self.execute(request, false).await?;
        first_folder_id(single(&response)?).ok_or_else(|| EwsError::Malformed(format!("no id for the {distinguished} folder")))
    }

    /// Unread and total counts for the given folders.
    pub async fn get_folder_counts(&self, folder_ids: &[String]) -> Result<HashMap<String, FolderCounts>, EwsError> {
        let mut result = HashMap::new();
        if folder_ids.is_empty() {
            return Ok(result);
        }
        let request = m("GetFolder")
            .child(m("FolderShape").child(t("BaseShape").text("Default")))
            .child(m("FolderIds").children(folder_ids.iter().map(|id| folder_id_el(id))));
        let response = self.execute(request, false).await?;
        for msg in response_messages(&response) {
            if msg.attr_value("ResponseClass") == Some("Error") {
                continue;
            }
            let Some(folder) = msg.get(ns::M, "Folders").and_then(|f| f.elements().next()) else { continue };
            let Some(id) = folder.get(ns::T, "FolderId").and_then(|e| e.attr_value("Id")) else { continue };
            result.insert(
                id.to_owned(),
                FolderCounts { unread: folder.t_i32("UnreadCount").unwrap_or(0), total: folder.t_i32("TotalCount").unwrap_or(0) },
            );
        }
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use crate::fake::{ok_body, FakeEwsServer};
    use crate::model::*;
    use crate::ops::testing::WELL_KNOWN_RESPONSE;
    use crate::xml::ns;

    fn folder(id: &str, parent: &str, name: &str, class: Option<&str>, unread: i32, hidden: bool) -> String {
        format!(
            r#"<t:Folder><t:FolderId Id="{id}" ChangeKey="x" /><t:ParentFolderId Id="{parent}" />{}<t:DisplayName>{name}</t:DisplayName><t:TotalCount>10</t:TotalCount><t:ChildFolderCount>0</t:ChildFolderCount><t:UnreadCount>{unread}</t:UnreadCount>{}</t:Folder>"#,
            class.map(|c| format!("<t:FolderClass>{c}</t:FolderClass>")).unwrap_or_default(),
            if hidden { r#"<t:ExtendedProperty><t:ExtendedFieldURI PropertyTag="0x10f4" PropertyType="Boolean" /><t:Value>true</t:Value></t:ExtendedProperty>"# } else { "" }
        )
    }

    #[tokio::test]
    async fn get_folder_tree_builds_hierarchy_and_orders_well_known_folders_first() {
        let note = Some("IPF.Note");
        let server = FakeEwsServer::new();
        server.on("GetFolder", WELL_KNOWN_RESPONSE);
        server.on(
            "FindFolder",
            &ok_body(
                "FindFolder",
                &format!(
                    r#"<m:RootFolder TotalItemsInView="7" IncludesLastItemInRange="true"><t:Folders>{}{}{}{}{}{}{}</t:Folders></m:RootFolder>"#,
                    folder("A", "ROOT", "Arşiv", note, 0, false),
                    folder("SENT", "ROOT", "Gönderilmiş Öğeler", note, 0, false),
                    folder("INBOX", "ROOT", "Gelen Kutusu", note, 3, false),
                    folder("SUB", "INBOX", "Projeler", note, 0, false),
                    folder("HID", "ROOT", "Sync Issues", note, 0, true),
                    folder("HIDCHILD", "HID", "Conflicts", note, 0, false),
                    folder("NOCLASS", "ROOT", "Eski", None, 0, false),
                ),
            ),
        );
        let tree = server.client().get_folder_tree().await.unwrap();
        let names: Vec<&str> = tree.iter().map(|f| f.display_name.as_str()).collect();
        assert_eq!(names, ["Gelen Kutusu", "Gönderilmiş Öğeler", "Arşiv", "Eski"]);
        assert_eq!(tree[0].well_known, WellKnownFolder::Inbox);
        assert_eq!(tree[0].unread_count, 3);
        assert_eq!(tree[0].children.len(), 1);
        assert_eq!(tree[0].children[0].display_name, "Projeler");
        assert_eq!(tree[1].well_known, WellKnownFolder::SentItems);

        let find = server.request("FindFolder");
        assert_eq!(find.attr_value("Traversal"), Some("Deep"));
        let root = find.get(ns::M, "ParentFolderIds").unwrap().get(ns::T, "DistinguishedFolderId").unwrap();
        assert_eq!(root.attr_value("Id"), Some("msgfolderroot"));
    }

    #[tokio::test]
    async fn well_known_ids_skip_missing_folders() {
        let server = FakeEwsServer::new();
        server.on("GetFolder", WELL_KNOWN_RESPONSE);
        let ids = server.client().get_well_known_folder_ids().await.unwrap();
        assert_eq!(ids["inbox"], "INBOX");
        assert!(!ids.contains_key("junkemail"));
    }

    #[tokio::test]
    async fn folder_counts_are_read_per_folder() {
        let server = FakeEwsServer::new();
        server.on(
            "GetFolder",
            concat!(
                "<m:GetFolderResponse><m:ResponseMessages>",
                r#"<m:GetFolderResponseMessage ResponseClass="Success"><m:ResponseCode>NoError</m:ResponseCode><m:Folders><t:Folder><t:FolderId Id="A" /><t:TotalCount>10</t:TotalCount><t:UnreadCount>3</t:UnreadCount></t:Folder></m:Folders></m:GetFolderResponseMessage>"#,
                r#"<m:GetFolderResponseMessage ResponseClass="Success"><m:ResponseCode>NoError</m:ResponseCode><m:Folders><t:Folder><t:FolderId Id="B" /><t:TotalCount>4</t:TotalCount><t:UnreadCount>0</t:UnreadCount></t:Folder></m:Folders></m:GetFolderResponseMessage>"#,
                "</m:ResponseMessages></m:GetFolderResponse>"
            ),
        );
        let counts = server.client().get_folder_counts(&["A".into(), "B".into()]).await.unwrap();
        assert_eq!(counts["A"], FolderCounts { unread: 3, total: 10 });
        assert_eq!(counts["B"], FolderCounts { unread: 0, total: 4 });
        let ids: Vec<_> = server.request("GetFolder").get(ns::M, "FolderIds").unwrap().elements().map(|e| e.attr_value("Id").unwrap().to_owned()).collect();
        assert_eq!(ids, ["A", "B"]);
    }

    #[tokio::test]
    async fn folder_counts_of_nothing_sends_nothing() {
        let server = FakeEwsServer::new();
        assert!(server.client().get_folder_counts(&[]).await.unwrap().is_empty());
        assert!(server.requests().is_empty());
    }

    #[tokio::test]
    async fn folder_id_of_a_distinguished_folder() {
        let server = FakeEwsServer::new();
        server.on("GetFolder", &ok_body("GetFolder", r#"<m:Folders><t:CalendarFolder><t:FolderId Id="CAL" /></t:CalendarFolder></m:Folders>"#));
        assert_eq!(server.client().get_folder_id("calendar").await.unwrap(), "CAL");
    }
}
