//! Draws a page to a static HTML file with the app's CSS and palette, to look at the layout in a browser without the
//! window (the window cannot be captured from WSLg). Uses the demo mailbox only.
//! `cargo run -p postaci-app --example preview -- login|mail light|dark out.html`

use dioxus::prelude::*;
use postaci_app::pages::login::LoginPage;
use postaci_app::pages::Shared;
use postaci_app::theme::ThemeRoot;
use postaci_core::clock::Clock;
use postaci_core::login::LoginViewModel;
use postaci_core::settings::{MemoryCredentialStore, SettingsStore};
use postaci_core::theme::default_palette;
use postaci_demo::{DemoLogin, DemoMailbox, DemoOptions, DemoTransport};
use std::sync::Arc;

#[derive(Props, Clone, PartialEq)]
struct Root {
    page: String,
    dark: bool,
    login: Shared<LoginViewModel>,
}

#[allow(non_snake_case)]
fn Preview(root: Root) -> Element {
    rsx! {
        ThemeRoot { palette: default_palette().clone(), dark: root.dark,
            div { class: "tb", span { class: "logo" } span { class: "name", "Postacı" } }
            if root.page == "login" {
                LoginPage { vm: root.login.clone(), on_connected: |_| {} }
            }
        }
    }
}

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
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
    let mut dom = VirtualDom::new_with_props(Preview, Root { page, dark, login: Shared(Arc::new(login)) });
    dom.rebuild_in_place();
    let body = dioxus_ssr::render(&dom);
    let html = format!(
        "<!DOCTYPE html><html><head><meta charset=\"utf-8\"><style>{}</style></head><body><div id=\"main\">{body}</div></body></html>",
        postaci_app::APP_CSS
    );
    std::fs::write(&out, html).unwrap();
    println!("{out}");
}
