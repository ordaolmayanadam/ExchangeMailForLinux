//! The open message's header (C# `MailPage.xaml` above the body): the subject (with the importance mark) and, while
//! bodies are shown dark, "Açık arka plan"; for a conversation its message count and "Tümünü aç"; for a single
//! message the sender's picture (40 px), name, address and date, then To and Cc.

use crate::icons::Icon;
use crate::mail::row::Avatar;
use crate::pages::Shared;
use chrono::Local;
use dioxus::prelude::*;
use postaci_core::mail::items::MessageDetailViewModel;
use postaci_core::mail::main::MainViewModel;
use postaci_core::session::DirectoryPhotos;
use postaci_core::strings::{text, S};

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
                    Avatar { name: name.clone(), color_key: detail.avatar_key().to_owned(),
                        address: (!address.is_empty()).then(|| address.clone()), photos: photos.clone(), size: 40 }
                    div { class: "sender-text",
                        div { class: "from-line",
                            b { class: "from-name", "{name}" }
                            if !address.is_empty() && address != name { span { class: "from-address", "{address}" } }
                            small { class: "from-date", title: "{detail.date_text(&Local)}", "{detail.header_date_text(&now)}" }
                        }
                        div { class: "to-line", small { class: "label", {text(S::Mail_ToLabel)} } small { "{detail.to_text()}" } }
                        if detail.has_cc() {
                            div { class: "to-line", small { class: "label", {text(S::Mail_CcLabel)} } small { "{detail.cc_text()}" } }
                        }
                    }
                }
            }
        }
    }
}
