//! Contacts, the company directory and MailTips: the Windows version's `EwsClient.Contacts.cs`.

use base64::Engine;
use futures_util::stream::{self, StreamExt};

use crate::client::{
    distinguished_folder, field, item_id_el, ok, parse_item_id, parse_mailbox, parse_mailbox_list, parse_time, response_messages,
    single, ChildExt, EwsClient,
};
use crate::error::{EwsError, InputProblem};
use crate::model::{
    AutomaticReply, ContactInfo, ContactPage, DirectoryPerson, DistributionListMember, DistributionListMembers, ItemId,
    NewContact, RecipientMailTips,
};
use crate::xml::{m, ns, t, El};

/// Lookups of Exchange-internal addresses that run at once, as on Windows.
const LEGACY_LOOKUPS_AT_ONCE: usize = 4;

fn indexed_field(uri: &str, index: &str) -> El {
    t("IndexedFieldURI").attr("FieldURI", uri).attr("FieldIndex", index)
}

/// PidLidEmail1OriginalDisplayName (MS-OXOCNTC): the SMTP address behind e-mail 1. When the address belongs to a
/// mailbox of the organization, Exchange stores e-mail 1 in its internal form (legacyExchangeDN) and EWS returns that;
/// this property keeps the address the contact was saved with.
fn email1_smtp_field() -> El {
    t("ExtendedFieldURI").attr("DistinguishedPropertySetId", "Address").attr("PropertyId", "32900").attr("PropertyType", "String")
}

fn email1_smtp_property(address: &str) -> El {
    t("ExtendedProperty").child(email1_smtp_field()).child(t("Value").text(address))
}

fn is_legacy_address(address: &str) -> bool {
    let lower = address.to_lowercase();
    lower.starts_with("/o=") || lower.starts_with("ex:")
}

/// A dictionary entry ("EmailAddress1", "BusinessPhone"...) without the "SMTP:" directory entries come with.
fn entry(dictionary: Option<&El>, key: &str) -> Option<String> {
    let value = dictionary?.all(ns::T, "Entry").find(|e| e.attr_value("Key") == Some(key))?.value();
    if value.trim().is_empty() {
        return None;
    }
    match value.get(..5) {
        Some(prefix) if prefix.eq_ignore_ascii_case("SMTP:") => Some(value[5..].to_owned()),
        _ => Some(value),
    }
}

fn non_empty(value: Option<String>) -> Option<String> {
    value.filter(|v| !v.trim().is_empty()).map(|v| v.trim().to_owned())
}

fn is_group(mailbox: Option<&El>) -> bool {
    matches!(mailbox.and_then(|m| m.t_str("MailboxType")).as_deref(), Some("PublicDL" | "PrivateDL"))
}

fn contact_email(item: &El) -> Option<String> {
    let email = entry(item.get(ns::T, "EmailAddresses"), "EmailAddress1")?;
    if !is_legacy_address(&email) {
        return Some(email);
    }
    let smtp = item
        .all(ns::T, "ExtendedProperty")
        .find(|p| p.get(ns::T, "ExtendedFieldURI").and_then(|f| f.attr_value("PropertyId")) == Some("32900"))
        .and_then(|p| p.t_str("Value"));
    match smtp {
        Some(s) if s.contains('@') => Some(s.trim().to_owned()),
        _ => Some(email),
    }
}

fn parse_contact(item: &El) -> Result<ContactInfo, EwsError> {
    let phones = item.get(ns::T, "PhoneNumbers");
    Ok(ContactInfo {
        item_id: Some(parse_item_id(item.get(ns::T, "ItemId"))?),
        display_name: item.t_str("DisplayName").unwrap_or_default(),
        email: contact_email(item),
        company: item.t_str("CompanyName"),
        job_title: item.t_str("JobTitle"),
        department: item.t_str("Department"),
        business_phone: entry(phones, "BusinessPhone"),
        mobile_phone: entry(phones, "MobilePhone"),
        is_distribution_list: item.local() == "DistributionList",
        given_name: item.t_str("GivenName"),
        surname: item.t_str("Surname"),
        email2: entry(item.get(ns::T, "EmailAddresses"), "EmailAddress2"),
        email3: entry(item.get(ns::T, "EmailAddresses"), "EmailAddress3"),
    })
}

fn display_name(contact: &NewContact) -> Result<String, EwsError> {
    let name = format!("{} {}", contact.given_name, contact.surname).trim().to_owned();
    if name.is_empty() { Err(EwsError::InvalidInput(InputProblem::NameRequired)) } else { Ok(name) }
}

/// The first response message of a ResolveNames answer, unless there was nothing to find. Several matches still come
/// back (with a warning class).
fn resolution_message(response: &El) -> Result<Option<&El>, EwsError> {
    let Some(msg) = response_messages(response).next() else { return Ok(None) };
    if msg.child_value(ns::M, "ResponseCode").as_deref() == Some("ErrorNameResolutionNoResults") {
        return Ok(None);
    }
    ok(msg).map(Some)
}

/// MailTips' children are in the types namespace; matched by local name so either prefix parses.
fn child<'a>(parent: &'a El, local: &str) -> Option<&'a El> {
    parent.elements().find(|e| e.local() == local)
}

fn out_of_office(oof: Option<&El>) -> Option<AutomaticReply> {
    let oof = oof?;
    let descendants = oof.descendants();
    let message = descendants.iter().find(|e| e.local() == "Message").map(|e| e.value())?;
    if message.trim().is_empty() {
        return None;
    }
    let duration = descendants.iter().find(|e| e.local() == "Duration");
    let time = |name: &str| duration.and_then(|d| child(d, name)).and_then(|e| parse_time(&e.value()));
    Some(AutomaticReply { message, start: time("StartTime"), end: time("EndTime") })
}

fn mail_tips_request(sending_as: &str, recipients: &[String], requested: &str) -> El {
    m("GetMailTips")
        .child(m("SendingAs").child(t("EmailAddress").text(sending_as)))
        .child(m("Recipients").children(recipients.iter().map(|r| t("Mailbox").child(t("EmailAddress").text(r.as_str())))))
        .child(m("MailTipsRequested").text(requested))
}

impl EwsClient {
    /// Your personal contact with this address (any of its three); none when there is none.
    pub async fn find_contact_by_address(&self, address: &str) -> Result<Option<ContactInfo>, EwsError> {
        let address = address.trim();
        if address.is_empty() {
            return Ok(None);
        }
        // The search also finds similar addresses and names: only the same address counts.
        let page = self.find_contacts(0, 25, Some(address)).await?;
        let same = |a: &Option<String>| a.as_deref().is_some_and(|a| a.trim().eq_ignore_ascii_case(address));
        Ok(page.items.into_iter().find(|c| same(&c.email) || same(&c.email2) || same(&c.email3)))
    }

