//! Sending and drafts: the Windows version's `EwsClient.cs` "Sending" region. New messages without attachments go in
//! one `CreateItem(SendAndSaveCopy)`; replies, forwards and messages with attachments go through a draft so that
//! recipients and attachments can be set precisely.

use base64::Engine;

use crate::client::{distinguished_folder, field, item_id_el, mailbox_el, ok, parse_item_id, response_messages, single, EwsClient};
use crate::error::{EwsError, InputProblem};
use crate::model::{ComposeMode, Importance, ItemId, OutgoingAttachment, OutgoingMessage};
use crate::xml::{m, ns, t, El};

fn importance_name(i: Importance) -> &'static str {
    match i {
        Importance::Low => "Low",
        Importance::Normal => "Normal",
        Importance::High => "High",
    }
}

fn validate(message: &OutgoingMessage, require_recipients: bool) -> Result<(), EwsError> {
    if message.mode != ComposeMode::New && message.reference_item_id.is_none() && message.existing_draft_id.is_none() {
        return Err(EwsError::InvalidInput(InputProblem::MissingReferenceItem));
    }
    if require_recipients && message.to.len() + message.cc.len() + message.bcc.len() == 0 {
        return Err(EwsError::InvalidInput(InputProblem::NoRecipients));
    }
    Ok(())
}

fn recipients(name: &str, addresses: &[String]) -> Option<El> {
    (!addresses.is_empty()).then(|| t(name).children(addresses.iter().map(|a| mailbox_el(a))))
}

fn html_body(name: &str, html: &str) -> El {
    t(name).attr("BodyType", "HTML").text(html)
}

/// Element order follows the EWS schema (ItemType fields, then MessageType fields).
fn build_message(message: &OutgoingMessage) -> El {
    t("Message")
        .child(t("Subject").text(message.subject.as_str()))
        .child(html_body("Body", &message.html_body))
        .child(t("Importance").text(importance_name(message.importance)))
        .opt(recipients("ToRecipients", &message.to))
        .opt(recipients("CcRecipients", &message.cc))
        .opt(recipients("BccRecipients", &message.bcc))
}

fn first_item_id(msg: &El) -> Result<ItemId, EwsError> {
    parse_item_id(msg.get(ns::M, "Items").and_then(|i| i.elements().next()).and_then(|it| it.get(ns::T, "ItemId")))
}

impl EwsClient {
    /// Sends a new message, reply, reply-all or forward and saves a copy to Sent Items.
    pub async fn send(&self, message: &OutgoingMessage) -> Result<(), EwsError> {
        validate(message, true)?;
        if message.mode == ComposeMode::New && message.existing_draft_id.is_none() && message.attachments.is_empty() {
            let create = m("CreateItem")
                .attr("MessageDisposition", "SendAndSaveCopy")
                .child(m("SavedItemFolderId").child(distinguished_folder("sentitems")))
                .child(m("Items").child(build_message(message)));
            single(&self.execute(create, false).await?)?;
            return Ok(());
        }
        let draft = self.save_draft(message).await?;
        let send = m("SendItem")
            .attr("SaveItemToFolder", "true")
            .child(m("ItemIds").child(item_id_el(&draft, "ItemId")))
            .child(m("SavedItemFolderId").child(distinguished_folder("sentitems")));
        single(&self.execute(send, false).await?)?;
        Ok(())
    }

