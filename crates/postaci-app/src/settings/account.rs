//! The Account section (C# `SettingsPage.xaml` AccountSection): the account with its picture and "Oturumu kapat",
//! the saved password, and the server with a copy button.

use super::Ctx;
use crate::contacts::card::CopyButton;
use crate::icons::Icon;
use crate::mail::row::Avatar;
use crate::pages::Shared;
use dioxus::prelude::*;
use postaci_core::settings_page::layout::CardId;
use postaci_core::settings_view::SettingsViewModel;
use postaci_core::strings::{text, S};
use std::sync::Arc;

/// The account, its picture where the other cards have their icon.
#[component]
pub fn AccountCard(settings: Shared<SettingsViewModel>) -> Element {
    let photos = use_hook(|| Shared(Arc::new(settings.session().photos.clone())));
    let (email, name, description) = (settings.account_email(), settings.account_name(), settings.account_description());
    let anchor = super::search::card_anchor(CardId::Account);
    rsx! {
        div { id: "{anchor}", class: "scard account", "aria-label": "{email}", "aria-description": "{description}",
            Avatar { name, color_key: email.clone(), address: Some(email.clone()), photos: Some(photos), size: 32 }
            div { class: "sct",
                span { class: "account-email", "{email}" }
                small { "{description}" }
            }
            div { class: "sctl",
                button { class: "btn", onclick: move |_| settings.sign_out(),
                    Icon { name: "log-out", size: 14 }
                    span { {text(S::Settings_SignOut)} }
                }
            }
        }
    }
}

/// "Sil" beside a saved password; nothing when there is none.
pub fn password(ctx: &Ctx) -> Option<Element> {
    if !ctx.settings.has_saved_password() {
        return None;
    }
    let vm = ctx.settings.clone();
    Some(rsx! {
        button { class: "btn", title: text(S::Settings_ForgetPassword), "aria-label": text(S::Settings_ForgetPassword),
            onclick: move |_| vm.forget_password(), {text(S::Common_Delete)} }
    })
}

/// The server's address, selectable, and the copy button.
pub fn server(ctx: &Ctx) -> Element {
    let url = ctx.settings.server_url();
    rsx! {
        span { class: "server-url selectable", "{url}" }
        CopyButton { value: url.clone() }
    }
}
