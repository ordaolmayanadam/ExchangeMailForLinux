//! Where the app starts: the sign-in page with the saved account, or with `--demo` the made-up mailbox (signed in at
//! once, or on its own sign-in page with `--demo-login`). The demo keeps its settings in a folder of its own and its
//! password in memory, so the real account is neither read nor changed.

use crate::args::Args;
use postaci_core::clock::Clock;
use postaci_core::format::{culture_for, set_culture, Culture};
use postaci_core::strings::{lang_from_preference, set_language, Lang};
use postaci_core::login::{LoginViewModel, TransportFactory};
use postaci_core::paths::config_dir;
use postaci_core::session::MailSession;
use postaci_core::settings::{CredentialStore, MemoryCredentialStore, SettingsStore};
use postaci_ews::http::{Credentials as HttpCredentials, HttpTransport, Roots};
use postaci_ews::{Transport, TransportError};
use std::sync::Arc;

/// The real server: NTLM or Basic over TLS with the system's root certificates.
pub struct ServerTransports;

impl TransportFactory for ServerTransports {
    fn create(&self, creds: postaci_core::login::Credentials) -> Result<Arc<dyn Transport>, TransportError> {
        let transport = HttpTransport::new(HttpCredentials { user: creds.user, password: creds.password }, Roots::Native)?;
        Ok(Arc::new(transport))
    }
}

/// The settings folder: the real one, or the demo's own.
/// The interface language (the preference, else `LANG`) and the culture that dates and numbers follow (`LC_TIME`, else
/// `LANG`).
pub fn interface_locale(preference: &str, lang: Option<&str>, lc_time: Option<&str>) -> (Lang, Culture) {
    let language = lang_from_preference(preference, lang);
    (language, culture_for(language, lc_time.or(lang)))
}

/// Sets the interface language and culture from the preference and the environment.
pub fn apply_locale(preference: &str) {
    let lang = std::env::var("LANG").ok();
    let lc_time = std::env::var("LC_TIME").ok().filter(|v| !v.is_empty());
    let (language, culture) = interface_locale(preference, lang.as_deref(), lc_time.as_deref());
    set_language(language);
    set_culture(culture);
}

/// The folder of settings, preferences and color sets; the demo keeps its own.
pub fn config_folder(args: &Args) -> std::path::PathBuf {
    if args.demo { config_dir().join("demo") } else { config_dir() }
}

pub fn settings_store(args: &Args) -> SettingsStore {
    SettingsStore::new(config_folder(args))
}

pub enum FirstScreen {
    Login(LoginViewModel),
    Signed(MailSession),
}

pub fn first_screen(args: &Args) -> FirstScreen {
    #[cfg(feature = "demo")]
    if args.demo && !args.demo_login {
        return FirstScreen::Signed(demo::session(args, &settings_store(args)));
    }
    FirstScreen::Login(login(args))
}

type NewLogin = fn(SettingsStore, Arc<dyn CredentialStore>, Arc<dyn TransportFactory>, Clock) -> LoginViewModel;

/// The sign-in page's view model at the start: a saved account with its password connects by itself.
pub fn login(args: &Args) -> LoginViewModel {
    login_with(args, LoginViewModel::new)
}

/// The sign-in page after signing out: never connects by itself.
pub fn login_after_sign_out(args: &Args) -> LoginViewModel {
    login_with(args, LoginViewModel::after_sign_out)
}

/// The sign-in page after the server refused the password while signed in: asks for it, never retries it.
pub fn login_after_refusal(args: &Args) -> LoginViewModel {
    login_with(args, LoginViewModel::after_password_refused)
}

fn login_with(args: &Args, new: NewLogin) -> LoginViewModel {
    let login = login_view(args, new);
    // The window's preferences: the session shares them, so the theme it follows is the one the settings page edits.
    match crate::shell::Startup::try_get() {
        Some(startup) => login.with_preferences(startup.live.clone()).with_color_sets(startup.color_sets.clone()),
        None => login,
    }
}

fn login_view(args: &Args, new: NewLogin) -> LoginViewModel {
    let store = settings_store(args);
    #[cfg(feature = "demo")]
    if args.demo {
        return new(store, Arc::new(MemoryCredentialStore::default()), demo::login(args), Clock::system());
    }
    new(store, keyring(), Arc::new(ServerTransports), Clock::system())
}

/// Where the password is kept: the desktop's keyring, or (for the demo) memory.
pub fn credentials(args: &Args) -> Arc<dyn CredentialStore> {
    #[cfg(feature = "demo")]
    if args.demo {
        return Arc::new(MemoryCredentialStore::default());
    }
    let _ = args;
    keyring()
}

fn keyring() -> Arc<dyn CredentialStore> {
    #[cfg(target_os = "linux")]
    return Arc::new(crate::keyring_store::SecretServiceStore::new());
    #[cfg(not(target_os = "linux"))]
    Arc::new(MemoryCredentialStore::default())
}