    /// Saves the message to the Drafts folder and returns the draft's id.
    pub async fn save_draft(&self, message: &OutgoingMessage) -> Result<ItemId, EwsError> {
        validate(message, false)?;
        let mut id = if let Some(existing) = &message.existing_draft_id {
            // Re-saving or sending a draft that already exists: overwrite it instead of creating a copy. Removed
            // attachments go first, by the ids the draft was read with: after the body changes Exchange may no longer
            // know them (ErrorInvalidAttachmentId for a forward's pictures).
            let mut current = existing.clone();
            if !message.removed_attachment_ids.is_empty() {
                self.delete_attachments(&message.removed_attachment_ids).await?;
                current = self.current_item_id(existing).await?;
            }
            self.update_draft_headers(&current, message, true).await?
        } else if message.mode == ComposeMode::New {
            self.create_draft(build_message(message)).await?
        } else {
            let reference = self
                .current_item_id(message.reference_item_id.as_ref().ok_or(EwsError::InvalidInput(InputProblem::MissingReferenceItem))?)
                .await?;
            let response_name = match message.mode {
                ComposeMode::Reply => "ReplyToItem",
                ComposeMode::ReplyAll => "ReplyAllToItem",
                _ => "ForwardItem",
            };
            // Exchange fills in the subject prefix, default recipients and the quoted original.
            let response =
                t(response_name).child(item_id_el(&reference, "ReferenceItemId")).child(html_body("NewBodyContent", &message.html_body));
            let id = self.create_draft(response).await?;
            self.update_draft_headers(&id, message, false).await?
        };
        if !message.attachments.is_empty() {
            id = self.create_attachments(&id, &message.attachments).await?;
        }
        Ok(id)
    }

    async fn create_draft(&self, item: El) -> Result<ItemId, EwsError> {
        let create = m("CreateItem")
            .attr("MessageDisposition", "SaveOnly")
            .child(m("SavedItemFolderId").child(distinguished_folder("drafts")))
            .child(m("Items").child(item));
        first_item_id(single(&self.execute(create, false).await?)?)
    }

    pub(crate) async fn current_item_id(&self, id: &ItemId) -> Result<ItemId, EwsError> {
        let request = m("GetItem")
            .child(m("ItemShape").child(t("BaseShape").text("IdOnly")))
            .child(m("ItemIds").child(item_id_el(&ItemId::new(id.id.clone(), None), "ItemId")));
        first_item_id(single(&self.execute(request, false).await?)?)
    }

    async fn update_draft_headers(&self, draft: &ItemId, message: &OutgoingMessage, include_body: bool) -> Result<ItemId, EwsError> {
        let set_field = |uri: &str, value: El| t("SetItemField").child(field(uri)).child(t("Message").child(value));
        let mut updates = vec![
            set_field("item:Subject", t("Subject").text(message.subject.as_str())),
            set_field("item:Importance", t("Importance").text(importance_name(message.importance))),
        ];
        if include_body {
            updates.push(set_field("item:Body", html_body("Body", &message.html_body)));
        }
        let replying = matches!(message.mode, ComposeMode::Reply | ComposeMode::ReplyAll);
        for (uri, name, list) in [
            ("message:ToRecipients", "ToRecipients", &message.to),
            ("message:CcRecipients", "CcRecipients", &message.cc),
            ("message:BccRecipients", "BccRecipients", &message.bcc),
        ] {
            if let Some(r) = recipients(name, list) {
                updates.push(set_field(uri, r));
            } else if include_body || (name != "BccRecipients" && replying) {
                // The user removed recipients that were already on the draft.
                updates.push(t("DeleteItemField").child(field(uri)));
            }
        }
        let request = m("UpdateItem")
            .attr("MessageDisposition", "SaveOnly")
            .attr("ConflictResolution", "AlwaysOverwrite")
            .child(m("ItemChanges").child(t("ItemChange").child(item_id_el(draft, "ItemId")).child(t("Updates").children(updates))));
        first_item_id(single(&self.execute(request, false).await?)?)
    }

    async fn delete_attachments(&self, ids: &[String]) -> Result<(), EwsError> {
        // Each once: the second deletion of the same attachment would fail.
        let mut once: Vec<&String> = Vec::new();
        for id in ids {
            if !once.contains(&id) {
                once.push(id);
            }
        }
        let request = m("DeleteAttachment")
            .child(m("AttachmentIds").children(once.into_iter().map(|id| t("AttachmentId").attr("Id", id.clone()))));
        let response = self.execute(request, false).await?;
        response_messages(&response).try_for_each(|msg| ok(msg).map(|_| ()))
    }