    /// The personal Contacts folder, sorted by name. `query` is an AQS string.
    pub async fn find_contacts(&self, offset: i32, page_size: i32, query: Option<&str>) -> Result<ContactPage, EwsError> {
        let query = query.map(str::trim).filter(|q| !q.is_empty());
        let request = m("FindItem")
            .attr("Traversal", "Shallow")
            .child(
                m("ItemShape").child(t("BaseShape").text("IdOnly")).child(
                    t("AdditionalProperties")
                        .child(field("contacts:DisplayName"))
                        .child(field("contacts:GivenName"))
                        .child(field("contacts:Surname"))
                        .child(field("contacts:CompanyName"))
                        .child(field("contacts:JobTitle"))
                        .child(field("contacts:Department"))
                        .child(indexed_field("contacts:EmailAddress", "EmailAddress1"))
                        .child(email1_smtp_field())
                        .child(indexed_field("contacts:EmailAddress", "EmailAddress2"))
                        .child(indexed_field("contacts:EmailAddress", "EmailAddress3"))
                        .child(indexed_field("contacts:PhoneNumber", "BusinessPhone"))
                        .child(indexed_field("contacts:PhoneNumber", "MobilePhone")),
                ),
            )
            .child(
                m("IndexedPageItemView")
                    .attr("MaxEntriesReturned", page_size.to_string())
                    .attr("Offset", offset.to_string())
                    .attr("BasePoint", "Beginning"),
            )
            .child(m("SortOrder").child(t("FieldOrder").attr("Order", "Ascending").child(field("contacts:DisplayName"))))
            .child(m("ParentFolderIds").child(distinguished_folder("contacts")))
            .opt(query.map(|q| m("QueryString").text(q)));
        let response = self.execute(request, false).await?;
        let root = single(&response)?.get(ns::M, "RootFolder").ok_or_else(|| EwsError::Malformed("RootFolder missing".into()))?;
        let mut items = root
            .get(ns::T, "Items")
            .map(|i| i.elements().map(parse_contact).collect::<Result<Vec<_>, _>>())
            .transpose()?
            .unwrap_or_default();
        self.resolve_legacy_addresses(&mut items).await;
        let count = items.len() as i32;
        let attr = |name: &str| root.attr_value(name).and_then(|v| v.trim().parse::<i32>().ok());
        Ok(ContactPage {
            total_count: attr("TotalItemsInView").unwrap_or(count),
            next_offset: attr("IndexedPagingOffset").unwrap_or(offset + count),
            is_last_page: root.attr_value("IncludesLastItemInRange").and_then(crate::client::parse_bool).unwrap_or(true),
            items,
        })
    }

    /// For contacts whose e-mail 1 is still the Exchange-internal address (saved elsewhere without the SMTP address
    /// alongside): each such address is looked up in the directory once per session and replaced with its SMTP
    /// address; one the directory does not know is dropped, as it is no address to write to.
    async fn resolve_legacy_addresses(&self, items: &mut [ContactInfo]) {
        let mut pending: Vec<String> = Vec::new();
        {
            let known = self.legacy_addresses().lock().unwrap();
            for email in items.iter().filter_map(|i| i.email.as_deref()).filter(|e| is_legacy_address(e)) {
                let key = email.to_lowercase();
                if !known.contains_key(&key) && !pending.iter().any(|p| p.to_lowercase() == key) {
                    pending.push(email.to_owned());
                }
            }
        }
        let found: Vec<(String, Option<String>)> = stream::iter(pending)
            .map(|dn| async move {
                let smtp = self.find_smtp_address(&dn).await;
                (dn.to_lowercase(), smtp)
            })
            .buffer_unordered(LEGACY_LOOKUPS_AT_ONCE)
            .collect()
            .await;
        let mut known = self.legacy_addresses().lock().unwrap();
        known.extend(found);
        for item in items.iter_mut() {
            if let Some(email) = item.email.as_deref()
                && is_legacy_address(email)
            {
                item.email = known.get(&email.to_lowercase()).cloned().flatten();
            }
        }
    }

    async fn find_smtp_address(&self, legacy_address: &str) -> Option<String> {
        let dn = match legacy_address.get(..3) {
            Some(prefix) if prefix.eq_ignore_ascii_case("EX:") => &legacy_address[3..],
            _ => legacy_address,
        };
        // The current legacyExchangeDN matches as EX:; a mailbox moved between organizations keeps its old one as X500.
        for entry in [format!("EX:{dn}"), format!("X500:{dn}")] {
            let request = m("ResolveNames")
                .attr("ReturnFullContactData", "false")
                .attr("SearchScope", "ActiveDirectory")
                .child(m("UnresolvedEntry").text(entry));
            // Not resolvable this way (or not now): try the next form.
            let Ok(response) = self.execute(request, false).await else { continue };
            let address = response_messages(&response)
                .next()
                .and_then(|msg| msg.get(ns::M, "ResolutionSet"))
                .and_then(|set| set.get(ns::T, "Resolution"))
                .and_then(|r| parse_mailbox(r.get(ns::T, "Mailbox")))
                .map(|mb| mb.address);
            if let Some(address) = address.filter(|a| a.contains('@')) {
                return Some(address);
            }
        }
        None
    }

    /// Searches the global address list (company directory). Exchange returns at most 100 matches.
    pub async fn search_directory(&self, text: &str) -> Result<Vec<ContactInfo>, EwsError> {
        let text = text.trim();
        if text.is_empty() {
            return Ok(Vec::new());
        }
        let request = m("ResolveNames")
            .attr("ReturnFullContactData", "true")
            .attr("SearchScope", "ActiveDirectory")
            .child(m("UnresolvedEntry").text(text));
        let response = self.execute(request, false).await?;
        let Some(msg) = resolution_message(&response)? else { return Ok(Vec::new()) };
        let Some(set) = msg.get(ns::M, "ResolutionSet") else { return Ok(Vec::new()) };
        Ok(set
            .all(ns::T, "Resolution")
            .map(|r| {
                let mailbox = parse_mailbox(r.get(ns::T, "Mailbox"));
                let contact = r.get(ns::T, "Contact");
                let phones = contact.and_then(|c| c.get(ns::T, "PhoneNumbers"));
                ContactInfo {
                    item_id: None,
                    display_name: contact
                        .and_then(|c| c.t_str("DisplayName"))
                        .or_else(|| mailbox.as_ref().map(|m| m.display().to_owned()))
                        .unwrap_or_default(),
                    email: mailbox.map(|m| m.address),
                    company: contact.and_then(|c| c.t_str("CompanyName")),
                    job_title: contact.and_then(|c| c.t_str("JobTitle")),
                    department: contact.and_then(|c| c.t_str("Department")),
                    business_phone: entry(phones, "BusinessPhone"),
                    mobile_phone: entry(phones, "MobilePhone"),
                    is_distribution_list: is_group(r.get(ns::T, "Mailbox")),
                    ..ContactInfo::default()
                }
            })
            .collect())
    }

