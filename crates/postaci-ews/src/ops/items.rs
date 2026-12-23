//! Messages: the list, one message, read state, delete, move, attachments, name resolution. The Windows version's
//! `EwsClient.cs` "Items" and "Attachments" regions, `ResolveNamesAsync` and `GetItemSummariesAsync`.

use base64::Engine;

use crate::client::{
    distinguished_folder, field, folder_id_el, folder_ref, is_gone, item_id_el, ok, ok_unless_gone, parse_importance,
    parse_item_id, parse_mailbox, parse_mailbox_list, response_messages, single, ChildExt, EwsClient,
};
use crate::error::EwsError;
use crate::model::{
    AttachmentContent, AttachmentInfo, DeleteMode, ItemId, MailDetail, MailPage, MailSummary, MailboxAddress, Time,
};
use crate::xml::{m, ns, t, El};

/// The fields [`parse_summary`] reads.
pub(crate) fn summary_fields() -> Vec<El> {
    [
        "item:Subject",
        "message:From",
        "item:DisplayTo",
        "item:DateTimeReceived",
        "message:IsRead",
        "item:HasAttachments",
        "item:Importance",
        "item:Preview",
        "item:ItemClass",
    ]
    .iter()
    .map(|f| field(f))
    .collect()
}

fn min_time() -> Time {
    chrono::DateTime::<chrono::Utc>::MIN_UTC.fixed_offset()
}

pub(crate) fn parse_summary(item: &El) -> Result<MailSummary, EwsError> {
    Ok(MailSummary {
        item_id: parse_item_id(item.get(ns::T, "ItemId"))?,
        subject: item.t_str("Subject").unwrap_or_default(),
        from: parse_mailbox(item.get(ns::T, "From").and_then(|f| f.get(ns::T, "Mailbox"))),
        display_to: item.t_str("DisplayTo").unwrap_or_default(),
        received: item.t_time("DateTimeReceived").unwrap_or_else(min_time),
        is_read: item.t_bool("IsRead").unwrap_or(true),
        has_attachments: item.t_bool("HasAttachments").unwrap_or(false),
        importance: parse_importance(item.get(ns::T, "Importance")),
        preview: item.t_str("Preview").unwrap_or_default().trim().to_owned(),
        item_class: item.t_str("ItemClass").unwrap_or_else(|| "IPM.Note".into()),
    })
}

