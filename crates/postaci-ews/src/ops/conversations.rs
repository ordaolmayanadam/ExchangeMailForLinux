//! Conversations: the Windows version's `EwsClient.Conversations.cs`.

use std::collections::HashMap;

use crate::client::{
    distinguished_folder, field, folder_ref, ok, parse_importance, parse_item_id, parse_mailbox, parse_mailbox_list,
    response_messages, single, ChildExt, EwsClient,
};
use crate::error::EwsError;
use crate::model::{ConversationPage, ConversationSummary, ItemId, ThreadMessage};
use crate::xml::{m, ns, t, El};

/// What a list row needs, or (with bodies) what reading the thread needs.
fn thread_shape(with_bodies: bool) -> El {
    let mut fields = vec!["item:Subject", "message:From", "message:ToRecipients", "item:DateTimeReceived"];
    if with_bodies {
        fields.push("item:UniqueBody");
    }
    fields.extend(["item:Preview", "item:ItemClass", "message:IsRead", "item:ParentFolderId"]);
    m("ItemShape")
        .child(t("BaseShape").text("IdOnly"))
        .opt(with_bodies.then(|| t("BodyType").text("HTML")))
        .opt(with_bodies.then(|| t("FilterHtmlContent").text("true")))
        .child(t("AdditionalProperties").children(fields.into_iter().map(field)))
}

/// Schema order: ItemShape, FoldersToIgnore, MaxItemsToReturn, SortOrder, MailboxScope, Conversations.
fn conversation_items_request(item_shape: El, ids: &[String]) -> El {
    m("GetConversationItems")
        .child(item_shape)
        .child(m("FoldersToIgnore").child(distinguished_folder("deleteditems")).child(distinguished_folder("drafts")))
        .child(m("MaxItemsToReturn").text("100"))
        .child(m("SortOrder").text("DateOrderDescending"))
        .child(m("Conversations").children(ids.iter().map(|id| t("Conversation").child(t("ConversationId").attr("Id", id.clone())))))
}

fn nodes(msg: &El) -> impl Iterator<Item = &El> {
    msg.descendants().into_iter().filter(|e| e.is(ns::T, "ConversationNode"))
}

/// A conversation node is one message; its items are that message's copies in different folders.
fn preferred_copy<'a>(node: &'a El, folder_id: Option<&str>) -> Option<&'a El> {
    let copies: Vec<&El> = node.get(ns::T, "Items").map(|i| i.elements().collect()).unwrap_or_default();
    copies
        .iter()
        .find(|c| folder_id.is_some() && c.get(ns::T, "ParentFolderId").and_then(|p| p.attr_value("Id")) == folder_id)
        .or_else(|| copies.first())
        .copied()
}

fn parse_thread_message(item: &El) -> Result<ThreadMessage, EwsError> {
    let body = item.get(ns::T, "UniqueBody");
    Ok(ThreadMessage {
        item_id: parse_item_id(item.get(ns::T, "ItemId"))?,
        subject: item.t_str("Subject").unwrap_or_default(),
        from: parse_mailbox(item.get(ns::T, "From").and_then(|f| f.get(ns::T, "Mailbox"))),
        to: parse_mailbox_list(item.get(ns::T, "ToRecipients")),
        received: item.t_time("DateTimeReceived"),
        body: body.map(El::value).unwrap_or_default(),
        is_html: !body.and_then(|b| b.attr_value("BodyType")).is_some_and(|v| v.eq_ignore_ascii_case("Text")),
        preview: item.t_str("Preview").unwrap_or_default().trim().to_owned(),
        item_class: item.t_str("ItemClass").unwrap_or_else(|| "IPM.Note".into()),
        is_read: item.t_bool("IsRead").unwrap_or(true),
    })
}

/// A conversation's messages from its response, one copy each, newest first.
fn thread_messages(msg: &El, preferred_folder_id: Option<&str>) -> Result<Vec<ThreadMessage>, EwsError> {
    let mut list = nodes(msg).filter_map(|n| preferred_copy(n, preferred_folder_id)).map(parse_thread_message).collect::<Result<Vec<_>, _>>()?;
    // Stable, like LINQ's OrderByDescending: equal times keep the server's order.
    list.sort_by_key(|a| std::cmp::Reverse(a.received));
    Ok(list)
}

