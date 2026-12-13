//! Draws a page to a static HTML file with the app's CSS and palette, to look at the layout in a browser without the
//! window (the window cannot be captured from WSLg). Uses the demo mailbox only.
//! `cargo run -p postaci-app --example preview -- login|mail light|dark out.html [error|conv|search|offline|empty|multi|att|remote]`
//! Turkish unless `POSTACI_LANG=en`.

use dioxus::prelude::*;
use postaci_app::pages::login::LoginPage;
use postaci_app::pages::Shared;
use postaci_app::theme::ThemeRoot;
use postaci_app::mail::MailPage;
use postaci_core::clock::Clock;
use postaci_core::mail::main::MainViewModel;
use postaci_core::preferences::AppTheme;
use postaci_core::session::MailSession;
use postaci_core::settings::AccountSettings;
use postaci_core::login::LoginViewModel;
use postaci_core::settings::{MemoryCredentialStore, SettingsStore};
use postaci_core::theme::default_palette;
use postaci_demo::{DemoLogin, DemoMailbox, DemoOptions, DemoTransport, EWS_URL};
use std::sync::Arc;

#[derive(Props, Clone, PartialEq)]
struct Root {
    page: String,
    dark: bool,
    login: Shared<LoginViewModel>,
    mail: Option<Shared<MainViewModel>>,
}

#[allow(non_snake_case)]
fn Preview(root: Root) -> Element {
    rsx! {
        ThemeRoot { palette: default_palette().clone(), dark: root.dark,
            div { class: "tb", span { class: "logo" } span { class: "name", "Postacı" } }
            if let Some(mail) = root.mail.clone() {
                div { class: "shell", div { class: "page-area", div { class: "page-host", MailPage { mail } } } }
            } else {
                LoginPage { vm: root.login.clone(), on_connected: |_| {} }
            }
        }
    }
}

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (language, culture) = postaci_app::session::interface_locale(&std::env::var("POSTACI_LANG").unwrap_or_default(), Some("tr_TR.UTF-8"), None);
    postaci_core::strings::set_language(language);
    postaci_core::format::set_culture(culture);
    let page = args.first().cloned().unwrap_or_else(|| "login".into());
    let dark = args.get(1).is_some_and(|t| t == "dark");
    let out = args.get(2).cloned().unwrap_or_else(|| "preview.html".into());
    let dir = std::env::temp_dir().join("postaci-preview");
    let demo = DemoTransport::new(DemoMailbox::new(postaci_core::strings::language(), chrono::Local::now()));
    let login = LoginViewModel::new(
        SettingsStore::new(dir),
        Arc::new(MemoryCredentialStore::default()),
        Arc::new(DemoLogin::new(demo, DemoOptions::default())),
        Clock::system(),
    );
    if let Some(state) = args.get(3) {
        // "error": the refused password, as the page shows it.
        if state == "error" {
            login.set_email("deniz.kaya@kuzeylojistik.example");
            login.set_password(secrecy::SecretString::from("yanlis"));
            tokio::time::pause();
            let connecting = login.connect();
            tokio::pin!(connecting);
            loop {
                tokio::select! { _ = &mut connecting => break, _ = tokio::time::sleep(std::time::Duration::from_secs(1)) => {} }
            }
        }
    }
    let mail = if page == "mail" { Some(Shared(Arc::new(mail_page(args.get(3).map(String::as_str)).await))) } else { None };
    // The page reads the theme from the preferences (the window has no desktop scheme here).
    if let Some(mail) = &mail {
        let theme = if dark { AppTheme::Dark } else { AppTheme::Light };
        mail.session().preferences.update(|p| p.theme = theme);
    }
    let mut dom = VirtualDom::new_with_props(Preview, Root { page, dark, login: Shared(Arc::new(login)), mail });
    dom.rebuild_in_place();
    let body = dioxus_ssr::render(&dom);
    let html = format!(
        "<!DOCTYPE html><html><head><meta charset=\"utf-8\"><style>{}{}</style></head><body><div id=\"main\">{body}</div></body></html>",
        postaci_app::font::font_face_css(),
        postaci_app::APP_CSS
    );
    std::fs::write(&out, html).unwrap();
    println!("{out}");
}

/// The demo mailbox signed in, its inbox loaded and a message open; `state` sets up another look of the page.
async fn mail_page(state: Option<&str>) -> MainViewModel {
    let demo = DemoTransport::new(DemoMailbox::new(postaci_core::strings::language(), chrono::Local::now()));
    let options = DemoOptions { offline_after: None, incoming_every: None };
    let me = demo.mailbox().me.address.clone();
    let account = AccountSettings { email: me, ews_url: EWS_URL.into(), ..AccountSettings::default() };
    let session = MailSession::new(demo.client_with(&options), account, Default::default(), Clock::system());
    let mail = MainViewModel::new(Arc::new(session));
    mail.initialize().await;
    settle(&mail).await;
    match state {
        Some("conv") => {
            mail.set_conversation_view(true);
            settle(&mail).await;
            let first = mail.state().read(|s| s.messages.iter().find(|m| m.can_expand()).map(|m| m.key()));
            if let Some(key) = first {
                mail.toggle_conversation(&key).await;
                mail.select_message(Some(&key));
            }
        }
        Some("search") => mail.search("rapor").await,
        Some("offline") => mail.set_reachable(false),
        Some("empty") => {}
        Some("multi") => {
            let keys: Vec<String> = mail.state().read(|s| s.messages.iter().take(3).map(|m| m.key()).collect());
            mail.set_selection(&keys);
        }
        // The first message with attachments, or with remote pictures held back.
        Some(wanted @ ("att" | "remote")) => {
            let keys: Vec<String> = mail.state().read(|s| s.messages.iter().map(|m| m.key()).collect());
            for key in keys {
                mail.select_message(Some(&key));
                settle(&mail).await;
                let found = mail.state().read(|s| {
                    s.current.as_ref().is_some_and(|c| if wanted == "att" { c.has_several_attachments() } else { c.show_remote_content_banner() })
                });
                if found {
                    break;
                }
            }
        }
        _ => {
            let key = mail.state().read(|s| s.messages.get(1).map(|m| m.key()));
            mail.select_message(key.as_deref());
        }
    }
    settle(&mail).await;
    mail
}

/// Until the page has stopped loading (the demo answers at once; its loads run as tasks).
async fn settle(mail: &MainViewModel) {
    for _ in 0..200 {
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        if mail.state().read(|s| !s.is_loading_list && !s.is_loading_message) {
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
            return;
        }
    }
}