#[cfg(feature = "demo")]
pub(crate) mod demo {
    use super::*;
    use crate::args::DEMO_OFFLINE_AFTER;
    use chrono::Local;
    use postaci_core::model::Model;
    use postaci_core::settings::AccountSettings;
    use postaci_core::strings::language;
    use postaci_demo::{DemoLogin, DemoMailbox, DemoOptions, DemoTransport, EWS_URL};
    use std::sync::OnceLock;

    /// The arrivals of --demo-incoming run as long as the app.
    static ARRIVALS: OnceLock<Option<tokio::task::JoinHandle<()>>> = OnceLock::new();

    fn options(args: &Args) -> DemoOptions {
        DemoOptions { offline_after: args.demo_offline.then_some(DEMO_OFFLINE_AFTER), incoming_every: args.demo_incoming, latency: args.demo_latency }
    }

    fn transport(args: &Args) -> DemoTransport {
        let mut mailbox = DemoMailbox::new(language(), Local::now());
        if args.demo_large {
            mailbox.add_archive(10_000);
        }
        let demo = DemoTransport::new(mailbox);
        let options = options(args);
        ARRIVALS.get_or_init(|| demo.start(&options));
        demo
    }

    /// What the demo changes in the preferences. The app's saver starts after the first screen, so this alone writes
    /// nothing; a later change writes it with the rest, into the demo's own file, never the real one: a sample signature, so new mail shows how one looks. Arriving mail
    /// (`--demo-incoming`) is notified: that is what it is for. Local agents may read the made-up calendar
    /// (`postaci mcp --demo`), and the panel widget may show it.
    pub fn demo_preferences(p: &mut postaci_core::preferences::UserPreferences) {
        if p.signature_html.trim().is_empty() && p.signature.trim().is_empty() {
            p.signature_html = postaci_demo::signature_html(language());
        }
        p.share_calendar_agents = true;
        p.share_calendar_panel = true;
    }

    pub fn session(args: &Args, store: &SettingsStore) -> MailSession {
        let demo = transport(args);
        let account = AccountSettings { email: demo.mailbox().me.address.clone(), ews_url: EWS_URL.into(), ..AccountSettings::default() };
        // The window's live preferences when there is a window (the preview example has none).
        let preferences = crate::shell::Startup::try_get().map(|s| s.live.clone()).unwrap_or_else(|| Model::new(store.load_preferences()));
        preferences.update(demo_preferences);
        let session = MailSession::with_preferences(demo.client_with(&options(args)), account, preferences, Clock::system());
        match crate::shell::Startup::try_get() {
            Some(startup) => session.with_color_sets(startup.color_sets.clone()),
            None => session,
        }
    }

    pub fn login(args: &Args) -> Arc<dyn TransportFactory> {
        Arc::new(DemoLogin::new(transport(args), options(args)))
    }
}

#[cfg(test)]
mod locale_tests {
    use super::interface_locale;
    use postaci_core::format::Culture;
    use postaci_core::strings::Lang;

    #[test]
    fn an_english_interface_dates_mail_in_english() {
        assert_eq!(interface_locale("en", Some("tr_TR.UTF-8"), None), (Lang::En, Culture::EnGb));
        assert_eq!(interface_locale("", Some("en_US.UTF-8"), None), (Lang::En, Culture::EnUs));
        assert_eq!(interface_locale("en", Some("tr_TR.UTF-8"), Some("en_US.UTF-8")), (Lang::En, Culture::EnUs)); // LC_TIME first
        assert_eq!(interface_locale("tr", Some("en_US.UTF-8"), None), (Lang::Tr, Culture::Tr));
        assert_eq!(interface_locale("", Some("tr_TR.UTF-8"), None), (Lang::Tr, Culture::Tr));
    }
}

#[cfg(all(test, feature = "demo"))]
mod demo_tests {
    use super::*;
    use postaci_core::settings::SettingsStore;

    #[test]
    #[cfg(feature = "demo")]
    fn arriving_demo_mail_is_notified() {
        let mut p = postaci_core::preferences::UserPreferences::default();
        demo::demo_preferences(&mut p);
        assert!(p.show_notifications, "--demo-incoming is for trying the notifications");
        assert!(p.signature_html.contains("<p>"));
        assert!(p.share_calendar_agents, "`postaci mcp --demo` is for trying the agents' access");
        assert!(p.share_calendar_panel, "the panel widget is tried with the demo");
    }

    #[tokio::test]
    async fn the_demo_signs_its_mail_without_writing_the_settings() {
        let folder = std::env::temp_dir().join(format!("postaci-demo-signature-{}", std::process::id()));
        let store = SettingsStore::new(folder.clone());
        let session = demo::session(&Args { demo: true, ..Args::default() }, &store);
        assert!(session.preferences.read(|p| p.signature_html.contains("<p>")));
        assert!(!folder.exists(), "nothing is written");
    }
}
