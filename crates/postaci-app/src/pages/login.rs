//! The sign-in page (C# `LoginPage.xaml`): a 460 px card with the e-mail address, the user name (optional), the
//! password with its Caps Lock warning, "Remember password", the server address behind a link, the error, the steps
//! while connecting, and Connect / Cancel. Enter in a field connects. A saved account with its password in the keyring
//! connects by itself.

use super::Shared;
use crate::bind::use_model;
use crate::icons::{svg, Icon};
use dioxus::prelude::*;
use postaci_core::app_info;
use postaci_core::login::{LoginEvent, LoginViewModel};
use postaci_core::session::MailSession;
use postaci_core::strings::{text, S};
use secrecy::{ExposeSecret, SecretString};

#[component]
pub fn LoginPage(vm: Shared<LoginViewModel>, on_connected: EventHandler<Shared<MailSession>>) -> Element {
    let state = use_model(vm.state());
    let mut caps_lock = use_signal(|| false);
    let listening = vm.clone();
    use_hook(move || {
        let mut events = listening.events();
        spawn(async move {
            while let Some(event) = crate::bind::next_event(&mut events).await {
                let LoginEvent::Connected(session) = event;
                on_connected.call(Shared(session));
            }
        });
        if listening.can_auto_connect() {
            let vm = listening.clone();
            spawn(async move { vm.connect().await });
        }
    });
    let connect = {
        let vm = vm.clone();
        move || {
            let vm = vm.clone();
            spawn(async move { vm.0.connect().await });
        }
    };
    let on_enter = {
        let connect = connect.clone();
        move |e: KeyboardEvent| {
            if e.key() == Key::Enter {
                connect();
            }
        }
    };
    let idle = state.is_idle();
    // The keyring's password fills the field once; after that the field is the user's.
    let initial_password = state.password.expose_secret().to_owned();
    let (vm1, vm2, vm3, vm4, vm5, vm6, vm7) = (vm.clone(), vm.clone(), vm.clone(), vm.clone(), vm.clone(), vm.clone(), vm.clone());
    let (on_enter1, on_enter2, on_enter3) = (on_enter.clone(), on_enter.clone(), on_enter.clone());
    rsx! {
        div { class: "login-page",
            div { class: "login-card pane",
                div { class: "login-head",
                    span { class: "login-logo", dangerous_inner_html: svg("mail", 22) }
                    h1 { "{app_info::NAME}" }
                }
                p { class: "muted", {text(S::Login_Intro)} }

                label { class: "field",
                    span { class: "field-label", {text(S::Login_EmailAddress)} }
                    input { r#type: "email", autocomplete: "username", disabled: !idle, value: "{state.email}",
                        placeholder: text(S::Login_EmailPlaceholder), autofocus: state.email.is_empty(),
                        oninput: move |e| vm1.set_email(&e.value()), onkeydown: on_enter1 }
                }
                label { class: "field",
                    span { class: "field-label", {text(S::Login_UserName)} " " span { class: "muted", {text(S::Login_Optional)} } }
                    input { r#type: "text", disabled: !idle, value: "{state.user_name}",
                        placeholder: "{state.user_name_placeholder()}", "aria-description": text(S::Login_UserNameHint),
                        oninput: move |e| vm2.set_user_name(&e.value()), onkeydown: on_enter2 }
                    span { class: "field-hint muted", {text(S::Login_UserNameHint)} }
                }
                div { class: "field",
                    label { r#for: "password", class: "field-label", {text(S::Login_Password)} }
                    input { id: "password", r#type: "password", autocomplete: "current-password", disabled: !idle,
                        initial_value: "{initial_password}", autofocus: !state.email.is_empty(),
                        oninput: move |e| vm3.set_password(SecretString::from(e.value())),
                        onkeydown: move |e: KeyboardEvent| {
                            caps_lock.set(e.modifiers().contains(Modifiers::CAPS_LOCK));
                            on_enter3(e);
                        },
                        onkeyup: move |e: KeyboardEvent| caps_lock.set(e.modifiers().contains(Modifiers::CAPS_LOCK)),
                        onblur: move |_| caps_lock.set(false) }
                    if caps_lock() {
                        div { class: "field-warning", role: "status", Icon { name: "triangle-alert", size: 12 } {text(S::Login_CapsLock)} }
                    }
                    if let Some(error) = &state.password_error {
                        div { class: "field-error", role: "alert", Icon { name: "info", size: 12 } "{error}" }
                    }
                }
                label { class: "check",
                    input { r#type: "checkbox", checked: state.remember_password, disabled: !idle || !state.remember_available,
                        onchange: move |e| vm4.set_remember_password(e.checked()) }
                    span {
                        span { {text(S::Login_RememberPassword)} }
                        span { class: "field-hint muted",
                            {state.remember_unavailable_text().unwrap_or(text(S::Login_RememberPasswordHint))}
                        }
                    }
                }
                if !state.show_server_field {
                    button { class: "link", disabled: !idle, onclick: move |_| vm5.show_server(),
                        Icon { name: "globe", size: 14 } {text(S::Login_EnterServer)} }
                } else {
                    label { class: "field",
                        span { class: "field-label", {text(S::Login_EwsUrl)} }
                        input { r#type: "url", disabled: !idle, value: "{state.ews_url}", placeholder: text(S::Login_EwsUrlPlaceholder),
                            oninput: move |e| vm6.set_ews_url(&e.value()), onkeydown: on_enter }
                        span { class: "field-hint muted", {text(S::Login_EwsUrlHint)} }
                        if let Some(error) = &state.server_error {
                            div { class: "field-error", role: "alert", Icon { name: "info", size: 12 } "{error}" }
                        }
                    }
                }
                if let Some(error) = &state.error_message {
                    div { class: "bar error", role: "alert", "{error}" }
                }
                if state.is_busy {
                    div { class: "steps", role: "status",
                        if state.show_server_step() {
                            div { class: "step",
                                if state.is_finding_server { span { class: "spinner" } }
                                if state.server_found { span { class: "ok", Icon { name: "check", size: 14 } } }
                                span { "{state.server_step_text()}" }
                            }
                        }
                        if let Some(connecting) = &state.connecting_text {
                            div { class: "step", span { class: "spinner" } span { "{connecting}" } }
                        }
                    }
                    button { class: "btn wide", onclick: move |_| vm7.cancel(), {text(S::Login_Cancel)} }
                } else {
                    button { class: "btn accent wide", onclick: move |_| connect(), {text(S::Login_Connect)} }
                }
            }
        }
    }
}
