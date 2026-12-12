//! Where the app starts: the sign-in page with the saved account, or with `--demo` the made-up mailbox (signed in at
//! once, or on its own sign-in page with `--demo-login`). The demo keeps its settings in a folder of its own and its
//! password in memory, so the real account is neither read nor changed.

use crate::args::Args;
use postaci_core::clock::Clock;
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
pub fn settings_store(args: &Args) -> SettingsStore {
    if args.demo { SettingsStore::new(config_dir().join("demo")) } else { SettingsStore::new(config_dir()) }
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

/// The sign-in page after the server refused the password while signed in: asks for it, never retries it.
pub fn login_after_refusal(args: &Args) -> LoginViewModel {
    login_with(args, LoginViewModel::after_password_refused)
}

fn login_with(args: &Args, new: NewLogin) -> LoginViewModel {
    let store = settings_store(args);
    #[cfg(feature = "demo")]
    if args.demo {
        return new(store, Arc::new(MemoryCredentialStore::default()), demo::login(args), Clock::system());
    }
    new(store, keyring(), Arc::new(ServerTransports), Clock::system())
}

fn keyring() -> Arc<dyn CredentialStore> {
    #[cfg(target_os = "linux")]
    return Arc::new(crate::keyring_store::SecretServiceStore::new());
    #[cfg(not(target_os = "linux"))]
    Arc::new(MemoryCredentialStore::default())
}

#[cfg(feature = "demo")]
mod demo {
    use super::*;
    use crate::args::DEMO_OFFLINE_AFTER;
    use chrono::Local;
    use postaci_core::settings::AccountSettings;
    use postaci_core::strings::language;
    use postaci_demo::{DemoLogin, DemoMailbox, DemoOptions, DemoTransport, EWS_URL};
    use std::sync::OnceLock;

    /// The arrivals of --demo-incoming run as long as the app.
    static ARRIVALS: OnceLock<Option<tokio::task::JoinHandle<()>>> = OnceLock::new();

    fn options(args: &Args) -> DemoOptions {
        DemoOptions { offline_after: args.demo_offline.then_some(DEMO_OFFLINE_AFTER), incoming_every: args.demo_incoming }
    }

    fn transport(args: &Args) -> DemoTransport {
        let demo = DemoTransport::new(DemoMailbox::new(language(), Local::now()));
        let options = options(args);
        ARRIVALS.get_or_init(|| demo.start(&options));
        demo
    }

    pub fn session(args: &Args, store: &SettingsStore) -> MailSession {
        let demo = transport(args);
        let account = AccountSettings { email: demo.mailbox().me.address.clone(), ews_url: EWS_URL.into(), ..AccountSettings::default() };
        let mut preferences = store.load_preferences();
        // Arriving demo mail would put a notification on the desktop every few seconds for as long as it runs.
        if args.demo_incoming.is_some() {
            preferences.show_notifications = false;
        }
        MailSession::new(demo.client_with(&options(args)), account, preferences, Clock::system())
    }

    pub fn login(args: &Args) -> Arc<dyn TransportFactory> {
        Arc::new(DemoLogin::new(transport(args), options(args)))
    }
}
