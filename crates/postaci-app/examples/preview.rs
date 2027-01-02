//! Draws a page to a static HTML file with the app's CSS and palette, to look at the layout in a browser without the
//! window (the window cannot be captured from WSLg). Uses the demo mailbox only.
//! `cargo run -p postaci-app --example preview -- login|mail light|dark out.html [error|conv|search|offline|empty|multi|att|remote|two-lines]`
//! `cargo run -p postaci-app --example preview -- compose light|dark out.html [reply|attachments|tips|error]`
//! `cargo run -p postaci-app --example preview -- calendar light|dark out.html [day|month|detail|empty|error]`
//! `cargo run -p postaci-app --example preview -- contacts|contacts-directory light|dark out.html`
//! `cargo run -p postaci-app --example preview -- contact-dialog light|dark out.html [new|edit|error]`
//! `cargo run -p postaci-app --example preview -- person-card light|dark out.html [person|group|outside|contact]`
//! (`mail … invite|cancel|reply`: the meeting band of an invitation, a cancellation or an answer.)
//! `cargo run -p postaci-app --example preview -- settings light|dark out.html [mail|calendar|auto-replies|appearance|fonts|application|application-desktop|account|about]`
//! (`application-desktop`: with starting at login, on a desktop without a tray.)
//! `cargo run -p postaci-app --example preview -- settings-search|color-picker light|dark out.html`
//! (Settings: the section's expanders drawn open.)
//! `cargo run -p postaci-app --example preview -- palette light|dark out.html [what is typed]` (over the mail page)
//! Turkish unless `POSTACI_LANG=en`; in Buzul unless `POSTACI_SET` names another built-in color set.

use dioxus::prelude::*;
use postaci_app::contacts::card::{CardActions, PersonCard};
use postaci_app::contacts::dialog::ContactDialog;
use postaci_app::contacts::page::ContactsPage;
use postaci_core::contacts::card::{CardOptions, PersonCardViewModel};
use postaci_core::contacts::view_model::{ContactSource, ContactsViewModel};
use postaci_ews::model::MailboxAddress;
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
use postaci_app::settings::color_set::ColorPicker;
use postaci_app::settings::{linux_cards, SettingsPage, SettingsPageProps, SettingsUi};
use postaci_core::auto_reply::AutoReplyViewModel;
use postaci_core::settings_page::layout::{section as section_entries, CardId, CardKind, Entry, Section};
use postaci_core::settings_view::SettingsViewModel;
use postaci_core::theme::editor::ColorSetEditor;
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
    contacts: Option<Shared<ContactsViewModel>>,
    /// The contact dialog over the Contacts page: the contact it edits and the error it shows.
    contact_dialog: Option<(Option<postaci_ews::model::ContactInfo>, Option<String>)>,
    card: Option<Shared<PersonCardViewModel>>,
    settings: Option<SettingsPreview>,
    /// The command palette over the mail page, with this typed.
    palette: Option<String>,
}

/// The settings page's view models, the section shown and what is typed in its search box.
#[derive(Clone, PartialEq)]
struct SettingsPreview {
    props: SettingsPageProps,
    section: Section,
    search: Option<String>,
    picker: bool,
}

/// The settings page as the shell shows it, its expanders open.
#[component]
fn SettingsHost(preview: SettingsPreview) -> Element {
    let open: std::collections::HashSet<CardId> = section_entries(preview.section, linux_cards(&preview.props.settings))
        .into_iter()
        .filter_map(|e| match e {
            Entry::Card(c) if c.kind == CardKind::Expander => Some(c.id),
            _ => None,
        })
        .collect();
    use_context_provider(|| SettingsUi { section: Signal::new(preview.section), open: Signal::new(open) });
    let preview_color = use_signal(|| None);
    let SettingsPreview { props, search, picker, .. } = preview;
    if picker {
        return rsx! {
            div { class: "shell", style: "padding:48px;align-items:flex-start",
                ColorPicker { colors: props.colors.clone(), color_key: "panel", dark: false, preview: preview_color, on_close: |_| {} } }
        };
    }
    rsx! { div { class: "shell", div { class: "page-area", div { class: "page-host", SettingsPage { search, ..props } } } } }
}

