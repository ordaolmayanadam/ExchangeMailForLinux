//! Draws a page to a static HTML file with the app's CSS and palette, to look at the layout in a browser without the
//! window (the window cannot be captured from WSLg). Uses the demo mailbox only.
//! `cargo run -p postaci-app --example preview -- login|mail light|dark out.html [error|conv|search|offline|empty|multi|att|remote]`
//! `cargo run -p postaci-app --example preview -- compose light|dark out.html [reply|attachments|tips|error]`
//! `cargo run -p postaci-app --example preview -- calendar light|dark out.html [day|month|detail|empty|error]`
//! (`mail … invite|cancel|reply`: the meeting band of an invitation, a cancellation or an answer.)
//! Turkish unless `POSTACI_LANG=en`.

use dioxus::prelude::*;
use postaci_app::pages::login::LoginPage;
use postaci_app::pages::Shared;
use postaci_app::theme::ThemeRoot;
use postaci_app::compose::editor::EditorHandle;
use postaci_app::compose::view::ComposeView;
use postaci_app::calendar::appointment::{AppointmentDialog, EditorRequest};
use postaci_app::calendar::CalendarPage;
use postaci_app::mail::MailPage;
use postaci_core::calendar::month::CalendarRange;
use postaci_core::calendar::view_model::CalendarViewModel;
use postaci_core::compose::view_model::ComposeViewModel;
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
    compose: Option<Shared<ComposeViewModel>>,
    calendar: Option<Shared<CalendarViewModel>>,
    /// The event dialog over the calendar page, with its look.
    appointment: Option<(EditorRequest, bool, Option<String>)>,
}