fn conversation_id(msg: &El) -> Option<String> {
    msg.get(ns::M, "Conversation")?.get(ns::T, "ConversationId")?.attr_value("Id").map(str::to_owned)
}

fn string_list(list: Option<&El>) -> Vec<String> {
    list.map(|l| l.all(ns::T, "String").map(El::value).filter(|s| !s.is_empty()).collect()).unwrap_or_default()
}

fn parse_conversation(c: &El) -> Result<ConversationSummary, EwsError> {
    let count = c.t_i32("MessageCount");
    Ok(ConversationSummary {
        conversation_id: c.get(ns::T, "ConversationId").and_then(|e| e.attr_value("Id")).unwrap_or_default().to_owned(),
        topic: c.t_str("ConversationTopic").unwrap_or_default(),
        senders: string_list(c.get(ns::T, "UniqueSenders")),
        recipients: string_list(c.get(ns::T, "UniqueRecipients")),
        last_delivery: c.t_time("LastDeliveryTime").unwrap_or_else(|| chrono::DateTime::<chrono::Utc>::MIN_UTC.fixed_offset()),
        message_count: count.unwrap_or(1),
        global_message_count: c.t_i32("GlobalMessageCount").or(count).unwrap_or(1),
        unread_count: c.t_i32("UnreadCount").unwrap_or(0),
        has_attachments: c.t_bool("HasAttachments").unwrap_or(false),
        importance: parse_importance(c.get(ns::T, "Importance")),
        item_ids: c
            .get(ns::T, "ItemIds")
            .map(|ids| ids.all(ns::T, "ItemId").map(|i| parse_item_id(Some(i))).collect::<Result<Vec<ItemId>, _>>())
            .transpose()?
            .unwrap_or_default(),
    })
}

impl EwsClient {
    /// The conversations that have messages in a folder, most recently active first.
    pub async fn find_conversations(&self, folder_id: &str, offset: i32, page_size: i32) -> Result<ConversationPage, EwsError> {
        let request = m("FindConversation")
            .child(
                m("IndexedPageItemView")
                    .attr("MaxEntriesReturned", page_size.to_string())
                    .attr("Offset", offset.to_string())
                    .attr("BasePoint", "Beginning"),
            )
            .child(m("SortOrder").child(t("FieldOrder").attr("Order", "Descending").child(field("conversation:LastDeliveryTime"))))
            .child(m("ParentFolderId").child(folder_ref(folder_id)));
        // Unlike most operations, FindConversation answers with a single response message, not a list.
        let response = self.execute(request, false).await?;
        let response = ok(&response)?;
        let items = response
            .get(ns::M, "Conversations")
            .map(|cs| cs.all(ns::T, "Conversation").map(parse_conversation).collect::<Result<Vec<_>, _>>())
            .transpose()?
            .unwrap_or_default();
        let count = items.len() as i32;
        let parse = |name: &str| response.child_value(ns::M, name).and_then(|v| v.trim().parse::<i32>().ok());
        let total = parse("TotalConversationsInView").unwrap_or(offset + count);
        let next = parse("IndexedOffset").unwrap_or(offset + count);
        Ok(ConversationPage { is_last_page: next >= total || count < page_size, items, total_count: total, next_offset: next })
    }

    /// The messages of a conversation from every folder except Deleted Items and Drafts, newest first. Each message
    /// carries only the text it added (UniqueBody), so the thread reads without repeated quotes. A message with copies
    /// in several folders is returned once: the copy in `preferred_folder_id` when there is one there. Without bodies
    /// the answer has what a list row shows, far smaller for a long conversation.
    pub async fn get_conversation_items(
        &self,
        conversation_id: &str,
        preferred_folder_id: Option<&str>,
        with_bodies: bool,
    ) -> Result<Vec<ThreadMessage>, EwsError> {
        let request = conversation_items_request(thread_shape(with_bodies), &[conversation_id.to_owned()]);
        let response = self.execute(request, false).await?;
        thread_messages(single(&response)?, preferred_folder_id)
    }