    pub async fn create_contact(&self, contact: &NewContact) -> Result<ItemId, EwsError> {
        let display_name = display_name(contact)?;
        let optional = |name: &str, value: &str| (!value.trim().is_empty()).then(|| t(name).text(value.trim()));
        let email = contact.email.trim();
        let phones: Vec<El> = [("BusinessPhone", &contact.business_phone), ("MobilePhone", &contact.mobile_phone)]
            .into_iter()
            .filter(|(_, v)| !v.trim().is_empty())
            .map(|(k, v)| t("Entry").attr("Key", k).text(v.trim()))
            .collect();
        // Element order follows the EWS schema for ContactItemType (ExtendedProperty is an item field, before them all).
        let item = t("Contact")
            .opt((!email.is_empty()).then(|| email1_smtp_property(email)))
            .child(t("DisplayName").text(display_name))
            .opt(optional("GivenName", &contact.given_name))
            .opt(optional("CompanyName", &contact.company))
            .opt((!email.is_empty()).then(|| t("EmailAddresses").child(t("Entry").attr("Key", "EmailAddress1").text(email))))
            .opt((!phones.is_empty()).then(|| t("PhoneNumbers").children(phones)))
            .opt(optional("Department", &contact.department))
            .opt(optional("JobTitle", &contact.job_title))
            .opt(optional("Surname", &contact.surname));
        let request = m("CreateItem").child(m("SavedItemFolderId").child(distinguished_folder("contacts"))).child(m("Items").child(item));
        let response = self.execute(request, false).await?;
        let msg = single(&response)?;
        parse_item_id(msg.get(ns::M, "Items").and_then(|i| i.elements().next()).and_then(|i| i.get(ns::T, "ItemId")))
    }

    /// Overwrites the editable fields of a personal contact; empty values clear the field.
    pub async fn update_contact(&self, id: &ItemId, contact: &NewContact) -> Result<(), EwsError> {
        let display_name = display_name(contact)?;
        let set = |uri_el: El, value: El| t("SetItemField").child(uri_el).child(t("Contact").child(value));
        let mut updates = vec![set(field("contacts:DisplayName"), t("DisplayName").text(display_name))];
        for (uri, name, value) in [
            ("contacts:GivenName", "GivenName", &contact.given_name),
            ("contacts:Surname", "Surname", &contact.surname),
            ("contacts:CompanyName", "CompanyName", &contact.company),
            ("contacts:JobTitle", "JobTitle", &contact.job_title),
            ("contacts:Department", "Department", &contact.department),
        ] {
            updates.push(if value.trim().is_empty() {
                t("DeleteItemField").child(field(uri))
            } else {
                set(field(uri), t(name).text(value.trim()))
            });
        }
        for (uri, dictionary, key, value) in [
            ("contacts:EmailAddress", "EmailAddresses", "EmailAddress1", &contact.email),
            ("contacts:PhoneNumber", "PhoneNumbers", "BusinessPhone", &contact.business_phone),
            ("contacts:PhoneNumber", "PhoneNumbers", "MobilePhone", &contact.mobile_phone),
        ] {
            updates.push(if value.trim().is_empty() {
                t("DeleteItemField").child(indexed_field(uri, key))
            } else {
                set(indexed_field(uri, key), t(dictionary).child(t("Entry").attr("Key", key).text(value.trim())))
            });
        }
        updates.push(if contact.email.trim().is_empty() {
            t("DeleteItemField").child(email1_smtp_field())
        } else {
            set(email1_smtp_field(), email1_smtp_property(contact.email.trim()))
        });
        let request = m("UpdateItem").attr("ConflictResolution", "AlwaysOverwrite").child(
            m("ItemChanges")
                .child(t("ItemChange").child(item_id_el(&ItemId::new(id.id.clone(), None), "ItemId")).child(t("Updates").children(updates))),
        );
        let response = self.execute(request, false).await?;
        response_messages(&response).try_for_each(|msg| ok(msg).map(|_| ()))
    }

    /// One person in the company directory by e-mail address (or name), with manager, direct reports and photo. None
    /// when the address is not in the directory (external senders).
    pub async fn get_directory_person(&self, address_or_name: &str) -> Result<Option<DirectoryPerson>, EwsError> {
        let trimmed = address_or_name.trim();
        if trimmed.is_empty() {
            return Ok(None);
        }
        // "smtp:" makes Exchange match the address exactly instead of doing an ambiguous name search.
        let has_prefix = trimmed.get(..5).is_some_and(|p| p.eq_ignore_ascii_case("smtp:"));
        let entry_text = if trimmed.contains('@') && !has_prefix { format!("smtp:{trimmed}") } else { trimmed.to_owned() };
        // ContactDataShape AllProperties (Exchange 2010 SP2+) adds ManagerMailbox, DirectReports and the photo.
        let request = m("ResolveNames")
            .attr("ReturnFullContactData", "true")
            .attr("SearchScope", "ActiveDirectory")
            .attr("ContactDataShape", "AllProperties")
            .child(m("UnresolvedEntry").text(entry_text));
        let response = self.execute(request, false).await?;
        let Some(msg) = resolution_message(&response)? else { return Ok(None) };
        // Several matches still come back; the first is the best one.
        let Some(resolution) = msg.get(ns::M, "ResolutionSet").and_then(|s| s.get(ns::T, "Resolution")) else { return Ok(None) };
        let mailbox_el = resolution.get(ns::T, "Mailbox");
        let mailbox = parse_mailbox(mailbox_el);
        let contact = resolution.get(ns::T, "Contact");
        let text = |name: &str| non_empty(contact.and_then(|c| c.t_str(name)));
        let phones = contact.and_then(|c| c.get(ns::T, "PhoneNumbers"));
        let manager = parse_mailbox(contact.and_then(|c| c.get(ns::T, "ManagerMailbox")).and_then(|m| m.get(ns::T, "Mailbox")));
        let photo = contact.and_then(|c| c.t_str("Photo")).filter(|p| !p.is_empty());
        Ok(Some(DirectoryPerson {
            display_name: contact
                .and_then(|c| c.t_str("DisplayName"))
                .or_else(|| mailbox.as_ref().map(|m| m.display().to_owned()))
                .unwrap_or_else(|| address_or_name.to_owned()),
            email: mailbox.map(|m| m.address),
            job_title: text("JobTitle"),
            department: text("Department"),
            company: text("CompanyName"),
            office: text("OfficeLocation"),
            business_phone: entry(phones, "BusinessPhone"),
            mobile_phone: entry(phones, "MobilePhone"),
            manager_name: manager.as_ref().and_then(|m| m.name.clone()).or_else(|| text("Manager")),
            manager_email: manager.map(|m| m.address),
            direct_reports: parse_mailbox_list(contact.and_then(|c| c.get(ns::T, "DirectReports"))),
            photo: photo.and_then(|p| base64::engine::general_purpose::STANDARD.decode(p.trim()).ok()),
            is_distribution_list: is_group(mailbox_el),
        }))
    }