#[allow(non_snake_case)]
fn Preview(root: Root) -> Element {
    let saved_html = use_signal(String::new);
    let handle = use_hook(EditorHandle::new);
    if let Some(compose) = root.compose.clone() {
        let title = compose.0.state().read(|s| s.window_title());
        return rsx! {
            ThemeRoot { palette: default_palette().clone(), dark: root.dark,
                div { class: "tb", span { class: "logo" } span { class: "name", "{title}" } }
                ComposeView { compose, handle, saved_html, on_sent: |_| {} }
            }
        };
    }
    rsx! {
        ThemeRoot { palette: default_palette().clone(), dark: root.dark,
            div { class: "tb", span { class: "logo" } span { class: "name", "Postacı" } }
            if let Some(calendar) = root.calendar.clone() {
                div { class: "shell", div { class: "page-area", div { class: "page-host", CalendarPage { calendar: calendar.clone() } } } }
                if let Some((request, show_availability, error)) = root.appointment.clone() {
                    AppointmentDialog { calendar, request, on_close: |_| {}, show_availability, error }
                }
            } else if let Some(mail) = root.mail.clone() {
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
    let calendar = match page.as_str() {
        "calendar" => Some(Shared(Arc::new(calendar_page(args.get(3).map(String::as_str), dark).await))),
        "appointment" => Some(Shared(Arc::new(calendar_page(None, dark).await))),
        _ => None,
    };
    let appointment = match (&calendar, page.as_str()) {
        (Some(calendar), "appointment") => Some(appointment(calendar, args.get(3).map(String::as_str)).await),
        _ => None,
    };
    let compose = if page == "compose" { Some(Shared(Arc::new(compose_window(args.get(3).map(String::as_str), dark).await))) } else { None };
    let mut dom = VirtualDom::new_with_props(Preview, Root { page, dark, login: Shared(Arc::new(login)), mail, compose, calendar, appointment });
    dom.rebuild_in_place();
    // The availability is read by a task of the dialog's: let it run and draw.
    for _ in 0..20 {
        if tokio::time::timeout(std::time::Duration::from_millis(100), dom.wait_for_work()).await.is_err() {
            break;
        }
        dom.render_immediate(&mut dioxus::dioxus_core::NoOpMutations);
    }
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
        // The meeting band: the first message of that class.
        Some(kind @ ("invite" | "cancel" | "reply")) => {
            let class = match kind {
                "invite" => "IPM.Schedule.Meeting.Request",
                "cancel" => "IPM.Schedule.Meeting.Canceled",
                _ => "IPM.Schedule.Meeting.Resp",
            };
            let key = mail.state().read(|s| s.messages.iter().find(|m| m.summary.item_class.starts_with(class)).map(|m| m.key()));
            mail.select_message(key.as_deref());
        }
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

/// The calendar page on the demo mailbox: this week, or `state`'s look.
async fn calendar_page(state: Option<&str>, dark: bool) -> CalendarViewModel {
    let mail = mail_page(Some("empty")).await;
    let theme = if dark { AppTheme::Dark } else { AppTheme::Light };
    mail.session().preferences.update(|p| p.theme = theme);
    let calendar = CalendarViewModel::new(mail.session().clone());
    calendar.initialize().await;
    match state {
        Some("day") => calendar.set_range(CalendarRange::Day).await,
        Some("month") => calendar.set_range(CalendarRange::Month).await,
        Some("empty") => {
            calendar.set_range(CalendarRange::Month).await;
            let later = mail.session().clock.now().date_naive() + chrono::Days::new(400);
            calendar.go_to_day(later).await;
        }
        Some("error") => calendar.show_error(postaci_core::strings::fmt(postaci_core::strings::S::Common_DeleteFailed, &[&"HTTP 503"])),
        Some("detail") => {
            let id = calendar.state().read(|s| s.events.iter().find(|e| e.event.is_meeting && e.event.my_response == postaci_ews::model::ResponseType::NoResponseReceived).map(|e| e.event.item_id.id.clone()));
            calendar.select(id.as_deref()).await;
        }
        _ => {}
    }
    let (year, month) = calendar.state().read(|s| s.shown_month);
    calendar.show_month(year, month).await;
    for _ in 0..100 {
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        if calendar.state().read(|s| !s.is_loading && !s.is_loading_detail) {
            break;
        }
    }
    calendar
}

/// A compose window on the demo mailbox: a new message with a recipient and a subject, or `state`'s look.
async fn compose_window(state: Option<&str>, dark: bool) -> ComposeViewModel {
    let mail = mail_page(None).await;
    let theme = if dark { AppTheme::Dark } else { AppTheme::Light };
    mail.session().preferences.update(|p| p.theme = theme);
    let session = mail.session().clone();
    let mailbox = DemoMailbox::new(postaci_core::strings::language(), chrono::Local::now());
    let colleague = &mailbox.people[0];
    let compose = match state {
        Some("reply") => mail.reply().expect("an open message"),
        _ => ComposeViewModel::new(session, postaci_core::compose::view_model::ComposeTarget::New),
    };
    match state {
        Some("reply") => {}
        Some("tips") => {
            let (away, _, _) = &mailbox.auto_replies[0];
            compose.set_to(&format!("{} <{}>", away.name, away.address));
            compose.set_subject("Haftalık sevkiyat planı");
        }
        Some("error") => {
            compose.set_subject("Haftalık sevkiyat planı");
            compose.send().await;
        }
        Some("attachments") => {
            compose.set_to(&format!("{} <{}>", colleague.name, colleague.address));
            compose.set_subject("Haftalık sevkiyat planı");
            compose.add_attachment("Sevkiyat-plani-hafta-50.xlsx", vec![0; 48_000]);
            compose.add_attachment("Depo-krokisi.pdf", vec![0; 320_000]);
            compose.add_attachment("Rota.png", vec![0; 12_000]);
        }
        _ => {
            compose.set_to(&format!("{} <{}>", colleague.name, colleague.address));
            compose.set_subject("Haftalık sevkiyat planı");
        }
    }
    compose.set_check_recipients(true);
    compose.refresh_mail_tips().await;
    compose.prepare().await;
    compose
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

/// What the event dialog opens on for the preview: a new event; the series of the weekly wrap-up (its band and locked
/// dates); the campaign meeting with its attendees' availability; or a new event with a failed save.
async fn appointment(calendar: &Shared<CalendarViewModel>, state: Option<&str>) -> (EditorRequest, bool, Option<String>) {
    let today = calendar.session().clock.now().date_naive();
    let new = EditorRequest::New { start: today.and_hms_opt(10, 0, 0).unwrap() };
    let pick = |subjects: [&str; 2]| calendar.state().read(|s| s.events.iter().find(|e| subjects.contains(&e.event.subject.as_str())).map(|e| e.event.item_id.id.clone()));
    let edit = |id: Option<String>| async move {
        calendar.select(id.as_deref()).await;
        for _ in 0..100 {
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
            if calendar.state().read(|s| s.detail.is_some() && !s.is_loading_detail) {
                break;
            }
        }
        calendar.begin_edit().await.map(|d| EditorRequest::Edit(Box::new(d)))
    };
    match state {
        Some("edit-series") => {
            calendar.set_ask_scope(Arc::new(|_, _| Box::pin(async { Some(postaci_core::calendar::view_model::RecurrenceScope::Series) })));
            (edit(pick(["Haftalık özet", "Weekly wrap-up"])).await.unwrap_or(new), false, None)
        }
        Some("availability") => (edit(pick(["Kampanya planlaması", "Campaign planning"])).await.unwrap_or(new), true, None),
        Some("error") => {
            let error = postaci_core::strings::fmt(postaci_core::strings::S::Calendar_CreateFailed, &[&"HTTP 503"]);
            (new, false, Some(error))
        }
        _ => (new, false, None),
    }
}