    /// The messages of several conversations at once, without their text, listed as
    /// [`get_conversation_items`](Self::get_conversation_items) lists them. Conversations the server could not read
    /// are left out.
    pub async fn get_conversations_messages(
        &self,
        conversation_ids: &[String],
        preferred_folder_id: Option<&str>,
    ) -> Result<HashMap<String, Vec<ThreadMessage>>, EwsError> {
        let mut result = HashMap::new();
        for chunk in conversation_ids.chunks(50) {
            let response = self.execute(conversation_items_request(thread_shape(false), chunk), false).await?;
            for msg in response_messages(&response) {
                if msg.attr_value("ResponseClass") == Some("Error") {
                    continue;
                }
                if let Some(id) = conversation_id(msg) {
                    result.insert(id, thread_messages(msg, preferred_folder_id)?);
                }
            }
        }
        Ok(result)
    }

    /// How many messages each conversation has, counted as
    /// [`get_conversation_items`](Self::get_conversation_items) lists them: copies of one message count once. Only ids
    /// come back. Conversations the server could not read are left out.
    pub async fn count_conversation_messages(&self, conversation_ids: &[String]) -> Result<HashMap<String, i32>, EwsError> {
        let mut result = HashMap::new();
        for chunk in conversation_ids.chunks(50) {
            let shape = m("ItemShape").child(t("BaseShape").text("IdOnly"));
            let response = self.execute(conversation_items_request(shape, chunk), false).await?;
            for msg in response_messages(&response) {
                if msg.attr_value("ResponseClass") == Some("Error") {
                    continue;
                }
                if let Some(id) = conversation_id(msg) {
                    let n = nodes(msg).filter(|n| n.get(ns::T, "Items").is_some_and(|i| i.elements().next().is_some())).count();
                    result.insert(id, n as i32);
                }
            }
        }
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use crate::fake::FakeEwsServer;
    use crate::model::*;
    use crate::ops::testing::element_names;
    use crate::xml::{ns, El};

    const CONVERSATIONS: &str = include_str!("../../tests/fixtures/conversations.xml");
    const THREAD: &str = include_str!("../../tests/fixtures/thread.xml");
    const SELF_SENT: &str = include_str!("../../tests/fixtures/self-sent.xml");
    const SELF_SENT_COUNT: &str = include_str!("../../tests/fixtures/self-sent-count.xml");

    fn field_uris(req: &El) -> Vec<String> {
        req.descendants().into_iter().filter(|e| e.is(ns::T, "FieldURI")).filter_map(|f| f.attr_value("FieldURI").map(str::to_owned)).collect()
    }

    fn ids(list: &[ThreadMessage]) -> Vec<&str> {
        list.iter().map(|m| m.item_id.id.as_str()).collect()
    }

    /// The Windows test's splice: the Thread response message and an error message added after SelfSentCount's.
    fn both() -> String {
        let start = THREAD.find("<m:GetConversationItemsResponseMessage").unwrap();
        let end = THREAD.find("</m:ResponseMessages>").unwrap();
        SELF_SENT_COUNT.replace(
            "</m:ResponseMessages>",
            &format!(
                r#"{}<m:GetConversationItemsResponseMessage ResponseClass="Error"><m:MessageText>yok</m:MessageText><m:ResponseCode>ErrorItemNotFound</m:ResponseCode></m:GetConversationItemsResponseMessage></m:ResponseMessages>"#,
                &THREAD[start..end]
            ),
        )
    }

    #[tokio::test]
    async fn find_conversations_sorts_by_activity_and_reads_counts() {
        let server = FakeEwsServer::new();
        server.on("FindConversation", CONVERSATIONS);
        let page = server.client().find_conversations("INBOX", 0, 50).await.unwrap();
        let req = server.request("FindConversation");
        assert_eq!(element_names(&req), ["IndexedPageItemView", "SortOrder", "ParentFolderId"]);
        assert_eq!(field_uris(&req), ["conversation:LastDeliveryTime"]);
        assert!(page.is_last_page);
        let c = &page.items[0];
        assert_eq!(
            (c.conversation_id.as_str(), c.topic.as_str(), c.message_count, c.global_message_count, c.unread_count),
            ("C1", "Bütçe", 2, 3, 1)
        );
        assert_eq!(c.senders, ["Ali Veli", "Ayşe Kaya"]);
        assert_eq!(c.item_ids, [ItemId::new("I1", Some("k1".into())), ItemId::new("I2", Some("k2".into()))]);
        assert_eq!(c.importance, Importance::High);
    }

    #[tokio::test]
    async fn conversation_items_follow_schema_order_and_come_newest_first() {
        let server = FakeEwsServer::new();
        server.on("GetConversationItems", THREAD);
        let thread = server.client().get_conversation_items("C1", None, true).await.unwrap();
        let req = server.request("GetConversationItems");
        assert_eq!(element_names(&req), ["ItemShape", "FoldersToIgnore", "MaxItemsToReturn", "SortOrder", "Conversations"]);
        let ignore: Vec<_> = req.get(ns::M, "FoldersToIgnore").unwrap().elements().map(|e| e.attr_value("Id").unwrap().to_owned()).collect();
        assert_eq!(ignore, ["deleteditems", "drafts"]);
        assert!(field_uris(&req).contains(&"item:UniqueBody".to_string()));
        assert_eq!(ids(&thread), ["S1", "I2", "I1"]);
        assert!(!thread[0].is_html);
        assert_eq!(thread[1].body, "<p>Rakamlar <b>uygun</b>.</p>");
    }

    #[tokio::test]
    async fn copies_of_one_message_are_listed_once_preferring_the_current_folder() {
        let server = FakeEwsServer::new();
        server.on("GetConversationItems", SELF_SENT);
        server.on("GetConversationItems", SELF_SENT);
        let client = server.client();
        let in_inbox = client.get_conversation_items("C3", Some("INBOX"), true).await.unwrap();
        let elsewhere = client.get_conversation_items("C3", Some("ARCHIVE"), true).await.unwrap();
        assert_eq!(ids(&in_inbox), ["IN1"]);
        assert_eq!(ids(&elsewhere), ["SENT1"]); // no copy here: the first one
        assert!(field_uris(&server.requests()[0]).contains(&"item:ParentFolderId".to_string()));
    }

    #[tokio::test]
    async fn conversation_messages_are_counted_per_message_not_per_copy() {
        let server = FakeEwsServer::new();
        server.on("GetConversationItems", &both());
        let lists = server
            .client()
            .get_conversations_messages(&["C3".into(), "C1".into(), "GONE".into()], Some("INBOX"))
            .await
            .unwrap();
        assert_eq!(lists.len(), 2);
        assert_eq!(lists["C3"].len(), 1);
        assert_eq!(lists["C1"].len(), 3);
        assert_eq!(ids(&lists["C1"]), ["S1", "I2", "I1"]);
        let req = server.request("GetConversationItems");
        assert_eq!(element_names(&req), ["ItemShape", "FoldersToIgnore", "MaxItemsToReturn", "SortOrder", "Conversations"]);
        let conv: Vec<_> = req.descendants().into_iter().filter(|e| e.is(ns::T, "ConversationId")).map(|c| c.attr_value("Id").unwrap().to_owned()).collect();
        assert_eq!(conv, ["C3", "C1", "GONE"]);
        let fields = field_uris(&req);
        assert!(!fields.contains(&"item:UniqueBody".to_string()));
        assert!(fields.contains(&"item:Preview".to_string()));
    }

    #[tokio::test]
    async fn count_conversation_messages_counts_nodes_with_copies() {
        let server = FakeEwsServer::new();
        server.on("GetConversationItems", &both());
        let counts = server.client().count_conversation_messages(&["C3".into(), "C1".into(), "GONE".into()]).await.unwrap();
        assert_eq!(counts.len(), 2);
        assert_eq!(counts["C3"], 1); // two copies of one message
        assert_eq!(counts["C1"], 3);
        let shape = server.request("GetConversationItems").get(ns::M, "ItemShape").unwrap().clone();
        assert_eq!(element_names(&shape), ["BaseShape"]);
    }
}