    /// The automatic reply (out of office) that a message from `sending_as` to `address` would get now (Exchange's
    /// MailTips, as Outlook shows them), or None when none is on.
    pub async fn get_automatic_reply(&self, sending_as: &str, address: &str) -> Result<Option<AutomaticReply>, EwsError> {
        let request = mail_tips_request(sending_as, &[address.to_owned()], "OutOfOfficeMessage");
        let response = self.execute(request, false).await?;
        let msg = single(&response)?;
        let descendants = msg.descendants();
        Ok(out_of_office(descendants.into_iter().find(|e| e.local() == "OutOfOffice")))
    }

    /// What Exchange tells `sending_as` about each recipient before sending (MailTips): automatic replies, full
    /// mailboxes, list sizes, outside members, size limits, restrictions and unknown addresses.
    pub async fn get_mail_tips(&self, sending_as: &str, recipients: &[String]) -> Result<Vec<RecipientMailTips>, EwsError> {
        if recipients.is_empty() {
            return Ok(Vec::new());
        }
        let request = mail_tips_request(
            sending_as,
            recipients,
            "OutOfOfficeMessage MailboxFullStatus CustomMailTip ExternalMemberCount TotalMemberCount MaxMessageSize DeliveryRestriction ModerationStatus InvalidRecipient",
        );
        let response = self.execute(request, false).await?;
        let mut tips = Vec::new();
        for msg in response_messages(&response) {
            if msg.attr_value("ResponseClass") == Some("Error") {
                continue;
            }
            let Some(mail_tips) = child(msg, "MailTips") else { continue };
            let address = child(mail_tips, "RecipientAddress").and_then(|r| child(r, "EmailAddress")).map(El::value).unwrap_or_default();
            if address.is_empty() {
                continue;
            }
            let value = |name: &str| child(mail_tips, name).map(El::value);
            let flag = |name: &str| value(name).as_deref().and_then(crate::client::parse_bool).unwrap_or(false);
            let count = |name: &str| value(name).and_then(|v| v.trim().parse::<i32>().ok());
            tips.push(RecipientMailTips {
                address,
                out_of_office: out_of_office(child(mail_tips, "OutOfOffice")),
                mailbox_full: flag("MailboxFull"),
                custom_tip: non_empty(value("CustomMailTip")),
                total_member_count: count("TotalMemberCount"),
                external_member_count: count("ExternalMemberCount"),
                max_message_size: value("MaxMessageSize").and_then(|v| v.trim().parse::<i64>().ok()),
                delivery_restricted: flag("DeliveryRestricted"),
                is_moderated: flag("IsModerated"),
                invalid_recipient: flag("InvalidRecipient"),
            });
        }
        Ok(tips)
    }

    /// The members of a distribution list from the company directory; nested lists are not expanded.
    pub async fn expand_distribution_list(&self, address: &str) -> Result<DistributionListMembers, EwsError> {
        let request = m("ExpandDL").child(m("Mailbox").child(t("EmailAddress").text(address)));
        let response = self.execute(request, false).await?;
        let expansion = single(&response)?.get(ns::M, "DLExpansion");
        let members: Vec<DistributionListMember> = expansion
            .map(|e| {
                e.all(ns::T, "Mailbox")
                    .filter_map(|mb| parse_mailbox(Some(mb)).map(|a| DistributionListMember { address: a, is_group: is_group(Some(mb)) }))
                    .collect()
            })
            .unwrap_or_default();
        let total = expansion.and_then(|e| e.attr_value("TotalItemsInView")).and_then(|v| v.trim().parse().ok());
        Ok(DistributionListMembers { total_count: total.unwrap_or(members.len() as i32), members })
    }
}

#[cfg(test)]
mod tests {
    use crate::fake::{ok_body, FakeEwsServer};
    use crate::model::*;
    use crate::ops::testing::element_names;
    use crate::xml::{ns, El};
    use crate::{EwsError, InputProblem};

