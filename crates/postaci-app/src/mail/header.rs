//! The open message's header (C# `MailPage.xaml` above the body): the subject (with the importance mark) and, while
//! bodies are shown dark, "Açık arka plan"; for a conversation its message count and "Tümünü aç"; for a single
//! message the sender's picture (40 px), name, address and date, then To and Cc.

use crate::contacts::card::use_card_host;
use crate::icons::Icon;
use crate::mail::row::Avatar;
use crate::pages::Shared;
use chrono::Local;
use dioxus::prelude::*;
use postaci_core::format::mail_format::shown_recipients;
use postaci_core::mail::items::MessageDetailViewModel;
use postaci_core::mail::main::MainViewModel;
use postaci_core::session::DirectoryPhotos;
use postaci_core::strings::{fmt, text, S};
use postaci_ews::model::MailboxAddress;

/// A recipient line (C# `FillAddresses`): each name opens the person's card, "; " between them. A long list shows its
/// first names and "ve {n} kişi daha", which shows the rest.
#[component]
pub fn RecipientLinks(people: Vec<MailboxAddress>, id: String) -> Element {
    let host = use_card_host();
    // The list "ve n kişi daha" was clicked on; another message's list starts short again.
    let mut opened = use_signal(|| None::<Vec<MailboxAddress>>);
    let all = opened.read().as_ref() == Some(&people);
    let shown = if all { people.len() } else { shown_recipients(people.len()) };
    let rest = people.clone();
    rsx! {
        for (i, person) in people.iter().take(shown).enumerate() {
            if i > 0 { "; " }
            button { class: "name-link", id: "card-{id}-{i}",
                onclick: {
                    let (person, anchor) = (person.clone(), format!("card-{id}-{i}"));
                    move |_| if let Some(host) = host { host.open(person.clone(), anchor.clone(), true) }
                },
                "{person.display()}"
            }
        }
        if shown < people.len() {
            " "
            button { class: "name-link more-people", onclick: move |_| opened.set(Some(rest.clone())),
                {fmt(S::Mail_MoreRecipients, &[&(people.len() - shown)])} }
        }
    }
}

#[component]
pub fn MessageHeader(
    mail: Shared<MainViewModel>,
    detail: MessageDetailViewModel,
    photos: Option<Shared<DirectoryPhotos>>,
    /// Bodies are shown dark: the "Açık arka plan" button shows.
    body_dark: bool,
    light: bool,
    on_light: EventHandler<bool>,
) -> Element {
    let now = Local::now();
    let (name, address) = (detail.from_name().to_owned(), detail.from_address().to_owned());
    let host = use_card_host();
    let from = detail.detail.from.clone();
    let sender = from.clone();
    let open_sender = move || {
        if let (Some(host), Some(person)) = (host, sender.clone()) {
            host.open(person, "card-from", true);
        }
    };
    rsx! {
        div { class: "msg-head",
            div { class: "subject-line",
                if detail.is_high_importance() {
                    span { class: "importance", title: text(S::Mail_HighImportance), Icon { name: "important", size: 16 } }
                }
                h2 { class: "subject", "{detail.header_subject()}" }
                if body_dark {
                    button { class: if light { "btn toggle on" } else { "btn toggle" }, "aria-pressed": if light { "true" } else { "false" },
                        title: text(S::Mail_LightBackground), onclick: move |_| on_light.call(!light),
                        Icon { name: "contrast", size: 14 } span { class: "light-label", {text(S::Mail_LightBackground)} } }
                }
            }
            if detail.is_thread() {
                div { class: "thread-line",
                    small { "{detail.thread_text()}" }
                    if detail.can_expand_thread() {
                        button { class: "link small", onclick: { let m = mail.clone(); move |_| m.expand_thread() }, {text(S::Mail_ExpandAll)} }
                    }
                }
            } else {
                div { class: "sender",
                    // The picture opens the sender's card too; the name is the button screen readers and keys use.
                    span { class: "av-link", "aria-hidden": "true", onclick: { let open = open_sender.clone(); move |_| open() },
                        Avatar { name: name.clone(), color_key: detail.avatar_key().to_owned(),
                            address: (!address.is_empty()).then(|| address.clone()), photos: photos.clone(), size: 40 }
                    }
                    div { class: "sender-text",
                        div { class: "from-line",
                            if from.is_some() {
                                button { class: "name-link from-name", id: "card-from", onclick: { let open = open_sender.clone(); move |_| open() }, b { "{name}" } }
                            } else {
                                b { class: "from-name", "{name}" }
                            }
                            if !address.is_empty() && address != name { span { class: "from-address", "{address}" } }
                            small { class: "from-date", title: "{detail.date_text(&Local)}", "{detail.header_date_text(&now)}" }
                        }
                        div { class: "to-line", small { class: "label", {text(S::Mail_ToLabel)} }
                            small { RecipientLinks { people: detail.detail.to.clone(), id: "to" } } }
                        if detail.has_cc() {
                            div { class: "to-line", small { class: "label", {text(S::Mail_CcLabel)} }
                                small { RecipientLinks { people: detail.detail.cc.clone(), id: "cc" } } }
                        }
                    }
                }
            }
        }
    }
}
