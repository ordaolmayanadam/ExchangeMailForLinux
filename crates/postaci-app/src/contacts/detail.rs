//! The selected contact (C# `ContactsPage.xaml`'s `DetailPane`): the actions in one line (E-posta, Dosya gönder,
//! Toplantı, Kişilerime ekle for a directory entry; then Düzenle and Sil for your own), and a card up to 640 px of
//! content: the photo (72 px), name, title, department and company, the address and phones, then what the directory
//! adds, as on a person card. A name there opens that person here.

use super::card::{CardActions, CopyButton, PersonCard};
use crate::icons::Icon;
use crate::mail::row::Avatar;
use crate::pages::Shared;
use dioxus::prelude::*;
use postaci_core::contacts::card::{CardOptions, PersonCardViewModel};
use postaci_core::contacts::item::ContactItem;
use postaci_core::contacts::view_model::{ContactsState, ContactsViewModel};
use postaci_core::session::DirectoryPhotos;
use postaci_core::strings::{text, S};
use postaci_ews::model::MailboxAddress;
use postaci_ews::ops::folders::INBOX_FOLDER;
use std::rc::Rc;
use std::sync::Arc;

#[component]
pub fn ContactDetail(
    contacts: Shared<ContactsViewModel>,
    state: Rc<ContactsState>,
    photos: Option<Shared<DirectoryPhotos>>,
    actions: CardActions,
    on_edit: EventHandler<()>,
) -> Element {
    let card = use_hook(|| Shared(Arc::new(PersonCardViewModel::new(contacts.session().clone()))));
    // The directory's part follows the selection: loaded for an address, none without one.
    let mailbox = state.selected_item().and_then(ContactItem::mailbox);
    let loads = card.clone();
    use_effect(use_reactive!(|mailbox| {
        if let Some(person) = mailbox {
            let card = loads.clone();
            // The page shows your contacts itself.
            let options = CardOptions { mail_folders: vec![INBOX_FOLDER.to_owned()], looks_in_contacts: false, ..CardOptions::default() };
            spawn(async move { card.load_with(person, options).await });
        }
    }));

    let Some(item) = state.selected_item() else {
        return rsx! {
            div { class: "empty",
                div { class: "empty-tile", Icon { name: "users", size: 28 } }
                span { class: "muted", {text(S::Contacts_SelectContact)} }
            }
        };
    };
    let can_send = state.can_send_mail();
    let target = item.mailbox();
    let send = move |handler: EventHandler<MailboxAddress>| {
        let target = target.clone();
        move |_| {
            if let Some(person) = target.clone() {
                handler.call(person);
            }
        }
    };
    let (name, title, organization) = (item.display_name(), item.job_title().to_owned(), item.organization());
    let email = item.email().unwrap_or_default().to_owned();
    let email_label = format!("{}, {email}", text(S::Common_Email));
    let (business, mobile) = (item.business_phone().to_owned(), item.mobile_phone().to_owned());
    let (business_uri, mobile_uri) = (item.business_phone_uri(), item.mobile_phone_uri());
    rsx! {
        div { class: "cd-bar ct-bar", role: "toolbar", "aria-label": text(S::Contacts_DetailPane),
            button { id: "ct-mail", class: "btn ghost", disabled: !can_send, onclick: send(actions.mail),
                Icon { name: "mail", size: 16 } span { {text(S::Contacts_SendEmailShort)} } }
            button { id: "ct-file", class: "btn ghost", disabled: !can_send, onclick: send(actions.send_file),
                Icon { name: "paperclip", size: 16 } span { {text(S::Person_SendFile)} } }
            button { id: "ct-meeting", class: "btn ghost", disabled: !can_send, onclick: send(actions.schedule),
                Icon { name: "calendar-days", size: 16 } span { {text(S::Contacts_Meeting)} } }
            if item.is_directory_entry() {
                button { id: "ct-add", class: "btn ghost", disabled: !state.can_add_to_contacts(),
                    onclick: { let c = contacts.clone(); move |_| { let c = c.clone(); spawn(async move { c.add_to_contacts().await }); } },
                    Icon { name: "user-plus", size: 16 } span { {text(S::Contacts_AddToMine)} } }
            }
            if !state.is_directory() {
                span { class: "bar-sep", role: "separator" }
                button { id: "ct-edit", class: "btn ghost", disabled: !state.can_edit(), onclick: move |_| on_edit.call(()),
                    Icon { name: "pencil", size: 16 } span { {text(S::Common_Edit)} } }
                button { id: "ct-delete", class: "btn ghost", disabled: !state.can_delete(),
                    onclick: { let c = contacts.clone(); move |_| { let c = c.clone(); spawn(async move { c.delete().await }); } },
                    Icon { name: "trash", size: 16 } span { {text(S::Common_Delete)} } }
            }
        }
        div { class: "ct-scroll",
            div { class: "ct-card",
                div { class: "ct-head",
                    Avatar { name: name.clone(), color_key: item.avatar_key(), address: item.photo_address(), photos, size: 72 }
                    div { class: "ct-names",
                        span { class: "ct-name", "{name}" }
                        if !title.is_empty() { span { class: "ct-title", "{title}" } }
                        if !organization.is_empty() { span { class: "pc-secondary ct-org", "{organization}" } }
                    }
                }
                if item.has_contact_details() {
                    div { class: "ct-divider" }
                    div { class: "ct-lines",
                        if !email.is_empty() {
                            div { class: "pc-line",
                                span { class: "pc-icon", Icon { name: "mail", size: 16 } }
                                span { class: "ct-value", "aria-label": "{email_label}", "{email}" }
                                CopyButton { value: email.clone() }
                            }
                        }
                        if !business.is_empty() {
                            ContactPhone { icon: "phone", number: business, uri: business_uri, label: text(S::Contacts_BusinessPhone), short: text(S::Contacts_BusinessShort) }
                        }
                        if !mobile.is_empty() {
                            ContactPhone { icon: "smartphone", number: mobile, uri: mobile_uri, label: text(S::Contacts_MobilePhone), short: text(S::Contacts_MobileShort) }
                        }
                    }
                }
                if item.has_email() {
                    PersonCard { card: card.clone(), photos: None, actions: Some(actions), embedded: true,
                        on_open: { let c = contacts.clone(); move |person: MailboxAddress| {
                            let c = c.clone();
                            spawn(async move { c.show_person(&person).await });
                        } } }
                }
            }
        }
    }
}

/// A phone line: the number as a link that calls it, its kind faintly after it ("İş", "Cep").
#[component]
fn ContactPhone(icon: &'static str, number: String, uri: Option<String>, label: &'static str, short: &'static str) -> Element {
    rsx! {
        div { class: "pc-line",
            span { class: "pc-icon", Icon { name: icon, size: 16 } }
            if let Some(uri) = uri {
                a { class: "ct-value pc-phone", href: "{uri}", "aria-label": "{label}, {number}", "{number}" }
            } else {
                span { class: "ct-value", "aria-label": "{label}, {number}", "{number}" }
            }
            span { class: "ct-kind", "aria-hidden": "true", "{short}" }
        }
    }
}