    fn all<'a>(e: &'a El, local: &str) -> Vec<&'a El> {
        e.descendants().into_iter().filter(|d| d.is(ns::T, local)).collect()
    }

    const NO_RESULTS: &str = r#"<m:ResolveNamesResponse><m:ResponseMessages><m:ResolveNamesResponseMessage ResponseClass="Error"><m:MessageText>No results were found.</m:MessageText><m:ResponseCode>ErrorNameResolutionNoResults</m:ResponseCode></m:ResolveNamesResponseMessage></m:ResponseMessages></m:ResolveNamesResponse>"#;

    #[tokio::test]
    async fn find_contacts_requests_indexed_fields_and_parses_entries() {
        let server = FakeEwsServer::new();
        server.on(
            "FindItem",
            &ok_body(
                "FindItem",
                r#"<m:RootFolder IndexedPagingOffset="2" TotalItemsInView="2" IncludesLastItemInRange="true"><t:Items>
                  <t:Contact><t:ItemId Id="C1" ChangeKey="c" /><t:DisplayName>Ayşe Kaya</t:DisplayName><t:CompanyName>Şirket</t:CompanyName>
                    <t:EmailAddresses><t:Entry Key="EmailAddress1">ayse@sirket.com</t:Entry></t:EmailAddresses>
                    <t:PhoneNumbers><t:Entry Key="MobilePhone">+90 555 000 00 00</t:Entry></t:PhoneNumbers>
                    <t:JobTitle>Mühendis</t:JobTitle></t:Contact>
                  <t:DistributionList><t:ItemId Id="D1" ChangeKey="c" /><t:DisplayName>Ekip</t:DisplayName></t:DistributionList>
                </t:Items></m:RootFolder>"#,
            ),
        );
        let page = server.client().find_contacts(0, 100, None).await.unwrap();
        let ayse = &page.items[0];
        assert_eq!(ayse.email.as_deref(), Some("ayse@sirket.com"));
        assert_eq!(ayse.mobile_phone.as_deref(), Some("+90 555 000 00 00"));
        assert_eq!(ayse.business_phone, None);
        assert!(!ayse.is_directory_entry());
        assert!(page.items[1].is_distribution_list);
        assert_eq!((page.total_count, page.next_offset, page.is_last_page), (2, 2, true));
        let req = server.request("FindItem");
        assert!(all(&req, "IndexedFieldURI").iter().any(|e| e.attr_value("FieldIndex") == Some("EmailAddress1")));
        assert!(req.get(ns::M, "QueryString").is_none());
    }

    #[tokio::test]
    async fn a_contact_is_found_by_any_of_its_addresses_and_never_by_a_mere_resemblance() {
        let contact = |email1: &str, email2: &str| {
            ok_body(
                "FindItem",
                &format!(
                    r#"<m:RootFolder TotalItemsInView="1" IncludesLastItemInRange="true"><t:Items><t:Contact><t:ItemId Id="C1" ChangeKey="k" />
                      <t:DisplayName>Ali Veli</t:DisplayName><t:EmailAddresses><t:Entry Key="EmailAddress1">{email1}</t:Entry>
                      <t:Entry Key="EmailAddress3">{email2}</t:Entry></t:EmailAddresses></t:Contact></t:Items></m:RootFolder>"#
                ),
            )
        };
        let server = FakeEwsServer::new();
        server.on("FindItem", &contact("ali@is.example", "Ali@ev.example")).on("FindItem", &contact("ali@ev.example.org", ""));
        let client = server.client();
        let found = client.find_contact_by_address(" ali@ev.example ").await.unwrap();
        assert_eq!(found.map(|c| c.display_name).as_deref(), Some("Ali Veli"));
        assert_eq!(client.find_contact_by_address("ali@ev.example").await.unwrap(), None);
        // Nothing to look for: nothing is asked.
        assert_eq!(client.find_contact_by_address("  ").await.unwrap(), None);
        assert_eq!(server.operations().len(), 2);
        let req = &server.requests()[0];
        assert_eq!(req.child_value(ns::M, "QueryString").as_deref(), Some("ali@ev.example"));
        assert!(all(req, "IndexedFieldURI").iter().any(|e| e.attr_value("FieldIndex") == Some("EmailAddress3")));
    }

    #[tokio::test]
    async fn find_contacts_sends_a_trimmed_query() {
        let server = FakeEwsServer::new();
        server.on("FindItem", &ok_body("FindItem", r#"<m:RootFolder><t:Items /></m:RootFolder>"#));
        server.client().find_contacts(0, 100, Some("  ayşe ")).await.unwrap();
        let req = server.request("FindItem");
        assert_eq!(req.child_value(ns::M, "QueryString").as_deref(), Some("ayşe"));
        assert_eq!(element_names(&req).last().map(String::as_str), Some("QueryString"));
    }

    #[tokio::test]
    async fn find_contacts_reads_the_smtp_address_kept_beside_an_exchange_internal_one() {
        let server = FakeEwsServer::new();
        server.on(
            "FindItem",
            &ok_body(
                "FindItem",
                r#"<m:RootFolder IndexedPagingOffset="1" TotalItemsInView="1" IncludesLastItemInRange="true"><t:Items>
                  <t:Contact><t:ItemId Id="C1" ChangeKey="c" />
                    <t:ExtendedProperty><t:ExtendedFieldURI DistinguishedPropertySetId="Address" PropertyId="32900" PropertyType="String" /><t:Value>ayse@sirket.com</t:Value></t:ExtendedProperty>
                    <t:DisplayName>Ayşe Kaya</t:DisplayName>
                    <t:EmailAddresses><t:Entry Key="EmailAddress1">/o=Org/ou=Exchange Administrative Group (FYDIBOHF23SPDLT)/cn=Recipients/cn=ayse</t:Entry></t:EmailAddresses></t:Contact>
                </t:Items></m:RootFolder>"#,
            ),
        );
        let page = server.client().find_contacts(0, 100, None).await.unwrap();
        assert_eq!(page.items[0].email.as_deref(), Some("ayse@sirket.com"));
        assert!(!server.operations().contains(&"ResolveNames".to_string())); // no directory lookup needed
        let req = server.request("FindItem");
        assert!(all(&req, "ExtendedFieldURI").iter().any(|f| f.attr_value("PropertyId") == Some("32900")));
    }

    #[tokio::test]
    async fn find_contacts_looks_up_exchange_internal_addresses_saved_without_smtp() {
        const KNOWN: &str = "/o=Org/ou=Exchange Administrative Group (FYDIBOHF23SPDLT)/cn=Recipients/cn=ayse";
        const GONE: &str = "/o=Org/ou=Exchange Administrative Group (FYDIBOHF23SPDLT)/cn=Recipients/cn=eski";
        let server = FakeEwsServer::new();
        server.on(
            "FindItem",
            &ok_body(
                "FindItem",
                &format!(
                    r#"<m:RootFolder IndexedPagingOffset="3" TotalItemsInView="3" IncludesLastItemInRange="true"><t:Items>
                      <t:Contact><t:ItemId Id="C1" ChangeKey="c" /><t:DisplayName>Ayşe Kaya</t:DisplayName>
                        <t:EmailAddresses><t:Entry Key="EmailAddress1">{KNOWN}</t:Entry></t:EmailAddresses></t:Contact>
                      <t:Contact><t:ItemId Id="C2" ChangeKey="c" /><t:DisplayName>Ayşe Kaya (kopya)</t:DisplayName>
                        <t:EmailAddresses><t:Entry Key="EmailAddress1">{KNOWN}</t:Entry></t:EmailAddresses></t:Contact>
                      <t:Contact><t:ItemId Id="C3" ChangeKey="c" /><t:DisplayName>Eski Çalışan</t:DisplayName>
                        <t:EmailAddresses><t:Entry Key="EmailAddress1">EX:{GONE}</t:Entry></t:EmailAddresses></t:Contact>
                    </t:Items></m:RootFolder>"#
                ),
            ),
        );
        // Lookups run at once, so each answer depends on what was asked.
        for _ in 0..3 {
            server.on_fn("ResolveNames", |req| {
                if req.child_value(ns::M, "UnresolvedEntry") == Some(format!("EX:{KNOWN}")) {
                    r#"<m:ResolveNamesResponse><m:ResponseMessages><m:ResolveNamesResponseMessage ResponseClass="Success"><m:ResponseCode>NoError</m:ResponseCode>
                      <m:ResolutionSet TotalItemsInView="1" IncludesLastItemInRange="true"><t:Resolution>
                        <t:Mailbox><t:Name>Ayşe Kaya</t:Name><t:EmailAddress>ayse@sirket.com</t:EmailAddress><t:RoutingType>SMTP</t:RoutingType></t:Mailbox>
                      </t:Resolution></m:ResolutionSet>
                    </m:ResolveNamesResponseMessage></m:ResponseMessages></m:ResolveNamesResponse>"#
                        .to_owned()
                } else {
                    NO_RESULTS.to_owned()
                }
            });
        }
        let client = server.client();
        let page = client.find_contacts(0, 100, None).await.unwrap();
        assert_eq!(page.items[0].email.as_deref(), Some("ayse@sirket.com"));
        assert_eq!(page.items[1].email.as_deref(), Some("ayse@sirket.com"));
        assert_eq!(page.items[2].email, None);
        // One lookup for the known address; EX: then X500: for the one the directory no longer has.
        let entries: Vec<String> =
            server.requests().iter().filter(|r| r.name == "ResolveNames").filter_map(|r| r.child_value(ns::M, "UnresolvedEntry")).collect();
        assert_eq!(entries.len(), 3);
        assert!(entries.contains(&format!("EX:{KNOWN}")));
        assert!(entries.contains(&format!("X500:{GONE}")));

        // Once per session: the next page asks the directory nothing.
        server.on(
            "FindItem",
            &ok_body(
                "FindItem",
                &format!(
                    r#"<m:RootFolder><t:Items><t:Contact><t:ItemId Id="C1" /><t:EmailAddresses><t:Entry Key="EmailAddress1">{KNOWN}</t:Entry></t:EmailAddresses></t:Contact></t:Items></m:RootFolder>"#
                ),
            ),
        );
        let again = client.find_contacts(0, 100, None).await.unwrap();
        assert_eq!(again.items[0].email.as_deref(), Some("ayse@sirket.com"));
        assert_eq!(server.operations().iter().filter(|o| *o == "ResolveNames").count(), 3);
    }

    #[tokio::test]
    async fn search_directory_parses_full_contact_data() {
        let server = FakeEwsServer::new();
        server.on(
            "ResolveNames",
            r#"<m:ResolveNamesResponse><m:ResponseMessages><m:ResolveNamesResponseMessage ResponseClass="Warning">
              <m:MessageText>Multiple results were found.</m:MessageText><m:ResponseCode>ErrorNameResolutionMultipleResults</m:ResponseCode>
              <m:ResolutionSet TotalItemsInView="1" IncludesLastItemInRange="true"><t:Resolution>
                <t:Mailbox><t:Name>Mehmet Can</t:Name><t:EmailAddress>mehmet@sirket.com</t:EmailAddress><t:RoutingType>SMTP</t:RoutingType><t:MailboxType>Mailbox</t:MailboxType></t:Mailbox>
                <t:Contact><t:DisplayName>Mehmet Can</t:DisplayName><t:EmailAddresses><t:Entry Key="EmailAddress1">SMTP:mehmet@sirket.com</t:Entry></t:EmailAddresses>
                  <t:PhoneNumbers><t:Entry Key="BusinessPhone">1234</t:Entry></t:PhoneNumbers><t:Department>BT</t:Department><t:JobTitle>Uzman</t:JobTitle></t:Contact>
              </t:Resolution></m:ResolutionSet>
            </m:ResolveNamesResponseMessage></m:ResponseMessages></m:ResolveNamesResponse>"#,
        );
        let result = server.client().search_directory("mehmet").await.unwrap();
        assert_eq!(result.len(), 1);
        let r = &result[0];
        assert!(r.is_directory_entry());
        assert_eq!(r.email.as_deref(), Some("mehmet@sirket.com"));
        assert_eq!(r.business_phone.as_deref(), Some("1234"));
        assert_eq!(r.department.as_deref(), Some("BT"));
        assert_eq!(server.request("ResolveNames").attr_value("ReturnFullContactData"), Some("true"));
    }

    #[tokio::test]
    async fn create_contact_writes_fields_in_schema_order() {
        let server = FakeEwsServer::new();
        server.on("CreateItem", &ok_body("CreateItem", r#"<m:Items><t:Contact><t:ItemId Id="N" ChangeKey="c" /></t:Contact></m:Items>"#));
        let id = server
            .client()
            .create_contact(&NewContact {
                given_name: "Zeynep".into(),
                surname: "Ak".into(),
                email: "zeynep@x.com".into(),
                company: "X".into(),
                job_title: "Avukat".into(),
                mobile_phone: "555".into(),
                business_phone: "212".into(),
                ..Default::default()
            })
            .await
            .unwrap();
        assert_eq!(id.id, "N");
        let req = server.request("CreateItem");
        let contact = all(&req, "Contact")[0];
        assert_eq!(
            element_names(contact),
            ["ExtendedProperty", "DisplayName", "GivenName", "CompanyName", "EmailAddresses", "PhoneNumbers", "JobTitle", "Surname"]
        );
        assert_eq!(contact.child_value(ns::T, "DisplayName").as_deref(), Some("Zeynep Ak"));
        // The SMTP address is kept alongside, as Exchange may store e-mail 1 in its internal form.
        let smtp = contact.get(ns::T, "ExtendedProperty").unwrap();
        assert_eq!(smtp.get(ns::T, "ExtendedFieldURI").unwrap().attr_value("PropertyId"), Some("32900"));
        assert_eq!(smtp.child_value(ns::T, "Value").as_deref(), Some("zeynep@x.com"));
        let keys: Vec<_> = contact.get(ns::T, "PhoneNumbers").unwrap().elements().map(|e| e.attr_value("Key").unwrap()).collect();
        assert_eq!(keys, ["BusinessPhone", "MobilePhone"]);
    }

    #[tokio::test]
    async fn a_contact_needs_a_name() {
        let server = FakeEwsServer::new();
        let c = NewContact { given_name: "  ".into(), email: "a@x.com".into(), ..Default::default() };
        assert_eq!(server.client().create_contact(&c).await, Err(EwsError::InvalidInput(InputProblem::NameRequired)));
        assert_eq!(
            server.client().update_contact(&ItemId::new("C1", None), &c).await,
            Err(EwsError::InvalidInput(InputProblem::NameRequired))
        );
        assert!(server.requests().is_empty());
    }

    #[tokio::test]
    async fn updating_a_contact_sets_and_clears_indexed_fields() {
        let server = FakeEwsServer::new();
        server.on("UpdateItem", &ok_body("UpdateItem", "<m:Items />"));
        let c = NewContact {
            given_name: "Ayşe".into(),
            surname: "Kaya".into(),
            email: "ayse@yeni.com".into(),
            mobile_phone: "555".into(),
            ..Default::default()
        };
        server.client().update_contact(&ItemId::new("C1", Some("c".into())), &c).await.unwrap();
        let req = server.request("UpdateItem");
        let updates: Vec<&El> = all(&req, "Updates")[0].elements().collect();
        let set_email: Vec<_> = updates
            .iter()
            .filter(|u| {
                u.local() == "SetItemField"
                    && u.get(ns::T, "IndexedFieldURI").is_some_and(|f| f.attr_value("FieldIndex") == Some("EmailAddress1"))
            })
            .collect();
        assert_eq!(set_email.len(), 1);
        assert_eq!(all(set_email[0], "Entry")[0].value(), "ayse@yeni.com");
        let set_smtp: Vec<_> = updates.iter().filter(|u| u.local() == "SetItemField" && u.get(ns::T, "ExtendedFieldURI").is_some()).collect();
        assert_eq!(set_smtp.len(), 1);
        assert_eq!(all(set_smtp[0], "Value")[0].value(), "ayse@yeni.com");
        assert!(updates.iter().any(|u| u.local() == "DeleteItemField"
            && u.get(ns::T, "IndexedFieldURI").and_then(|f| f.attr_value("FieldIndex")) == Some("BusinessPhone")));
        assert!(updates.iter().any(|u| u.local() == "DeleteItemField"
            && u.get(ns::T, "FieldURI").and_then(|f| f.attr_value("FieldURI")) == Some("contacts:CompanyName")));
        assert_eq!(all(updates[0], "DisplayName")[0].value(), "Ayşe Kaya");
        assert_eq!(all(&req, "ItemId")[0].attr_value("ChangeKey"), None);
    }

    fn person(reports: &str, photo: &str) -> String {
        ok_body(
            "ResolveNames",
            &format!(
                r#"<m:ResolutionSet TotalItemsInView="1" IncludesLastItemInRange="true"><t:Resolution>
                  <t:Mailbox><t:Name>Ayşe Kaya</t:Name><t:EmailAddress>ayse@sirket.com</t:EmailAddress><t:RoutingType>SMTP</t:RoutingType><t:MailboxType>Mailbox</t:MailboxType></t:Mailbox>
                  <t:Contact>
                    <t:DisplayName>Ayşe Kaya</t:DisplayName>
                    <t:CompanyName>Şirket</t:CompanyName>
                    <t:PhoneNumbers><t:Entry Key="BusinessPhone">0312 000 00 00</t:Entry></t:PhoneNumbers>
                    <t:Department>Bilgi Teknolojileri</t:Department>
                    <t:JobTitle>Uzman</t:JobTitle>
                    <t:Manager>Ali Veli</t:Manager>
                    <t:OfficeLocation>B Blok</t:OfficeLocation>
                    <t:ManagerMailbox><t:Mailbox><t:Name>Ali Veli</t:Name><t:EmailAddress>ali@sirket.com</t:EmailAddress></t:Mailbox></t:ManagerMailbox>
                    <t:DirectReports>{reports}</t:DirectReports>
                    <t:Photo>{photo}</t:Photo>
                  </t:Contact>
                </t:Resolution></m:ResolutionSet>"#
            ),
        )
    }

    #[tokio::test]
    async fn directory_lookup_asks_for_all_properties_by_exact_address() {
        let server = FakeEwsServer::new();
        server.on(
            "ResolveNames",
            &person("<t:Mailbox><t:Name>Can Er</t:Name><t:EmailAddress>can@sirket.com</t:EmailAddress></t:Mailbox>", "AQID"),
        );
        let p = server.client().get_directory_person("ayse@sirket.com").await.unwrap().unwrap();
        let req = server.request("ResolveNames");
        assert_eq!(req.attr_value("ContactDataShape"), Some("AllProperties"));
        assert_eq!(req.attr_value("SearchScope"), Some("ActiveDirectory"));
        assert_eq!(req.child_value(ns::M, "UnresolvedEntry").as_deref(), Some("smtp:ayse@sirket.com"));
        assert_eq!(
            (p.display_name.as_str(), p.job_title.as_deref(), p.department.as_deref(), p.office.as_deref(), p.business_phone.as_deref()),
            ("Ayşe Kaya", Some("Uzman"), Some("Bilgi Teknolojileri"), Some("B Blok"), Some("0312 000 00 00"))
        );
        assert_eq!((p.manager_name.as_deref(), p.manager_email.as_deref()), (Some("Ali Veli"), Some("ali@sirket.com")));
        let reports: Vec<_> = p.direct_reports.iter().map(|r| r.address.as_str()).collect();
        assert_eq!(reports, ["can@sirket.com"]);
        assert_eq!(p.photo, Some(vec![1, 2, 3]));
    }

    #[tokio::test]
    async fn a_photo_that_is_not_base64_is_left_out() {
        let server = FakeEwsServer::new();
        server.on("ResolveNames", &person("", "bozuk!"));
        let p = server.client().get_directory_person("smtp:ayse@sirket.com").await.unwrap().unwrap();
        assert_eq!(p.photo, None);
        assert!(p.direct_reports.is_empty());
        assert_eq!(server.request("ResolveNames").child_value(ns::M, "UnresolvedEntry").as_deref(), Some("smtp:ayse@sirket.com"));
    }

    #[tokio::test]
    async fn external_addresses_have_no_directory_entry() {
        let server = FakeEwsServer::new();
        server.on("ResolveNames", NO_RESULTS);
        assert_eq!(server.client().get_directory_person("biri@disari.com").await.unwrap(), None);
    }

    fn mail_tips(out_of_office: &str) -> String {
        format!(
            r#"<m:GetMailTipsResponse ResponseClass="Success"><m:ResponseCode>NoError</m:ResponseCode><m:ResponseMessages>
              <m:MailTipsResponseMessageType ResponseClass="Success"><m:ResponseCode>NoError</m:ResponseCode>
                <m:MailTips>
                  <t:RecipientAddress><t:Name /><t:EmailAddress>ayse@sirket.com</t:EmailAddress><t:RoutingType>SMTP</t:RoutingType></t:RecipientAddress>
                  <t:PendingMailTips />
                  {out_of_office}
                </m:MailTips>
              </m:MailTipsResponseMessageType>
            </m:ResponseMessages></m:GetMailTipsResponse>"#
        )
    }

    #[tokio::test]
    async fn the_automatic_reply_comes_from_mail_tips() {
        let server = FakeEwsServer::new();
        server.on(
            "GetMailTips",
            &mail_tips(
                r#"<t:OutOfOffice><t:ReplyBody><t:Message>&lt;p&gt;5 Aralık'a kadar izindeyim.&lt;/p&gt;</t:Message></t:ReplyBody>
                  <t:Duration><t:StartTime>2026-11-30T08:00:00Z</t:StartTime><t:EndTime>2026-12-05T17:00:00Z</t:EndTime></t:Duration></t:OutOfOffice>"#,
            ),
        );
        server.on("GetMailTips", &mail_tips("<t:OutOfOffice><t:ReplyBody><t:Message /></t:ReplyBody></t:OutOfOffice>"));
        let client = server.client();
        let reply = client.get_automatic_reply("ben@sirket.com", "ayse@sirket.com").await.unwrap().unwrap();
        assert_eq!(reply.message, "<p>5 Aralık'a kadar izindeyim.</p>");
        assert_eq!(reply.end, crate::client::parse_time("2026-12-05T17:00:00Z"));
        let req = server.requests()[0].clone();
        assert_eq!(req.get(ns::M, "SendingAs").and_then(|s| s.child_value(ns::T, "EmailAddress")).as_deref(), Some("ben@sirket.com"));
        let to: Vec<_> = all(req.get(ns::M, "Recipients").unwrap(), "EmailAddress").into_iter().map(El::value).collect();
        assert_eq!(to, ["ayse@sirket.com"]);
        assert_eq!(req.child_value(ns::M, "MailTipsRequested").as_deref(), Some("OutOfOfficeMessage"));
        assert_eq!(client.get_automatic_reply("ben@sirket.com", "ayse@sirket.com").await.unwrap(), None); // no reply set
    }

    #[tokio::test]
    async fn a_distribution_list_expands_to_its_members() {
        let server = FakeEwsServer::new();
        server.on(
            "ExpandDL",
            r#"<m:ExpandDLResponse><m:ResponseMessages><m:ExpandDLResponseMessage ResponseClass="Success"><m:ResponseCode>NoError</m:ResponseCode>
              <m:DLExpansion TotalItemsInView="3" IncludesLastItemInRange="true">
                <t:Mailbox><t:Name>Ayşe Kaya</t:Name><t:EmailAddress>ayse@sirket.com</t:EmailAddress><t:RoutingType>SMTP</t:RoutingType><t:MailboxType>Mailbox</t:MailboxType></t:Mailbox>
                <t:Mailbox><t:Name>Mert Can</t:Name><t:EmailAddress>mert@sirket.com</t:EmailAddress><t:RoutingType>SMTP</t:RoutingType><t:MailboxType>Mailbox</t:MailboxType></t:Mailbox>
                <t:Mailbox><t:Name>Saha Ekibi</t:Name><t:EmailAddress>saha@sirket.com</t:EmailAddress><t:RoutingType>SMTP</t:RoutingType><t:MailboxType>PublicDL</t:MailboxType></t:Mailbox>
              </m:DLExpansion>
            </m:ExpandDLResponseMessage></m:ResponseMessages></m:ExpandDLResponse>"#,
        );
        let list = server.client().expand_distribution_list("ekip@sirket.com").await.unwrap();
        assert_eq!(list.total_count, 3);
        let names: Vec<_> = list.members.iter().map(|m| m.address.display()).collect();
        assert_eq!(names, ["Ayşe Kaya", "Mert Can", "Saha Ekibi"]);
        let groups: Vec<_> = list.members.iter().map(|m| m.is_group).collect();
        assert_eq!(groups, [false, false, true]);
        let req = server.request("ExpandDL");
        assert_eq!(all(&req, "EmailAddress")[0].value(), "ekip@sirket.com");
    }

    const MAIL_TIPS: &str = r#"<m:GetMailTipsResponse ResponseClass="Success"><m:ResponseCode>NoError</m:ResponseCode><m:ResponseMessages>
      <m:MailTipsResponseMessageType ResponseClass="Success"><m:ResponseCode>NoError</m:ResponseCode>
        <m:MailTips>
          <t:RecipientAddress><t:Name /><t:EmailAddress>elif@sirket.com</t:EmailAddress><t:RoutingType>SMTP</t:RoutingType></t:RecipientAddress>
          <t:PendingMailTips />
          <t:OutOfOffice><t:ReplyBody><t:Message>&lt;p&gt;Yıllık izindeyim.&lt;/p&gt;</t:Message></t:ReplyBody>
            <t:Duration><t:StartTime>2026-11-30T08:00:00Z</t:StartTime><t:EndTime>2026-12-05T17:00:00Z</t:EndTime></t:Duration></t:OutOfOffice>
          <t:MailboxFull>true</t:MailboxFull>
          <t:TotalMemberCount>1</t:TotalMemberCount>
          <t:ExternalMemberCount>0</t:ExternalMemberCount>
          <t:MaxMessageSize>10485760</t:MaxMessageSize>
        </m:MailTips>
      </m:MailTipsResponseMessageType>
      <m:MailTipsResponseMessageType ResponseClass="Success"><m:ResponseCode>NoError</m:ResponseCode>
        <m:MailTips>
          <t:RecipientAddress><t:EmailAddress>satis-tum@sirket.com</t:EmailAddress></t:RecipientAddress>
          <t:OutOfOffice><t:ReplyBody><t:Message /></t:ReplyBody></t:OutOfOffice>
          <t:CustomMailTip>Bu liste yalnızca duyurular içindir.</t:CustomMailTip>
          <t:TotalMemberCount>340</t:TotalMemberCount>
          <t:ExternalMemberCount>3</t:ExternalMemberCount>
          <t:DeliveryRestricted>true</t:DeliveryRestricted>
          <t:IsModerated>true</t:IsModerated>
        </m:MailTips>
      </m:MailTipsResponseMessageType>
      <m:MailTipsResponseMessageType ResponseClass="Success"><m:ResponseCode>NoError</m:ResponseCode>
        <m:MailTips>
          <t:RecipientAddress><t:EmailAddress>yok@sirket.com</t:EmailAddress></t:RecipientAddress>
          <t:InvalidRecipient>true</t:InvalidRecipient>
        </m:MailTips>
      </m:MailTipsResponseMessageType>
      <m:MailTipsResponseMessageType ResponseClass="Error"><m:MessageText>x</m:MessageText><m:ResponseCode>ErrorInternalServerError</m:ResponseCode></m:MailTipsResponseMessageType>
    </m:ResponseMessages></m:GetMailTipsResponse>"#;

    #[tokio::test]
    async fn reads_every_tip_for_every_recipient() {
        let server = FakeEwsServer::new();
        server.on("GetMailTips", MAIL_TIPS);
        let tips = server
            .client()
            .get_mail_tips("ben@sirket.com", &["elif@sirket.com".into(), "satis-tum@sirket.com".into(), "yok@sirket.com".into()])
            .await
            .unwrap();
        let req = server.request("GetMailTips");
        assert_eq!(all(&req, "Mailbox").len(), 3);
        assert!(req.child_value(ns::M, "MailTipsRequested").unwrap().contains("ExternalMemberCount"));
        assert_eq!(tips.len(), 3); // the error message is skipped
        let elif = &tips[0];
        assert_eq!(elif.address, "elif@sirket.com");
        assert_eq!(elif.out_of_office.as_ref().unwrap().message, "<p>Yıllık izindeyim.</p>");
        assert!(elif.mailbox_full);
        assert_eq!(elif.max_message_size, Some(10485760));
        let list = &tips[1];
        assert_eq!(list.out_of_office, None);
        assert_eq!((list.total_member_count, list.external_member_count), (Some(340), Some(3)));
        assert_eq!(list.custom_tip.as_deref(), Some("Bu liste yalnızca duyurular içindir."));
        assert!(list.delivery_restricted && list.is_moderated);
        assert!(tips[2].invalid_recipient);
    }

    #[tokio::test]
    async fn mail_tips_reads_out_of_office_and_limits() {
        let server = FakeEwsServer::new();
        server.on("GetMailTips", MAIL_TIPS);
        let tips = server.client().get_mail_tips("ben@sirket.com", &["elif@sirket.com".into(), "yok@sirket.com".into()]).await.unwrap();
        assert!(tips[0].out_of_office.as_ref().unwrap().start.is_some());
        assert_eq!(tips[0].max_message_size, Some(10485760));
        assert!(!tips[0].invalid_recipient);
        assert!(tips[2].invalid_recipient);
        assert_eq!(tips[2].total_member_count, None);
    }

    #[tokio::test]
    async fn no_recipients_asks_nothing() {
        let server = FakeEwsServer::new();
        assert!(server.client().get_mail_tips("ben@sirket.com", &[]).await.unwrap().is_empty());
        assert!(server.client().search_directory("  ").await.unwrap().is_empty());
        assert_eq!(server.client().get_directory_person(" ").await.unwrap(), None);
        assert!(server.requests().is_empty());
    }
}