    async fn create_attachments(&self, parent: &ItemId, attachments: &[OutgoingAttachment]) -> Result<ItemId, EwsError> {
        let b64 = base64::engine::general_purpose::STANDARD;
        let request = m("CreateAttachment")
            .child(m("ParentItemId").attr("Id", parent.id.clone()).opt_attr("ChangeKey", parent.change_key.clone()))
            // Element order follows the EWS schema (AttachmentType fields, then FileAttachmentType's Content).
            .child(m("Attachments").children(attachments.iter().map(|a| {
                t("FileAttachment")
                    .child(t("Name").text(a.name.as_str()))
                    .child(t("ContentType").text(a.content_type.as_str()))
                    .opt(a.content_id.as_ref().map(|c| t("ContentId").text(c.as_str())))
                    .opt(a.content_id.as_ref().map(|_| t("IsInline").text("true")))
                    .child(t("Content").text(b64.encode(&a.content)))
            })));
        let response = self.execute(request, false).await?;
        let mut latest = parent.clone();
        for msg in response_messages(&response) {
            let att = ok(msg)?.get(ns::M, "Attachments").and_then(|a| a.elements().next()).and_then(|a| a.get(ns::T, "AttachmentId"));
            if let Some(att) = att
                && let Some(ck) = att.attr_value("RootItemChangeKey")
            {
                latest = ItemId::new(att.attr_value("RootItemId").unwrap_or(&parent.id), Some(ck.to_owned()));
            }
        }
        Ok(latest)
    }
}

#[cfg(test)]
mod tests {
    use crate::fake::{ok_body, FakeEwsServer};
    use crate::model::*;
    use crate::ops::testing::element_names;
    use crate::xml::{ns, El};
    use crate::{EwsError, InputProblem};