/// The attachments of a message or calendar item (GetItem with item:Attachments).
pub(crate) fn parse_attachments(item: &El) -> Vec<AttachmentInfo> {
    item.get(ns::T, "Attachments")
        .map(|a| {
            a.elements()
                .filter_map(|a| {
                    Some(AttachmentInfo {
                        id: a.get(ns::T, "AttachmentId")?.attr_value("Id")?.to_owned(),
                        name: a.t_str("Name").unwrap_or_else(|| "ek".into()),
                        content_type: a.t_str("ContentType"),
                        content_id: a.t_str("ContentId"),
                        size: a.t_i64("Size").unwrap_or(0),
                        is_inline: a.t_bool("IsInline").unwrap_or(false),
                        is_item_attachment: a.is(ns::T, "ItemAttachment"),
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Replaces characters no file system allows (and control characters) with `_`; "ek" when nothing is left.
pub(crate) fn safe_file_name(name: &str) -> String {
    let cleaned: String =
        name.chars().map(|c| if (c as u32) < 0x20 || "\\/:*?\"<>|".contains(c) { '_' } else { c }).collect();
    let cleaned = cleaned.trim();
    if cleaned.is_empty() { "ek".to_owned() } else { cleaned.to_owned() }
}

fn first_item(msg: &El) -> Option<&El> {
    msg.get(ns::M, "Items")?.elements().next()
}

fn without_change_key(id: &ItemId) -> ItemId {
    ItemId { id: id.id.clone(), change_key: None }
}

fn delete_type(mode: DeleteMode) -> &'static str {
    match mode {
        DeleteMode::MoveToDeletedItems => "MoveToDeletedItems",
        DeleteMode::SoftDelete => "SoftDelete",
        DeleteMode::HardDelete => "HardDelete",
    }
}

impl EwsClient {
    /// Lists messages newest first. `query` is an AQS string (e.g. "from:ali rapor").
    pub async fn find_items(&self, folder_id: &str, offset: i32, page_size: i32, query: Option<&str>) -> Result<MailPage, EwsError> {
        let query = query.map(str::trim).filter(|q| !q.is_empty());
        let request = m("FindItem")
            .attr("Traversal", "Shallow")
            .child(m("ItemShape").child(t("BaseShape").text("IdOnly")).child(t("AdditionalProperties").children(summary_fields())))
            .child(
                m("IndexedPageItemView")
                    .attr("MaxEntriesReturned", page_size.to_string())
                    .attr("Offset", offset.to_string())
                    .attr("BasePoint", "Beginning"),
            )
            .child(m("SortOrder").child(t("FieldOrder").attr("Order", "Descending").child(field("item:DateTimeReceived"))))
            .child(m("ParentFolderIds").child(folder_ref(folder_id)))
            .opt(query.map(|q| m("QueryString").text(q)));
        let response = self.execute(request, false).await?;
        let root = single(&response)?.get(ns::M, "RootFolder").ok_or_else(|| EwsError::Malformed("root folder missing".into()))?;
        let items = root
            .get(ns::T, "Items")
            .map(|i| i.elements().map(parse_summary).collect::<Result<Vec<_>, _>>())
            .transpose()?
            .unwrap_or_default();
        let count = items.len() as i32;
        Ok(MailPage {
            total_count: root.attr_value("TotalItemsInView").and_then(|v| v.parse().ok()).unwrap_or(count),
            next_offset: root.attr_value("IndexedPagingOffset").and_then(|v| v.parse().ok()).unwrap_or(offset + count),
            is_last_page: root.attr_value("IncludesLastItemInRange").and_then(crate::client::parse_bool).unwrap_or(true),
            items,
        })
    }

    pub async fn get_item(&self, id: &ItemId) -> Result<MailDetail, EwsError> {
        let fields = [
            "item:Subject",
            "item:Body",
            "item:Attachments",
            "item:DateTimeSent",
            "item:DateTimeReceived",
            "item:Importance",
            "message:From",
            "message:ToRecipients",
            "message:CcRecipients",
            "message:BccRecipients",
            "message:IsRead",
            "item:ItemClass",
        ];
        let request = m("GetItem")
            .child(
                m("ItemShape")
                    .child(t("BaseShape").text("IdOnly"))
                    .child(t("BodyType").text("HTML"))
                    .child(t("FilterHtmlContent").text("true"))
                    .child(t("AdditionalProperties").children(fields.iter().map(|f| field(f)))),
            )
            .child(m("ItemIds").child(item_id_el(id, "ItemId")));
        let response = self.execute(request, false).await?;
        let item = first_item(single(&response)?).ok_or_else(|| EwsError::Server {
            code: Some("ErrorItemNotFound".into()),
            message: "message not found".into(),
        })?;
        let body = item.get(ns::T, "Body");
        Ok(MailDetail {
            item_id: parse_item_id(item.get(ns::T, "ItemId"))?,
            subject: item.t_str("Subject").unwrap_or_default(),
            from: parse_mailbox(item.get(ns::T, "From").and_then(|f| f.get(ns::T, "Mailbox"))),
            to: parse_mailbox_list(item.get(ns::T, "ToRecipients")),
            cc: parse_mailbox_list(item.get(ns::T, "CcRecipients")),
            bcc: parse_mailbox_list(item.get(ns::T, "BccRecipients")),
            sent: item.t_time("DateTimeSent"),
            received: item.t_time("DateTimeReceived"),
            body: body.map(El::value).unwrap_or_default(),
            is_html: !body.and_then(|b| b.attr_value("BodyType")).is_some_and(|v| v.eq_ignore_ascii_case("Text")),
            is_read: item.t_bool("IsRead").unwrap_or(true),
            importance: parse_importance(item.get(ns::T, "Importance")),
            attachments: parse_attachments(item),
            item_class: item.t_str("ItemClass"),
        })
    }

    /// Summaries of the given items, in request order; items deleted meanwhile are left out.
    pub async fn get_item_summaries(&self, ids: &[ItemId]) -> Result<Vec<MailSummary>, EwsError> {
        let mut result = Vec::new();
        for chunk in ids.chunks(200) {
            let request = m("GetItem")
                .child(m("ItemShape").child(t("BaseShape").text("IdOnly")).child(t("AdditionalProperties").children(summary_fields())))
                .child(m("ItemIds").children(chunk.iter().map(|id| item_id_el(&without_change_key(id), "ItemId"))));
            let response = self.execute(request, false).await?;
            for msg in response_messages(&response) {
                if msg.attr_value("ResponseClass") == Some("Error") {
                    continue; // deleted meanwhile
                }
                if let Some(item) = first_item(msg) {
                    result.push(parse_summary(item)?);
                }
            }
        }
        Ok(result)
    }

    /// Marks items read or unread and returns their new ids in request order (change keys change on every update).
    /// An item that no longer exists here is skipped and keeps its old id.
    pub async fn set_read_state(&self, ids: &[ItemId], is_read: bool) -> Result<Vec<ItemId>, EwsError> {
        // Exchange requires a change key unless ConflictResolution is AlwaysOverwrite; the read flag never conflicts.
        let request = m("UpdateItem")
            .attr("MessageDisposition", "SaveOnly")
            .attr("ConflictResolution", "AlwaysOverwrite")
            .attr("SuppressReadReceipts", "true")
            .child(m("ItemChanges").children(ids.iter().map(|id| {
                t("ItemChange").child(item_id_el(&without_change_key(id), "ItemId")).child(
                    t("Updates").child(
                        t("SetItemField")
                            .child(field("message:IsRead"))
                            .child(t("Message").child(t("IsRead").text(if is_read { "true" } else { "false" }))),
                    ),
                )
            })));
        let response = self.execute(request, false).await?;
        response_messages(&response)
            .enumerate()
            .map(|(i, msg)| {
                if is_gone(msg) && i < ids.len() {
                    Ok(ids[i].clone())
                } else {
                    parse_item_id(first_item(ok(msg)?).and_then(|it| it.get(ns::T, "ItemId")))
                }
            })
            .collect()
    }

    /// Deletes items; ones that are already gone (deleted or moved in another client) are not an error.
    pub async fn delete_items(&self, ids: &[ItemId], mode: DeleteMode) -> Result<(), EwsError> {
        let request = m("DeleteItem")
            .attr("DeleteType", delete_type(mode))
            .child(m("ItemIds").children(ids.iter().map(|id| item_id_el(&without_change_key(id), "ItemId"))));
        let response = self.execute(request, false).await?;
        response_messages(&response).try_for_each(ok_unless_gone)
    }

    /// Moves items; ones that already left their folder are not an error. Returns the ids the items have in the
    /// target folder (a move gives an item a new id), in request order: `None` for an item that was gone, or when
    /// the server does not say.
    pub async fn move_items(&self, ids: &[ItemId], target_folder_id: &str) -> Result<Vec<Option<ItemId>>, EwsError> {
        self.move_items_el(ids, folder_id_el(target_folder_id)).await
    }

    /// [`move_items`](Self::move_items) to a distinguished folder ("deleteditems", "contacts", "calendar"): a contact
    /// or an event deleted so that it can be put back.
    pub async fn move_items_to(&self, ids: &[ItemId], distinguished: &str) -> Result<Vec<Option<ItemId>>, EwsError> {
        self.move_items_el(ids, distinguished_folder(distinguished)).await
    }

    async fn move_items_el(&self, ids: &[ItemId], target: El) -> Result<Vec<Option<ItemId>>, EwsError> {
        let request = m("MoveItem")
            .child(m("ToFolderId").child(target))
            .child(m("ItemIds").children(ids.iter().map(|id| item_id_el(&without_change_key(id), "ItemId"))));
        let response = self.execute(request, false).await?;
        let mut moved = Vec::new();
        for msg in response_messages(&response) {
            ok_unless_gone(msg)?;
            moved.push(first_item(msg).and_then(|it| it.get(ns::T, "ItemId")).and_then(|id| {
                Some(ItemId::new(id.attr_value("Id")?, id.attr_value("ChangeKey").map(str::to_owned)))
            }));
        }
        Ok(moved)
    }

    /// Marks every item in a folder read, without sending read receipts (one request, however many items).
    pub async fn mark_all_read(&self, folder_id: &str) -> Result<(), EwsError> {
        let request = m("MarkAllItemsAsRead")
            .child(m("ReadFlag").text("true"))
            .child(m("SuppressReadReceipts").text("true"))
            .child(m("FolderIds").child(folder_id_el(folder_id)));
        single(&self.execute(request, false).await?).map(|_| ())
    }

    /// Empties a folder in one request, however many items. Moved to Deleted Items, only its own items go; deleted
    /// (to the mailbox's recoverable items, or for good), its subfolders go too, as with Outlook's Empty Folder.
    pub async fn empty_folder(&self, folder_id: &str, mode: DeleteMode) -> Result<(), EwsError> {
        let request = m("EmptyFolder")
            .attr("DeleteType", delete_type(mode))
            .attr("DeleteSubFolders", if mode == DeleteMode::MoveToDeletedItems { "false" } else { "true" })
            .child(m("FolderIds").child(folder_id_el(folder_id)));
        single(&self.execute(request, false).await?).map(|_| ())
    }

    /// Downloads an attachment. Item attachments (attached e-mails) come back as .eml MIME content.
    pub async fn get_attachment(&self, attachment: &AttachmentInfo) -> Result<AttachmentContent, EwsError> {
        let request = m("GetAttachment")
            .opt(attachment.is_item_attachment.then(|| m("AttachmentShape").child(t("IncludeMimeContent").text("true"))))
            .child(m("AttachmentIds").child(t("AttachmentId").attr("Id", attachment.id.clone())));
        let response = self.execute(request, false).await?;
        let el = single(&response)?.get(ns::M, "Attachments").and_then(|a| a.elements().next()).ok_or_else(|| {
            EwsError::Server { code: Some("ErrorAttachmentNotFound".into()), message: "attachment not found".into() }
        })?;
        let b64 = |s: &str| {
            let clean: String = s.chars().filter(|c| !c.is_whitespace()).collect();
            base64::engine::general_purpose::STANDARD.decode(clean).map_err(|_| EwsError::Malformed("attachment content".into()))
        };
        if el.is(ns::T, "ItemAttachment") {
            let mime = el
                .elements()
                .find_map(|e| e.get(ns::T, "MimeContent"))
                .map(El::value)
                .ok_or_else(|| EwsError::Malformed("attached message has no MIME content".into()))?;
            let name = el.t_str("Name").unwrap_or_else(|| "ileti".into());
            return Ok(AttachmentContent {
                file_name: safe_file_name(&name) + ".eml",
                content_type: Some("message/rfc822".into()),
                content: b64(&mime)?,
            });
        }
        Ok(AttachmentContent {
            file_name: safe_file_name(&el.t_str("Name").unwrap_or_else(|| attachment.name.clone())),
            content_type: el.t_str("ContentType").or_else(|| attachment.content_type.clone()),
            content: b64(&el.t_str("Content").unwrap_or_default())?,
        })
    }

    /// Searches the address list and contacts for recipients matching `text`.
    pub async fn resolve_names(&self, text: &str) -> Result<Vec<MailboxAddress>, EwsError> {
        let text = text.trim();
        if text.is_empty() {
            return Ok(Vec::new());
        }
        let request = m("ResolveNames")
            .attr("ReturnFullContactData", "false")
            .attr("SearchScope", "ActiveDirectoryContacts")
            .child(m("UnresolvedEntry").text(text));
        let response = self.execute(request, false).await?;
        let Some(msg) = response_messages(&response).next() else { return Ok(Vec::new()) };
        if msg.child_value(ns::M, "ResponseCode").as_deref() == Some("ErrorNameResolutionNoResults") {
            return Ok(Vec::new());
        }
        ok(msg)?;
        Ok(msg
            .get(ns::M, "ResolutionSet")
            .map(|set| {
                set.all(ns::T, "Resolution")
                    .filter_map(|r| parse_mailbox(r.get(ns::T, "Mailbox")))
                    .filter(|m| m.address.contains('@'))
                    .collect()
            })
            .unwrap_or_default())
    }
}

#[cfg(test)]
mod tests {
    use crate::fake::{ok_body, FakeEwsServer};
    use crate::model::*;
    use crate::ops::testing::element_names;
    use crate::xml::ns;
    use chrono::DateTime;

    fn id(i: &str, ck: Option<&str>) -> ItemId {
        ItemId::new(i, ck.map(str::to_owned))
    }

    #[tokio::test]
    async fn find_items_parses_summaries_and_paging_and_puts_query_after_parent_folder() {
        let server = FakeEwsServer::new();
        server.on(
            "FindItem",
            &ok_body(
                "FindItem",
                r#"
            <m:RootFolder IndexedPagingOffset="2" TotalItemsInView="120" IncludesLastItemInRange="false"><t:Items>
              <t:Message>
                <t:ItemId Id="I1" ChangeKey="C1" /><t:ItemClass>IPM.Note</t:ItemClass><t:Subject>Rapor</t:Subject>
                <t:DateTimeReceived>2026-10-20T08:30:00Z</t:DateTimeReceived><t:HasAttachments>true</t:HasAttachments>
                <t:Importance>High</t:Importance><t:DisplayTo>Ayşe Kaya</t:DisplayTo><t:Preview>Merhaba,
            ekte</t:Preview>
                <t:IsRead>false</t:IsRead>
                <t:From><t:Mailbox><t:Name>Ali Veli</t:Name><t:EmailAddress>ali@sirket.com</t:EmailAddress></t:Mailbox></t:From>
              </t:Message>
              <t:MeetingRequest><t:ItemId Id="I2" ChangeKey="C2" /><t:ItemClass>IPM.Schedule.Meeting.Request</t:ItemClass><t:Subject>Toplantı</t:Subject>
                <t:DateTimeReceived>2026-10-19T08:30:00Z</t:DateTimeReceived><t:IsRead>true</t:IsRead></t:MeetingRequest>
            </t:Items></m:RootFolder>"#,
            ),
        );
        let page = server.client().find_items("INBOX", 0, 2, Some("from:ali")).await.unwrap();
        assert_eq!(page.items.len(), 2);
        assert_eq!(page.total_count, 120);
        assert_eq!(page.next_offset, 2);
        assert!(!page.is_last_page);
        let first = &page.items[0];
        assert_eq!(first.item_id, id("I1", Some("C1")));
        assert_eq!(first.from.as_ref().unwrap().name.as_deref(), Some("Ali Veli"));
        assert!(!first.is_read);
        assert!(first.has_attachments);
        assert_eq!(first.importance, Importance::High);
        assert_eq!(first.received, DateTime::parse_from_rfc3339("2026-10-20T08:30:00Z").unwrap());
        assert_eq!(page.items[1].item_class, "IPM.Schedule.Meeting.Request");

        let req = server.request("FindItem");
        assert_eq!(element_names(&req), ["ItemShape", "IndexedPageItemView", "SortOrder", "ParentFolderIds", "QueryString"]);
        assert_eq!(req.get(ns::M, "QueryString").unwrap().value(), "from:ali");
    }

    #[tokio::test]
    async fn get_item_parses_recipients_body_and_attachments() {
        let server = FakeEwsServer::new();
        server.on(
            "GetItem",
            &ok_body(
                "GetItem",
                r#"
            <m:Items><t:Message>
              <t:ItemId Id="I1" ChangeKey="C9" /><t:Subject>Teklif</t:Subject>
              <t:Body BodyType="HTML">&lt;p&gt;Merhaba &lt;img src="cid:logo@01"&gt;&lt;/p&gt;</t:Body>
              <t:Attachments>
                <t:FileAttachment><t:AttachmentId Id="A1" /><t:Name>teklif.pdf</t:Name><t:ContentType>application/pdf</t:ContentType><t:Size>2048</t:Size><t:IsInline>false</t:IsInline></t:FileAttachment>
                <t:FileAttachment><t:AttachmentId Id="A2" /><t:Name>logo.png</t:Name><t:ContentType>image/png</t:ContentType><t:ContentId>logo@01</t:ContentId><t:Size>100</t:Size><t:IsInline>true</t:IsInline></t:FileAttachment>
                <t:ItemAttachment><t:AttachmentId Id="A3" /><t:Name>Eski ileti</t:Name></t:ItemAttachment>
              </t:Attachments>
              <t:DateTimeSent>2026-10-20T08:29:00Z</t:DateTimeSent><t:DateTimeReceived>2026-10-20T08:30:00Z</t:DateTimeReceived>
              <t:Importance>Normal</t:Importance>
              <t:ToRecipients><t:Mailbox><t:Name>Ben</t:Name><t:EmailAddress>ben@sirket.com</t:EmailAddress></t:Mailbox></t:ToRecipients>
              <t:CcRecipients><t:Mailbox><t:EmailAddress>cc@sirket.com</t:EmailAddress></t:Mailbox></t:CcRecipients>
              <t:IsRead>true</t:IsRead>
              <t:From><t:Mailbox><t:Name>Ali</t:Name><t:EmailAddress>ali@sirket.com</t:EmailAddress></t:Mailbox></t:From>
            </t:Message></m:Items>"#,
            ),
        );
        let d = server.client().get_item(&id("I1", Some("C1"))).await.unwrap();
        assert!(d.is_html);
        assert!(d.body.contains("cid:logo@01"));
        assert_eq!(d.to.len(), 1);
        assert_eq!(d.to[0].address, "ben@sirket.com");
        assert_eq!(d.cc.len(), 1);
        assert_eq!(d.cc[0].display(), "cc@sirket.com");
        assert_eq!(d.attachments.len(), 3);
        assert!(d.attachments[1].is_inline);
        assert!(d.attachments[2].is_item_attachment);
        let shape = server.request("GetItem").get(ns::M, "ItemShape").unwrap().clone();
        assert_eq!(element_names(&shape), ["BaseShape", "BodyType", "FilterHtmlContent", "AdditionalProperties"]);
    }

    #[tokio::test]
    async fn resolve_names_without_results_returns_empty() {
        let server = FakeEwsServer::new();
        server.on(
            "ResolveNames",
            r#"<m:ResolveNamesResponse><m:ResponseMessages><m:ResolveNamesResponseMessage ResponseClass="Error">
              <m:MessageText>No results were found.</m:MessageText><m:ResponseCode>ErrorNameResolutionNoResults</m:ResponseCode>
            </m:ResolveNamesResponseMessage></m:ResponseMessages></m:ResolveNamesResponse>"#,
        );
        assert!(server.client().resolve_names("zzz").await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn resolve_names_returns_multiple_matches_from_warning() {
        let server = FakeEwsServer::new();
        server.on(
            "ResolveNames",
            r#"<m:ResolveNamesResponse><m:ResponseMessages><m:ResolveNamesResponseMessage ResponseClass="Warning">
              <m:MessageText>Multiple results were found.</m:MessageText><m:ResponseCode>ErrorNameResolutionMultipleResults</m:ResponseCode>
              <m:ResolutionSet TotalItemsInView="2" IncludesLastItemInRange="true">
                <t:Resolution><t:Mailbox><t:Name>Ali Veli</t:Name><t:EmailAddress>ali@sirket.com</t:EmailAddress><t:RoutingType>SMTP</t:RoutingType></t:Mailbox></t:Resolution>
                <t:Resolution><t:Mailbox><t:Name>Ali Can</t:Name><t:EmailAddress>alican@sirket.com</t:EmailAddress><t:RoutingType>SMTP</t:RoutingType></t:Mailbox></t:Resolution>
              </m:ResolutionSet>
            </m:ResolveNamesResponseMessage></m:ResponseMessages></m:ResolveNamesResponse>"#,
        );
        let r = server.client().resolve_names("ali").await.unwrap();
        let addrs: Vec<_> = r.iter().map(|m| m.address.as_str()).collect();
        assert_eq!(addrs, ["ali@sirket.com", "alican@sirket.com"]);
    }

    #[tokio::test]
    async fn resolve_names_of_blank_sends_nothing() {
        let server = FakeEwsServer::new();
        assert!(server.client().resolve_names("  ").await.unwrap().is_empty());
        assert!(server.requests().is_empty());
    }

    #[tokio::test]
    async fn get_attachment_returns_item_attachment_as_eml() {
        let server = FakeEwsServer::new();
        server.on(
            "GetAttachment",
            &ok_body(
                "GetAttachment",
                r#"<m:Attachments><t:ItemAttachment><t:AttachmentId Id="A3" /><t:Name>Eski: ileti?</t:Name>
              <t:Message><t:MimeContent CharacterSet="UTF-8">U3ViamVjdDogeA==</t:MimeContent></t:Message></t:ItemAttachment></m:Attachments>"#,
            ),
        );
        let a = AttachmentInfo {
            id: "A3".into(),
            name: "Eski: ileti?".into(),
            content_type: None,
            content_id: None,
            size: 0,
            is_inline: false,
            is_item_attachment: true,
        };
        let c = server.client().get_attachment(&a).await.unwrap();
        assert_eq!(c.file_name, "Eski_ ileti_.eml");
        assert_eq!(String::from_utf8(c.content).unwrap(), "Subject: x");
        assert!(server.request("GetAttachment").get(ns::M, "AttachmentShape").is_some());
    }

    #[tokio::test]
    async fn set_read_state_overwrites_without_change_key_and_suppresses_read_receipts() {
        let server = FakeEwsServer::new();
        server.on("UpdateItem", &ok_body("UpdateItem", r#"<m:Items><t:Message><t:ItemId Id="I1" ChangeKey="NEW" /></t:Message></m:Items>"#));
        let ids = server.client().set_read_state(&[id("I1", Some("OLD"))], true).await.unwrap();
        let req = server.request("UpdateItem");
        assert_eq!(req.attr_value("ConflictResolution"), Some("AlwaysOverwrite"));
        assert_eq!(req.attr_value("SuppressReadReceipts"), Some("true"));
        let is_read: Vec<_> = req.descendants().into_iter().filter(|e| e.is(ns::T, "IsRead")).collect();
        assert_eq!(is_read.len(), 1);
        assert_eq!(is_read[0].value(), "true");
        assert_eq!(ids, vec![id("I1", Some("NEW"))]);
    }

    #[tokio::test]
    async fn mail_requests_do_not_send_time_zone_header() {
        let server = FakeEwsServer::new();
        server.on("DeleteItem", &ok_body("DeleteItem", ""));
        let client = server.client();
        client.set_time_zone_id(Some("Turkey Standard Time".into()));
        client.delete_items(&[id("X", None)], DeleteMode::MoveToDeletedItems).await.unwrap();
        let h = server.headers()[0].clone().unwrap();
        assert!(h.descendants().iter().all(|e| !e.is(ns::T, "TimeZoneContext")));
    }

    #[tokio::test]
    async fn moving_to_a_distinguished_folder_names_it_and_returns_the_new_id() {
        let server = FakeEwsServer::new();
        server.on(
            "MoveItem",
            r#"<m:MoveItemResponse><m:ResponseMessages><m:MoveItemResponseMessage ResponseClass="Success"><m:ResponseCode>NoError</m:ResponseCode><m:Items><t:Contact><t:ItemId Id="NEW" ChangeKey="CK" /></t:Contact></m:Items></m:MoveItemResponseMessage></m:ResponseMessages></m:MoveItemResponse>"#,
        );
        let moved = server.client().move_items_to(&[id("OLD", Some("x"))], "deleteditems").await.unwrap();
        assert_eq!(moved, vec![Some(id("NEW", Some("CK")))]);
        let req = server.request("MoveItem");
        let to = req.descendants().into_iter().find(|e| e.local() == "ToFolderId").unwrap();
        let target: Vec<_> = to.elements().collect();
        assert_eq!(target.len(), 1);
        assert_eq!(target[0].local(), "DistinguishedFolderId");
        assert_eq!(target[0].attr_value("Id"), Some("deleteditems"));
    }

    #[tokio::test]
    async fn marking_a_folder_read_asks_once_without_read_receipts() {
        let server = FakeEwsServer::new();
        server.on("MarkAllItemsAsRead", &ok_body("MarkAllItemsAsRead", ""));
        server.on("EmptyFolder", &ok_body("EmptyFolder", ""));
        let client = server.client();
        client.mark_all_read("F1").await.unwrap();
        client.empty_folder("F2", DeleteMode::SoftDelete).await.unwrap();
        let mark = server.request("MarkAllItemsAsRead");
        assert_eq!(mark.child_value(ns::M, "ReadFlag").as_deref(), Some("true"));
        assert_eq!(mark.child_value(ns::M, "SuppressReadReceipts").as_deref(), Some("true"));
        assert_eq!(mark.get(ns::M, "FolderIds").unwrap().get(ns::T, "FolderId").unwrap().attr_value("Id"), Some("F1"));
        let empty = server.request("EmptyFolder");
        assert_eq!(empty.attr_value("DeleteType"), Some("SoftDelete"));
        assert_eq!(empty.attr_value("DeleteSubFolders"), Some("true"));
        assert_eq!(empty.get(ns::M, "FolderIds").unwrap().get(ns::T, "FolderId").unwrap().attr_value("Id"), Some("F2"));
    }

    #[tokio::test]
    async fn empty_folder_deletes_subfolders_too_unless_it_moves() {
        for (mode, sent) in [(DeleteMode::SoftDelete, ("SoftDelete", "true")), (DeleteMode::MoveToDeletedItems, ("MoveToDeletedItems", "false"))] {
            let server = FakeEwsServer::new();
            server.on("EmptyFolder", &ok_body("EmptyFolder", ""));
            server.client().empty_folder("F", mode).await.unwrap();
            let e = server.request("EmptyFolder");
            assert_eq!((e.attr_value("DeleteType"), e.attr_value("DeleteSubFolders")), (Some(sent.0), Some(sent.1)));
        }
    }

    fn summary_msg(i: &str) -> String {
        format!(
            r#"<m:GetItemResponseMessage ResponseClass="Success"><m:ResponseCode>NoError</m:ResponseCode><m:Items><t:Message><t:ItemId Id="{i}" ChangeKey="c" /><t:Subject>S{i}</t:Subject><t:DateTimeReceived>2026-10-20T08:30:00Z</t:DateTimeReceived></t:Message></m:Items></m:GetItemResponseMessage>"#
        )
    }

    #[tokio::test]
    async fn item_summaries_keep_request_order_and_skip_gone_items() {
        let server = FakeEwsServer::new();
        server.on(
            "GetItem",
            &format!(
                "<m:GetItemResponse><m:ResponseMessages>{}{}{}</m:ResponseMessages></m:GetItemResponse>",
                summary_msg("1"),
                r#"<m:GetItemResponseMessage ResponseClass="Error"><m:MessageText>gone</m:MessageText><m:ResponseCode>ErrorItemNotFound</m:ResponseCode></m:GetItemResponseMessage>"#,
                summary_msg("3")
            ),
        );
        let s = server.client().get_item_summaries(&[id("1", None), id("2", None), id("3", None)]).await.unwrap();
        let subjects: Vec<_> = s.iter().map(|m| m.subject.as_str()).collect();
        assert_eq!(subjects, ["S1", "S3"]);
        assert!(s[0].is_read, "IsRead missing reads as true, as in Windows");
        assert_eq!(s[0].item_class, "IPM.Note");
    }

    #[tokio::test]
    async fn item_summaries_ask_in_chunks_of_200() {
        let server = FakeEwsServer::new();
        server.on("GetItem", "<m:GetItemResponse><m:ResponseMessages></m:ResponseMessages></m:GetItemResponse>");
        server.on("GetItem", "<m:GetItemResponse><m:ResponseMessages></m:ResponseMessages></m:GetItemResponse>");
        let ids: Vec<ItemId> = (0..201).map(|i| id(&i.to_string(), Some("ck"))).collect();
        server.client().get_item_summaries(&ids).await.unwrap();
        let reqs = server.requests();
        assert_eq!(reqs.len(), 2);
        assert_eq!(reqs[0].get(ns::M, "ItemIds").unwrap().elements().count(), 200);
        assert!(reqs[0].get(ns::M, "ItemIds").unwrap().elements().all(|e| e.attr_value("ChangeKey").is_none()));
    }

    #[tokio::test]
    async fn move_returns_none_for_gone_items() {
        let server = FakeEwsServer::new();
        server.on(
            "MoveItem",
            concat!(
                "<m:MoveItemResponse><m:ResponseMessages>",
                r#"<m:MoveItemResponseMessage ResponseClass="Error"><m:MessageText>gone</m:MessageText><m:ResponseCode>ErrorItemNotFound</m:ResponseCode></m:MoveItemResponseMessage>"#,
                r#"<m:MoveItemResponseMessage ResponseClass="Success"><m:ResponseCode>NoError</m:ResponseCode><m:Items><t:Message><t:ItemId Id="N2" ChangeKey="K2" /></t:Message></m:Items></m:MoveItemResponseMessage>"#,
                "</m:ResponseMessages></m:MoveItemResponse>"
            ),
        );
        let moved = server.client().move_items(&[id("1", None), id("2", None)], "F2").await.unwrap();
        assert_eq!(moved, vec![None, Some(id("N2", Some("K2")))]);
        let to = server.request("MoveItem").get(ns::M, "ToFolderId").unwrap().clone();
        assert_eq!(to.get(ns::T, "FolderId").unwrap().attr_value("Id"), Some("F2"));
    }

    #[tokio::test]
    async fn delete_ignores_gone_but_reports_other_errors() {
        let server = FakeEwsServer::new();
        server.on(
            "DeleteItem",
            r#"<m:DeleteItemResponse><m:ResponseMessages><m:DeleteItemResponseMessage ResponseClass="Error"><m:MessageText>gone</m:MessageText><m:ResponseCode>ErrorItemNotFound</m:ResponseCode></m:DeleteItemResponseMessage></m:ResponseMessages></m:DeleteItemResponse>"#,
        );
        server.on(
            "DeleteItem",
            r#"<m:DeleteItemResponse><m:ResponseMessages><m:DeleteItemResponseMessage ResponseClass="Error"><m:MessageText>denied</m:MessageText><m:ResponseCode>ErrorAccessDenied</m:ResponseCode></m:DeleteItemResponseMessage></m:ResponseMessages></m:DeleteItemResponse>"#,
        );
        let c = server.client();
        c.delete_items(&[id("1", Some("k"))], DeleteMode::HardDelete).await.unwrap();
        assert_eq!(server.requests()[0].attr_value("DeleteType"), Some("HardDelete"));
        let e = c.delete_items(&[id("1", None)], DeleteMode::SoftDelete).await.unwrap_err();
        assert_eq!(e.response_code(), Some("ErrorAccessDenied"));
    }
}