#[allow(non_snake_case)]
fn Preview(root: Root) -> Element {
    let saved_html = use_signal(String::new);
    let handle = use_hook(EditorHandle::new);
    let actions = use_hook(|| CardActions { mail: EventHandler::new(|_| {}), send_file: EventHandler::new(|_| {}), schedule: EventHandler::new(|_| {}),
        add_contact: EventHandler::new(|_| {}), open_mail: EventHandler::new(|_| {}) });
    if let Some(compose) = root.compose.clone() {
        let title = compose.0.state().read(|s| s.window_title());
        return rsx! {
            ThemeRoot { palette: preview_palette(), dark: root.dark,
                div { class: "tb", span { class: "logo" } span { class: "name", "{title}" } }
                ComposeView { compose, handle, saved_html, on_sent: |_| {} }
            }
        };
    }
    rsx! {
        ThemeRoot { palette: preview_palette(), dark: root.dark,
            div { class: "tb", span { class: "logo" } span { class: "name", "Postacı" } }
            if let Some(preview) = root.settings.clone() {
                SettingsHost { preview }
            } else if let Some(card) = root.card.clone() {
                // As it floats over a page: on the page's background, at its own width.
                div { class: "shell", style: "padding:48px",
                    div { class: "card-float", style: "position:static;visibility:visible;align-self:flex-start",
                        PersonCard { card, photos: None, actions: Some(actions), on_open: |_: MailboxAddress| {} } } }
            } else if let Some(contacts) = root.contacts.clone() {
                div { class: "shell", div { class: "page-area", div { class: "page-host",
                    ContactsPage { contacts: contacts.clone(), photos: None, actions } } } }
                if let Some((editing, error)) = root.contact_dialog.clone() {
                    ContactDialog { contacts, editing, error, on_close: |_| {} }
                }
            } else if let Some(calendar) = root.calendar.clone() {
                div { class: "shell", div { class: "page-area", div { class: "page-host", CalendarPage { calendar: calendar.clone() } } } }
                if let Some((request, show_availability, error)) = root.appointment.clone() {
                    AppointmentDialog { calendar, request, on_close: |_| {}, show_availability, error }
                }
            } else if let Some(mail) = root.mail.clone() {
                div { class: "shell", div { class: "page-area", div { class: "page-host", MailPage { mail: mail.clone() } } } }
                if let Some(typed) = root.palette.clone() {
                    postaci_app::palette::Palette { mail, page: postaci_app::shortcuts::Page::Mail, linux: Default::default(),
                        account: ("deniz.kaya@kuzeylojistik.example".to_owned(), String::new()), initial_query: typed, on_pick: |_| {}, on_close: |_| {} }
                }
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
    let palette = (page == "palette").then(|| args.get(3).cloned().unwrap_or_default());
    let mail = match page.as_str() {
        "mail" => Some(Shared(Arc::new(mail_page(args.get(3).map(String::as_str)).await))),
        "palette" => Some(Shared(Arc::new(mail_page(None).await))),
        _ => None,
    };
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
    let contacts = match page.as_str() {
        "contacts" | "contacts-directory" | "contact-dialog" => Some(Shared(Arc::new(contacts_page(page == "contacts-directory", dark).await))),
        _ => None,
    };
    let contact_dialog = match (page.as_str(), args.get(3).map(String::as_str)) {
        ("contact-dialog", Some("edit")) => Some((contacts.as_ref().and_then(|c| c.state().read(|s| s.selected_item().map(|i| i.contact.clone()))), None)),
        ("contact-dialog", Some("error")) => Some((
            contacts.as_ref().and_then(|c| c.state().read(|s| s.selected_item().map(|i| i.contact.clone()))),
            Some(postaci_core::strings::fmt(postaci_core::strings::S::Contacts_UpdateFailed, &[&"HTTP 503"])),
        )),
        ("contact-dialog", _) => Some((None, None)),
        _ => None,
    };
    let settings = match page.as_str() {
        "settings" | "settings-search" | "color-picker" => {
            let section = match args.get(3).map(String::as_str) {
                Some("calendar") => Section::Calendar,
                Some("auto-replies") => Section::AutoReplies,
                Some("appearance") => Section::Appearance,
                Some("fonts") => Section::Fonts,
                Some("application" | "application-desktop") => Section::Application,
                Some("account") => Section::Account,
                Some("about") => Section::About,
                _ => Section::Mail,
            };
            let search = (page == "settings-search").then(|| "yazdir".to_owned());
            let desktop = args.get(3).is_some_and(|s| s == "application-desktop");
            Some(SettingsPreview { props: settings_page(dark, desktop).await, section, search, picker: page == "color-picker" })
        }
        _ => None,
    };
    let card = if page == "person-card" { Some(Shared(Arc::new(person_card(args.get(3).map(String::as_str), dark).await))) } else { None };
    let mut dom = VirtualDom::new_with_props(
        Preview,
        Root { page, dark, login: Shared(Arc::new(login)), mail, compose, calendar, appointment, contacts, contact_dialog, card, settings, palette },
    );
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

/// The color set to draw with: `POSTACI_SET`'s built-in set, else Buzul.
fn preview_palette() -> postaci_core::theme::Palette {
    let wanted = std::env::var("POSTACI_SET").unwrap_or_default();
    postaci_core::theme::builtin().into_iter().find(|p| p.name == wanted).unwrap_or_else(|| default_palette().clone())
}

/// Starting at login, on (the preview writes nothing).
struct StartupOn;

impl postaci_core::startup::StartupService for StartupOn {
    fn state(&self) -> postaci_core::startup::StartupState {
        postaci_core::startup::StartupState::Enabled
    }

    fn set(&self, _: bool) -> Result<postaci_core::startup::StartupState, String> {
        Ok(self.state())
    }
}

/// The settings page's view models on the demo mailbox, its auto reply loaded; the theme as asked.
async fn settings_page(dark: bool, desktop: bool) -> SettingsPageProps {
    let demo = DemoTransport::new(DemoMailbox::new(postaci_core::strings::language(), chrono::Local::now()));
    let me = demo.mailbox().me.address.clone();
    let account = AccountSettings { email: me, ews_url: EWS_URL.into(), ..AccountSettings::default() };
    let preferences = postaci_core::preferences::UserPreferences { theme: if dark { AppTheme::Dark } else { AppTheme::Light }, ..Default::default() };
    let session = Arc::new(MailSession::new(demo.client_with(&DemoOptions::default()), account, preferences, Clock::system()));
    session.color_sets.select(Some(&preview_palette().name));
    let settings = SettingsViewModel::new(session.clone(), Arc::new(MemoryCredentialStore::default()), vec!["Noto Sans".into(), "Noto Serif".into()], postaci_core::model::Model::new(None));
    // Starting at login turned on, and no tray.
    let settings = if desktop { settings.with_startup(Arc::new(StartupOn)).without_tray() } else { settings };
    let auto_reply = AutoReplyViewModel::new(session.clone());
    auto_reply.load().await;
    let colors = ColorSetEditor::new(session.color_sets.clone(), session.preferences.clone());
    SettingsPageProps { settings: Shared(Arc::new(settings)), auto_reply: Shared(Arc::new(auto_reply)), colors: Shared(Arc::new(colors)), section: None, search: None }
}

/// The demo mailbox signed in, its inbox loaded and a message open; `state` sets up another look of the page.
async fn mail_page(state: Option<&str>) -> MainViewModel {
    let demo = DemoTransport::new(DemoMailbox::new(postaci_core::strings::language(), chrono::Local::now()));
    let options = DemoOptions::default();
    let me = demo.mailbox().me.address.clone();
    let account = AccountSettings { email: me, ews_url: EWS_URL.into(), ..AccountSettings::default() };
    let session = MailSession::new(demo.client_with(&options), account, Default::default(), Clock::system());
    session.color_sets.select(Some(&preview_palette().name));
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
        Some("two-lines") => mail.session().preferences.update(|p| p.message_preview_lines = 2),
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
/// The Contacts page on the demo mailbox: your contacts with the second one selected, or the directory searched.
async fn contacts_page(directory: bool, dark: bool) -> ContactsViewModel {
    let mail = mail_page(Some("empty")).await;
    let theme = if dark { AppTheme::Dark } else { AppTheme::Light };
    mail.session().preferences.update(|p| p.theme = theme);
    let contacts = ContactsViewModel::new(mail.session().clone());
    contacts.initialize().await;
    if directory {
        contacts.set_source(ContactSource::Directory).await;
        contacts.set_search_text("e");
        contacts.search().await;
    }
    contacts.select(Some(1));
    contacts
}

/// The person card: a person with a manager, a group with its members, or an address outside the directory.
async fn person_card(state: Option<&str>, dark: bool) -> PersonCardViewModel {
    let mail = mail_page(Some("empty")).await;
    let theme = if dark { AppTheme::Dark } else { AppTheme::Light };
    mail.session().preferences.update(|p| p.theme = theme);
    let me = mail.session().account.email.clone();
    let domain = me.split_once('@').map(|(_, d)| d.to_owned()).unwrap_or_default();
    let turkish = postaci_core::strings::language() == postaci_core::strings::Lang::Tr;
    let (name, local) = match state {
        Some("group") => (if turkish { "Operasyon Ekibi" } else { "Operations Team" }, if turkish { "operasyon" } else { "operations" }),
        Some("outside") => ("Jane Doe", "jane.doe"),
        Some("contact") => (if turkish { "Kemal Aksoy" } else { "Ethan Reed" }, ""),
        _ => (if turkish { "Burak Şahin" } else { "Liam Foster" }, ""),
    };
    let address = match (state, local) {
        (Some("outside"), local) => format!("{local}@partner.example"),
        (_, "") => {
            let saved = mail.session().client.find_contacts(0, 100, Some(name)).await.ok().and_then(|p| p.items.into_iter().find_map(|c| c.email));
            if let Some(address) = saved.filter(|_| state == Some("contact")) {
                return card_for(&mail, name, address).await;
            }
            let person = mail.session().client.resolve_names(name).await.ok().and_then(|r| r.into_iter().next());
            person.map(|p| p.address).unwrap_or_default()
        }
        (_, local) => format!("{local}@{domain}"),
    };
    card_for(&mail, name, address).await
}

async fn card_for(mail: &MainViewModel, name: &str, address: String) -> PersonCardViewModel {
    let card = PersonCardViewModel::new(mail.session().clone());
    let options = CardOptions { mail_folders: mail.person_mail_folders(), ..CardOptions::default() };
    card.load_with(MailboxAddress { name: Some(name.into()), address }, options).await;
    card
}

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
    let new = EditorRequest::New { start: today.and_hms_opt(10, 0, 0).unwrap(), attendees: None };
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