    fn item_id_response(op: &str, id: &str, ck: &str) -> String {
        ok_body(op, &format!(r#"<m:Items><t:Message><t:ItemId Id="{id}" ChangeKey="{ck}" /></t:Message></m:Items>"#))
    }

    fn updates(req: &El) -> Vec<El> {
        let all: Vec<&El> = req.descendants().into_iter().filter(|e| e.is(ns::T, "Updates")).collect();
        assert_eq!(all.len(), 1);
        all[0].elements().cloned().collect()
    }

    fn mentions_field(u: &El, uri: &str) -> bool {
        u.descendants().iter().any(|d| d.attr_value("FieldURI") == Some(uri))
    }

    #[tokio::test]
    async fn send_new_message_without_attachments_is_a_single_create_item_with_schema_order() {
        let server = FakeEwsServer::new();
        server.on("CreateItem", &ok_body("CreateItem", "<m:Items />"));
        server
            .client()
            .send(&OutgoingMessage {
                to: vec!["a@sirket.com".into()],
                bcc: vec!["b@sirket.com".into()],
                subject: "Selam".into(),
                html_body: "<p>Merhaba</p>".into(),
                importance: Importance::High,
                ..Default::default()
            })
            .await
            .unwrap();
        let req = server.request("CreateItem");
        assert_eq!(req.attr_value("MessageDisposition"), Some("SendAndSaveCopy"));
        let msg = req.get(ns::M, "Items").unwrap().get(ns::T, "Message").unwrap();
        assert_eq!(element_names(msg), ["Subject", "Body", "Importance", "ToRecipients", "BccRecipients"]);
        assert_eq!(msg.get(ns::T, "Body").unwrap().value(), "<p>Merhaba</p>");
        assert_eq!(msg.get(ns::T, "Body").unwrap().attr_value("BodyType"), Some("HTML"));
        assert_eq!(msg.get(ns::T, "Importance").unwrap().value(), "High");
    }

    #[tokio::test]
    async fn send_reply_with_attachment_creates_draft_sets_recipients_attaches_and_sends_with_latest_change_key() {
        let server = FakeEwsServer::new();
        server.on("GetItem", &item_id_response("GetItem", "ORIG", "FRESH"));
        server.on("CreateItem", &item_id_response("CreateItem", "DRAFT", "K1"));
        server.on("UpdateItem", &item_id_response("UpdateItem", "DRAFT", "K2"));
        server.on(
            "CreateAttachment",
            &ok_body(
                "CreateAttachment",
                r#"<m:Attachments><t:FileAttachment><t:AttachmentId Id="ATT" RootItemId="DRAFT" RootItemChangeKey="K3" /></t:FileAttachment></m:Attachments>"#,
            ),
        );
        server.on("SendItem", &ok_body("SendItem", ""));
        server
            .client()
            .send(&OutgoingMessage {
                mode: ComposeMode::Reply,
                reference_item_id: Some(ItemId::new("ORIG", Some("STALE".into()))),
                to: vec!["ali@sirket.com".into()],
                subject: "YNT: Teklif".into(),
                html_body: "<p>Teşekkürler</p>".into(),
                attachments: vec![OutgoingAttachment {
                    name: "not.txt".into(),
                    content_type: "text/plain".into(),
                    content: b"abc".to_vec(),
                    content_id: None,
                }],
                ..Default::default()
            })
            .await
            .unwrap();
        assert_eq!(server.operations(), ["GetItem", "CreateItem", "UpdateItem", "CreateAttachment", "SendItem"]);

        let create = server.request("CreateItem");
        let reply = create.get(ns::M, "Items").unwrap().get(ns::T, "ReplyToItem").unwrap();
        assert_eq!(reply.get(ns::T, "ReferenceItemId").unwrap().attr_value("ChangeKey"), Some("FRESH"));
        assert_eq!(element_names(reply), ["ReferenceItemId", "NewBodyContent"]);
        assert_eq!(create.attr_value("MessageDisposition"), Some("SaveOnly"));

        let u = updates(&server.request("UpdateItem"));
        assert!(u.iter().any(|u| u.local() == "SetItemField"
            && u.descendants().iter().any(|e| e.is(ns::T, "EmailAddress") && e.value() == "ali@sirket.com")));
        assert!(u.iter().any(|u| u.local() == "DeleteItemField"
            && u.get(ns::T, "FieldURI").unwrap().attr_value("FieldURI") == Some("message:CcRecipients")));
        assert!(!u.iter().any(|u| mentions_field(u, "message:BccRecipients")));

        let att = server.request("CreateAttachment");
        assert_eq!(att.get(ns::M, "ParentItemId").unwrap().attr_value("ChangeKey"), Some("K2"));
        let content: Vec<_> = att.descendants().into_iter().filter(|e| e.is(ns::T, "Content")).map(|e| e.value()).collect();
        assert_eq!(content, ["YWJj"]);
        let send_ids: Vec<_> = server.request("SendItem").descendants().into_iter().filter(|e| e.is(ns::T, "ItemId")).cloned().collect();
        assert_eq!(send_ids.len(), 1);
        assert_eq!(send_ids[0].attr_value("ChangeKey"), Some("K3"));
    }

    #[tokio::test]
    async fn saving_an_existing_draft_overwrites_it_and_removes_attachments() {
        // The attachments go first, by the ids the draft was read with: updating the body first had Exchange answer
        // ErrorInvalidAttachmentId for them (a forward's pictures).
        let server = FakeEwsServer::new();
        server.on("DeleteAttachment", &ok_body("DeleteAttachment", r#"<m:RootItemId RootItemId="D1" RootItemChangeKey="k2" />"#));
        server.on("GetItem", &item_id_response("GetItem", "D1", "k3"));
        server.on("UpdateItem", &item_id_response("UpdateItem", "D1", "k4"));
        let id = server
            .client()
            .save_draft(&OutgoingMessage {
                existing_draft_id: Some(ItemId::new("D1", Some("k1".into()))),
                to: vec!["a@sirket.com".into()],
                subject: "Güncel".into(),
                html_body: "<p>yeni</p>".into(),
                removed_attachment_ids: vec!["ATT1".into(), "ATT2".into(), "ATT1".into()],
                ..Default::default()
            })
            .await
            .unwrap();
        assert_eq!(server.operations(), ["DeleteAttachment", "GetItem", "UpdateItem"]);
        assert_eq!(id, ItemId::new("D1", Some("k4".into())));
        let deleted: Vec<String> = server
            .request("DeleteAttachment")
            .descendants()
            .into_iter()
            .filter(|e| e.is(ns::T, "AttachmentId"))
            .filter_map(|e| e.attr_value("Id").map(str::to_owned))
            .collect();
        assert_eq!(deleted, ["ATT1", "ATT2"], "each attachment once");
        let updated = server.request("UpdateItem");
        let item = updated.descendants().into_iter().find(|e| e.is(ns::T, "ItemId")).cloned().unwrap();
        assert_eq!(item.attr_value("ChangeKey"), Some("k3"), "the draft as it is after the deletion");
        let u = updates(&updated);
        assert!(u.iter().any(|u| u.descendants().iter().any(|b| b.is(ns::T, "Body") && b.value() == "<p>yeni</p>")));
        // Empty Cc/Bcc are cleared so recipients removed in the editor disappear from the draft.
        assert_eq!(u.iter().filter(|u| u.local() == "DeleteItemField").count(), 2);
    }

    #[tokio::test]
    async fn sending_an_existing_draft_does_not_create_a_new_item() {
        let server = FakeEwsServer::new();
        server.on("UpdateItem", &item_id_response("UpdateItem", "D1", "k2"));
        server.on("SendItem", &ok_body("SendItem", ""));
        server
            .client()
            .send(&OutgoingMessage {
                existing_draft_id: Some(ItemId::new("D1", Some("k1".into()))),
                to: vec!["a@sirket.com".into()],
                ..Default::default()
            })
            .await
            .unwrap();
        assert_eq!(server.operations(), ["UpdateItem", "SendItem"]);
        let ids: Vec<_> = server.request("SendItem").descendants().into_iter().filter(|e| e.is(ns::T, "ItemId")).cloned().collect();
        assert_eq!(ids[0].attr_value("ChangeKey"), Some("k2"));
    }

    #[tokio::test]
    async fn turkish_and_markup_in_subject_survive() {
        let server = FakeEwsServer::new();
        server.on("CreateItem", &ok_body("CreateItem", "<m:Items />"));
        server
            .client()
            .send(&OutgoingMessage {
                to: vec!["a@sirket.com".into()],
                subject: "Şube & <Ekip> ]]>\u{1}".into(),
                html_body: "<p>çğı</p>".into(),
                ..Default::default()
            })
            .await
            .unwrap();
        let req = server.request("CreateItem");
        let msg = req.get(ns::M, "Items").unwrap().get(ns::T, "Message").unwrap();
        assert_eq!(msg.get(ns::T, "Subject").unwrap().value(), "Şube & <Ekip> ]]>");
        assert_eq!(msg.get(ns::T, "Body").unwrap().value(), "<p>çğı</p>");
    }

    #[tokio::test]
    async fn send_without_recipients_is_invalid_input() {
        let server = FakeEwsServer::new();
        let r = server.client().send(&OutgoingMessage { subject: "x".into(), ..Default::default() }).await;
        assert_eq!(r, Err(EwsError::InvalidInput(InputProblem::NoRecipients)));
        assert!(server.requests().is_empty());
    }

    #[tokio::test]
    async fn a_reply_needs_the_original() {
        let server = FakeEwsServer::new();
        let r = server.client().save_draft(&OutgoingMessage { mode: ComposeMode::Forward, ..Default::default() }).await;
        assert_eq!(r, Err(EwsError::InvalidInput(InputProblem::MissingReferenceItem)));
        assert!(server.requests().is_empty());
    }

    #[tokio::test]
    async fn inline_images_are_marked_inline_with_their_content_id() {
        let server = FakeEwsServer::new();
        server.on("CreateItem", &item_id_response("CreateItem", "D", "K1"));
        server.on("CreateAttachment", &ok_body("CreateAttachment", r#"<m:Attachments><t:FileAttachment><t:AttachmentId Id="A" RootItemId="D" RootItemChangeKey="K2" /></t:FileAttachment></m:Attachments>"#));
        let id = server
            .client()
            .save_draft(&OutgoingMessage {
                attachments: vec![OutgoingAttachment {
                    name: "logo.png".into(),
                    content_type: "image/png".into(),
                    content: vec![1, 2],
                    content_id: Some("logo@1".into()),
                }],
                ..Default::default()
            })
            .await
            .unwrap();
        assert_eq!(id, ItemId::new("D", Some("K2".into())));
        let att = server.request("CreateAttachment");
        let file = att.get(ns::M, "Attachments").unwrap().get(ns::T, "FileAttachment").unwrap();
        assert_eq!(element_names(file), ["Name", "ContentType", "ContentId", "IsInline", "Content"]);
    }
}
