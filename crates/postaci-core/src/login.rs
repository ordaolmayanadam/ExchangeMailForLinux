//! The sign-in page (C# `LoginViewModel`): the address, user name and password, the server found with Autodiscover
//! or typed in, and connecting in steps that can be cancelled, each error shown by the field it is about. Signing in
//! with the desktop session (Windows' "use my Windows account") is not offered.

use crate::clock::Clock;
use crate::error_text::describe;
use crate::model::Model;
use crate::preferences::UserPreferences;
use crate::session::MailSession;
use crate::theme::library::ColorSetLibrary;
use crate::settings::{AccountSettings, CredentialStore, SettingsStore};
use crate::strings::{fmt, text, S};
use postaci_ews::autodiscover::discover_ews_url;
pub use postaci_ews::http::Credentials;
use postaci_ews::{ClientOptions, EwsClient, EwsError};
pub use postaci_ews::{Transport, TransportError};
use secrecy::{ExposeSecret, SecretString};
use std::sync::Arc;
use tokio::sync::{broadcast, Notify};
use url::Url;

/// Makes the HTTP transport that carries the credentials, for Autodiscover and for the mailbox: the real one in the
/// app, the demo's or a fake in tests (C#'s `createHandler`).
pub trait TransportFactory: Send + Sync {
    fn create(&self, creds: Credentials) -> Result<Arc<dyn Transport>, TransportError>;
}

/// What the sign-in page shows.
#[derive(Debug, Clone)]
pub struct LoginState {
    pub email: String,
    pub user_name: String,
    /// Deliberately not shown back; a new password clears its error.
    pub password: SecretString,
    pub remember_password: bool,
    /// False when there is no system keyring; "Remember password" is then off, with [`remember_unavailable_text`].
    ///
    /// [`remember_unavailable_text`]: LoginState::remember_unavailable_text
    pub remember_available: bool,
    /// The server address field: shown once asked for, when an address was saved, or when Autodiscover failed.
    pub show_server_field: bool,
    pub ews_url: String,
    pub is_busy: bool,
    /// The second step, connecting to the server by name; none until then.
    pub connecting_text: Option<String>,
    /// An error that belongs to no one field (shown above Connect).
    pub error_message: Option<String>,
    /// The password was refused or is missing: shown under the password.
    pub password_error: Option<String>,
    /// The server could not be found or its address is wrong: shown under the server address.
    pub server_error: Option<String>,
    /// The first step while connecting, when the address is not typed in: looking for the server, then found.
    pub is_finding_server: bool,
    pub server_found: bool,
    /// Signed in ([`LoginEvent::Connected`] was sent).
    pub is_connected: bool,
}

impl LoginState {
    /// What an empty user name stands for: the e-mail address once one is typed, else the DOMAIN\user form.
    pub fn user_name_placeholder(&self) -> String {
        let email = self.email.trim();
        if email.contains('@') { email.to_owned() } else { text(S::Login_UserNamePlaceholder).to_owned() }
    }

    pub fn show_server_step(&self) -> bool {
        self.is_finding_server || self.server_found
    }

    pub fn server_step_text(&self) -> String {
        text(if self.server_found { S::Login_ServerFound } else { S::Login_Autodiscovering }).to_owned()
    }

    pub fn has_error(&self) -> bool {
        self.error_message.is_some() || self.password_error.is_some() || self.server_error.is_some()
    }

    pub fn is_idle(&self) -> bool {
        !self.is_busy
    }

    pub fn remember_unavailable_text(&self) -> Option<&'static str> {
        (!self.remember_available).then(|| text(S::Login_KeyringUnavailable))
    }
}

#[derive(Clone)]
pub enum LoginEvent {
    Connected(Arc<MailSession>),
}

pub struct LoginViewModel {
    state: Model<LoginState>,
    store: SettingsStore,
    credentials: Arc<dyn CredentialStore>,
    transports: Arc<dyn TransportFactory>,
    clock: Clock,
    can_auto_connect: bool,
    cancel: Notify,
    events: broadcast::Sender<LoginEvent>,
    /// The app's live preferences, given to the session; without them the session reads its own from the store.
    preferences: Option<Model<UserPreferences>>,
    /// The app's color sets, given to the session.
    color_sets: Option<ColorSetLibrary>,
}

/// How a connection attempt ended, before it is shown.
enum Failure {
    PasswordMissing,
    BadServerAddress,
    Autodiscover(EwsError),
    Mailbox(EwsError),
    Transport(TransportError),
}

impl LoginViewModel {
    /// Fills the fields from the saved account, with its password from the keyring when it was remembered.
    pub fn new(
        store: SettingsStore,
        credentials: Arc<dyn CredentialStore>,
        transports: Arc<dyn TransportFactory>,
        clock: Clock,
    ) -> LoginViewModel {
        let saved = store.load();
        let remember_available = credentials.is_available();
        let user = saved.effective_user_name();
        let password = if saved.remember_password && !user.is_empty() && remember_available {
            credentials.get_password(&user)
        } else {
            None
        };
        let has_password = password.as_ref().is_some_and(|p| !p.expose_secret().is_empty());
        let can_auto_connect = store.exists() && !saved.email.is_empty() && has_password;
        let missing = store.exists() && saved.remember_password && remember_available && !has_password;
        let state = LoginState {
            show_server_field: !saved.ews_url.is_empty(),
            email: saved.email,
            user_name: saved.user_name,
            ews_url: saved.ews_url,
            password: password.unwrap_or_else(|| SecretString::from("")),
            remember_password: saved.remember_password && remember_available,
            remember_available,
            is_busy: false,
            connecting_text: None,
            error_message: missing.then(|| text(S::Login_SavedPasswordMissing).to_owned()),
            password_error: None,
            server_error: None,
            is_finding_server: false,
            server_found: false,
            is_connected: false,
        };
        LoginViewModel {
            state: Model::new(state),
            store,
            credentials,
            transports,
            clock,
            can_auto_connect,
            cancel: Notify::new(),
            events: broadcast::channel(4).0,
            preferences: None,
            color_sets: None,
        }
    }

    /// The session this signs in to shares these color sets (the app's, which the windows follow).
    pub fn with_color_sets(mut self, library: ColorSetLibrary) -> LoginViewModel {
        self.color_sets = Some(library);
        self
    }

    /// The session this signs in to shares these preferences (the app's, which the window's theme follows).
    pub fn with_preferences(mut self, preferences: Model<UserPreferences>) -> LoginViewModel {
        self.preferences = Some(preferences);
        self
    }

    /// The sign-in page after signing out (C# `ShowLogin(autoConnect: false)`): the saved account's fields; it never
    /// connects by itself, even if the keyring still answers with the password.
    pub fn after_sign_out(
        store: SettingsStore,
        credentials: Arc<dyn CredentialStore>,
        transports: Arc<dyn TransportFactory>,
        clock: Clock,
    ) -> LoginViewModel {
        let mut login = LoginViewModel::new(store, credentials, transports, clock);
        login.can_auto_connect = false;
        login
    }

    /// The sign-in page after the server refused the password while signed in (C# `ShowLogin(autoConnect: false)`):
    /// the saved account's fields, an empty password and the reason. It never connects by itself, so the refused
    /// password in the keyring is not sent again (enough wrong passwords lock the account); it leaves the keyring, so
    /// the next start does not send it either.
    pub fn after_password_refused(
        store: SettingsStore,
        credentials: Arc<dyn CredentialStore>,
        transports: Arc<dyn TransportFactory>,
        clock: Clock,
    ) -> LoginViewModel {
        let user = store.load().effective_user_name();
        let mut login = LoginViewModel::new(store, credentials, transports, clock);
        login.can_auto_connect = false;
        if !user.is_empty() {
            let _ = login.credentials.remove_password(&user);
        }
        login.state.update(|s| {
            s.password = SecretString::from("");
            s.error_message = Some(text(S::Mail_PasswordRefused).to_owned());
        });
        login
    }

    pub fn state(&self) -> &Model<LoginState> {
        &self.state
    }

    pub fn events(&self) -> broadcast::Receiver<LoginEvent> {
        self.events.subscribe()
    }

    /// The saved settings are complete enough to connect without the user.
    pub fn can_auto_connect(&self) -> bool {
        self.can_auto_connect
    }

    pub fn set_email(&self, email: &str) {
        self.state.update(|s| s.email = email.to_owned());
    }

    pub fn set_user_name(&self, user_name: &str) {
        self.state.update(|s| s.user_name = user_name.to_owned());
    }

    pub fn set_password(&self, password: SecretString) {
        self.state.update(|s| {
            s.password = password;
            s.password_error = None;
        });
    }

    pub fn set_ews_url(&self, url: &str) {
        self.state.update(|s| {
            s.ews_url = url.to_owned();
            s.server_error = None;
        });
    }

    /// Ignored while there is no keyring.
    pub fn set_remember_password(&self, remember: bool) {
        self.state.update(|s| s.remember_password = remember && s.remember_available);
    }

    pub fn show_server(&self) {
        self.state.update(|s| s.show_server_field = true);
    }

    pub fn can_connect(&self) -> bool {
        self.state.read(|s| !s.is_busy && s.email.contains('@'))
    }

    /// Stops connecting; the fields unlock and no error is shown.
    pub fn cancel(&self) {
        self.cancel.notify_waiters();
    }

    /// Checks the fields, finds the server with Autodiscover when no address is typed, signs in to the mailbox, then
    /// saves the settings and (when asked) the password, and sends [`LoginEvent::Connected`].
    pub async fn connect(&self) {
        if !self.can_connect() {
            return;
        }
        let (account, password) = self.state.update(|s| {
            s.error_message = None;
            s.password_error = None;
            s.server_error = None;
            let account = AccountSettings {
                email: s.email.trim().to_owned(),
                user_name: s.user_name.trim().to_owned(),
                ews_url: s.ews_url.trim().to_owned(),
                remember_password: s.remember_password && s.remember_available,
            };
            (account, s.password.clone())
        });
        if password.expose_secret().is_empty() {
            self.show(Failure::PasswordMissing);
            return;
        }

        self.state.update(|s| s.is_busy = true);
        let user = account.effective_user_name();
        let result = tokio::select! {
            r = self.sign_in(account, password.clone()) => Some(r),
            _ = self.cancel.notified() => None,
        };
        match result {
            Some(Ok(session)) => {
                self.state.update(|s| s.is_connected = true);
                let _ = self.events.send(LoginEvent::Connected(Arc::new(session)));
            }
            Some(Err(failure)) => {
                if matches!(failure, Failure::Autodiscover(EwsError::PasswordRefused) | Failure::Mailbox(EwsError::PasswordRefused)) {
                    self.forget_if_remembered(&user, &password);
                }
                self.show(failure);
            }
            None => {}
        }
        self.state.update(|s| {
            s.is_finding_server = false;
            s.server_found = false;
            s.connecting_text = None;
            s.is_busy = false;
        });
    }

    async fn sign_in(&self, mut account: AccountSettings, password: SecretString) -> Result<MailSession, Failure> {
        let creds = Credentials { user: account.effective_user_name(), password: password.clone() };
        let transport = self.transports.create(creds).map_err(Failure::Transport)?;
        let url = if account.ews_url.is_empty() {
            self.state.update(|s| s.is_finding_server = true);
            let url = discover_ews_url(&account.email, transport.clone()).await.map_err(Failure::Autodiscover)?;
            account.ews_url = url.to_string();
            self.state.update(|s| {
                s.is_finding_server = false;
                s.server_found = true;
                s.ews_url = account.ews_url.clone();
            });
            url
        } else {
            match Url::parse(&account.ews_url) {
                Ok(u) if u.scheme() == "https" && u.host_str().is_some() => u,
                _ => return Err(Failure::BadServerAddress),
            }
        };

        let host = url.host_str().unwrap_or_default().to_owned();
        self.state.update(|s| s.connecting_text = Some(fmt(S::Login_ConnectingFormat, &[&host])));
        let client = EwsClient::new(url, transport, ClientOptions::default());
        // Proves the password and the access to the mailbox.
        client.get_well_known_folder_ids().await.map_err(Failure::Mailbox)?;

        let preferences = self.preferences.clone().unwrap_or_else(|| Model::new(self.store.load_preferences()));
        // The access of agents and the panel was allowed for the last account's calendar, not for another one's.
        if self.store.load().email.trim().to_lowercase() != account.email.to_lowercase() && preferences.read(UserPreferences::shares_calendar) {
            preferences.update(UserPreferences::stop_sharing_calendar);
        }
        if self.store.save(&account).is_err() {
            crate::diagnostics::log("save_settings", "failed");
        }
        let user = account.effective_user_name();
        if account.remember_password {
            if let Err(e) = self.credentials.save_password(&user, &password) {
                // Not fatal: the user is signed in and is asked again next time.
                crate::diagnostics::log("save_password", &e);
            }
        } else {
            let _ = self.credentials.remove_password(&user);
        }
        let session = MailSession::with_preferences(client, account, preferences, self.clock.clone());
        Ok(match self.color_sets.clone() {
            Some(library) => session.with_color_sets(library),
            None => session,
        })
    }

    /// The server refused the password the keyring keeps: it leaves the keyring, so it is not sent again at the next
    /// start. A mistyped one leaves the remembered one alone.
    fn forget_if_remembered(&self, user: &str, refused: &SecretString) {
        if self.credentials.get_password(user).is_some_and(|p| p.expose_secret() == refused.expose_secret()) {
            let _ = self.credentials.remove_password(user);
        }
    }

    fn show(&self, failure: Failure) {
        self.state.update(|s| match failure {
            Failure::PasswordMissing => s.password_error = Some(text(S::Login_PasswordRequired).to_owned()),
            Failure::BadServerAddress => s.server_error = Some(text(S::Login_EwsUrlInvalid).to_owned()),
            Failure::Autodiscover(EwsError::PasswordRefused) => {
                s.password_error = Some(text(S::Autodiscover_AuthFailed).to_owned())
            }
            Failure::Autodiscover(e @ EwsError::AutodiscoverNotFound(_)) => {
                s.show_server_field = true;
                s.server_error = Some(describe(&e));
            }
            Failure::Mailbox(EwsError::PasswordRefused) => s.password_error = Some(describe(&EwsError::PasswordRefused)),
            Failure::Autodiscover(e) | Failure::Mailbox(e) => s.error_message = Some(describe(&e)),
            Failure::Transport(TransportError::Lost(m) | TransportError::Tls(m)) => {
                s.error_message = Some(fmt(S::Ews_ServerUnreachable, &[&m]))
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::MemoryCredentialStore;
    use crate::test_dir::TestDir;
    use postaci_ews::fake::{ok_body, FakeEwsServer, FakeReply, EWS_URL};
    use secrecy::ExposeSecret;

    const ADDRESS: &str = "deniz@sirket.com";
    const AD1: &str = "https://autodiscover.sirket.com/autodiscover/autodiscover.xml";
    const AD2: &str = "https://sirket.com/autodiscover/autodiscover.xml";

    struct Fake(FakeEwsServer);

    impl TransportFactory for Fake {
        fn create(&self, _creds: Credentials) -> Result<Arc<dyn Transport>, TransportError> {
            Ok(Arc::new(self.0.clone()))
        }
    }

    struct NoKeyring;

    impl CredentialStore for NoKeyring {
        fn get_password(&self, _user: &str) -> Option<SecretString> {
            None
        }
        fn save_password(&self, _user: &str, _password: &SecretString) -> Result<(), String> {
            Err("no keyring".into())
        }
        fn remove_password(&self, _user: &str) -> Result<(), String> {
            Ok(())
        }
        fn is_available(&self) -> bool {
            false
        }
    }

    fn autodiscover_answer(ews: &str) -> FakeReply {
        FakeReply::Status(
            200,
            format!(
                r#"<Autodiscover xmlns="http://schemas.microsoft.com/exchange/autodiscover/responseschema/2006"><Response xmlns="http://schemas.microsoft.com/exchange/autodiscover/outlook/responseschema/2006a"><Account><AccountType>email</AccountType><Action>settings</Action><Protocol><Type>EXPR</Type><EwsUrl>{ews}</EwsUrl></Protocol></Account></Response></Autodiscover>"#
            ),
        )
    }

    fn folders_answer() -> String {
        ok_body("GetFolder", r#"<m:Folders><t:Folder><t:FolderId Id="inbox-id" /></t:Folder></m:Folders>"#)
    }

    struct Setup {
        _dir: TestDir,
        store: SettingsStore,
        server: FakeEwsServer,
        credentials: Arc<dyn CredentialStore>,
    }

    fn setup_with(credentials: Arc<dyn CredentialStore>) -> Setup {
        let dir = TestDir::new();
        let store = SettingsStore::new(dir.path().to_path_buf());
        Setup { _dir: dir, store, server: FakeEwsServer::new(), credentials }
    }

    fn setup() -> Setup {
        setup_with(Arc::new(MemoryCredentialStore::default()))
    }

    impl Setup {
        fn login(&self) -> LoginViewModel {
            LoginViewModel::new(self.store.clone(), self.credentials.clone(), Arc::new(Fake(self.server.clone())), Clock::system())
        }
    }

    fn fill(login: &LoginViewModel, email: &str, password: &str) {
        login.set_email(email);
        login.set_password(SecretString::from(password));
    }

    #[test]
    fn an_empty_user_name_shows_the_address_it_stands_for() {
        let s = setup();
        let login = s.login();
        assert_eq!(login.state().read(|l| l.user_name_placeholder()), "ŞİRKET\\kullanıcı");
        login.set_email(" deniz@sirket.example ");
        assert_eq!(login.state().read(|l| l.user_name_placeholder()), "deniz@sirket.example");
    }

    #[test]
    fn the_server_address_is_open_only_when_one_was_saved() {
        let s = setup();
        assert!(!s.login().state().read(|l| l.show_server_field));
        s.store.save(&AccountSettings { email: "a@b.example".into(), ews_url: EWS_URL.into(), ..Default::default() }).unwrap();
        assert!(s.login().state().read(|l| l.show_server_field));
        let fresh = setup().login();
        fresh.show_server();
        assert!(fresh.state().read(|l| l.show_server_field));
    }

    #[test]
    fn connect_needs_an_address() {
        let s = setup();
        let login = s.login();
        assert!(!login.can_connect());
        login.set_email("deniz");
        assert!(!login.can_connect());
        login.set_email(ADDRESS);
        assert!(login.can_connect());
    }

    #[tokio::test]
    async fn the_session_shares_the_preferences_it_was_given() {
        let s = setup();
        s.server.on("GetFolder", &folders_answer());
        let shared = Model::new(UserPreferences { reading_zoom: 150, ..UserPreferences::default() });
        let login = s.login().with_preferences(shared.clone());
        let mut events = login.events();
        fill(&login, ADDRESS, "parola");
        login.set_ews_url(EWS_URL);
        login.show_server();

        login.connect().await;

        let LoginEvent::Connected(session) = events.try_recv().unwrap();
        assert_eq!(session.preferences.read(|p| p.reading_zoom), 150);
        shared.update(|p| p.reading_zoom = 80);
        assert_eq!(session.preferences.read(|p| p.reading_zoom), 80, "one model, not a copy");
    }

    #[tokio::test]
    async fn another_account_does_not_inherit_the_calendars_sharing() {
        for (saved, allowed) in [(ADDRESS, true), ("Deniz@Sirket.com", true), ("baska@sirket.com", false), ("", false)] {
            let s = setup();
            s.server.on("GetFolder", &folders_answer());
            s.store.save(&AccountSettings { email: saved.into(), ..Default::default() }).unwrap();
            let shared = Model::new(UserPreferences { share_calendar_agents: true, share_calendar_panel: true, ..UserPreferences::default() });
            let login = s.login().with_preferences(shared.clone());
            fill(&login, ADDRESS, "parola");
            login.set_ews_url(EWS_URL);
            login.show_server();
            login.connect().await;
            assert!(login.state().read(|l| l.is_connected));
            assert_eq!(shared.read(|p| (p.share_calendar_agents, p.share_calendar_panel)), (allowed, allowed), "the last account: {saved:?}");
        }
    }

    #[tokio::test]
    async fn the_session_shares_the_color_sets_it_was_given() {
        let s = setup();
        s.server.on("GetFolder", &folders_answer());
        let library = crate::theme::library::ColorSetLibrary::new(None);
        let login = s.login().with_color_sets(library.clone());
        let mut events = login.events();
        fill(&login, ADDRESS, "parola");
        login.set_ews_url(EWS_URL);
        login.show_server();

        login.connect().await;

        let LoginEvent::Connected(session) = events.try_recv().unwrap();
        library.select(Some("Grafit"));
        assert_eq!(session.color_sets.current().name, "Grafit", "one library, not a copy");
    }

    #[tokio::test]
    async fn connect_finds_the_server_with_autodiscover_then_signs_in() {
        let s = setup();
        s.server.on_url(AD1, autodiscover_answer(EWS_URL));
        s.server.on("GetFolder", &folders_answer());
        let login = s.login();
        let mut events = login.events();
        fill(&login, ADDRESS, "parola");
        login.set_remember_password(true);

        login.connect().await;

        let LoginEvent::Connected(session) = events.try_recv().unwrap();
        assert_eq!(session.account.ews_url, EWS_URL);
        assert_eq!(session.account.email, ADDRESS);
        let state = login.state().snapshot();
        assert!(state.is_connected);
        assert!(!state.is_busy);
        assert!(!state.show_server_step());
        assert!(state.connecting_text.is_none());
        assert_eq!(state.ews_url, EWS_URL);
        assert!(!state.has_error());
        assert_eq!(s.credentials.get_password(ADDRESS).unwrap().expose_secret(), "parola");
        assert_eq!(s.store.load().ews_url, EWS_URL);
    }

    #[tokio::test]
    async fn the_steps_show_while_connecting() {
        let s = setup();
        s.server.on_url(AD1, FakeReply::Never);
        let login = Arc::new(s.login());
        fill(&login, ADDRESS, "parola");
        let task = tokio::spawn({
            let login = login.clone();
            async move { login.connect().await }
        });
        wait_until(&login, |l| l.is_finding_server).await;
        assert_eq!(login.state().read(|l| (l.show_server_step(), l.server_step_text())), (true, "Autodiscover ile sunucu aranıyor…".to_owned()));
        login.cancel();
        task.await.unwrap();

        let s = setup();
        s.server.on_reply("GetFolder", FakeReply::Never);
        let login = Arc::new(s.login());
        fill(&login, ADDRESS, "parola");
        login.set_ews_url(EWS_URL);
        let task = tokio::spawn({
            let login = login.clone();
            async move { login.connect().await }
        });
        wait_until(&login, |l| l.connecting_text.is_some()).await;
        assert_eq!(login.state().read(|l| l.connecting_text.clone()).unwrap(), "mail.test.local sunucusuna bağlanılıyor…");
        assert!(!login.state().read(|l| l.show_server_step()));
        login.cancel();
        task.await.unwrap();
    }

    #[tokio::test]
    async fn cancel_stops_connecting_and_unlocks_the_fields() {
        let s = setup();
        s.server.on_url(AD1, FakeReply::Never);
        let login = Arc::new(s.login());
        let mut events = login.events();
        fill(&login, ADDRESS, "parola");
        let task = tokio::spawn({
            let login = login.clone();
            async move { login.connect().await }
        });
        wait_until(&login, |l| l.is_finding_server).await;
        assert!(login.state().read(|l| l.is_busy));
        login.cancel();
        task.await.unwrap();

        let state = login.state().snapshot();
        assert!(!state.is_busy && !state.is_connected && !state.has_error() && !state.show_server_step());
        assert!(events.try_recv().is_err());
        assert!(login.can_connect());
    }

    #[tokio::test]
    async fn a_refused_password_is_shown_under_the_password_field_and_not_retried() {
        let s = setup();
        s.server.on_url(AD1, FakeReply::Status(401, String::new()));
        let login = s.login();
        fill(&login, ADDRESS, "yanlis");

        login.connect().await;

        let state = login.state().snapshot();
        assert!(!state.is_connected);
        assert_eq!(state.password_error.as_deref(), Some("Autodiscover kimlik doğrulaması başarısız. Kullanıcı adı ve parolayı kontrol edin."));
        assert!(state.error_message.is_none());
        assert_eq!(s.server.urls(), [AD1]); // asked once, not again with the same password

        login.set_password(SecretString::from("parol")); // typing again clears it
        assert!(login.state().read(|l| l.password_error.is_none()));
    }

    #[tokio::test]
    async fn a_password_refused_by_the_mailbox_is_shown_under_the_password_field() {
        let s = setup();
        s.server.on_reply("GetFolder", FakeReply::Status(401, String::new()));
        let login = s.login();
        fill(&login, ADDRESS, "yanlis");
        login.set_ews_url(EWS_URL);

        login.connect().await;

        assert_eq!(
            login.state().read(|l| l.password_error.clone()).as_deref(),
            Some("Kimlik doğrulama başarısız. Kullanıcı adı ve parolayı kontrol edin.")
        );
        assert_eq!(s.server.operations(), ["GetFolder"]);
        assert!(s.credentials.get_password(ADDRESS).is_none());
        assert!(!s.store.exists());
    }

    #[tokio::test]
    async fn a_remembered_password_the_server_refuses_leaves_the_keyring_and_a_mistyped_one_does_not() {
        let s = setup();
        s.server.on_reply("GetFolder", FakeReply::Status(401, String::new()));
        s.store.save(&AccountSettings { email: ADDRESS.into(), ews_url: EWS_URL.into(), remember_password: true, ..Default::default() }).unwrap();
        s.credentials.save_password(ADDRESS, &SecretString::from("eski")).unwrap();

        let typed = s.login();
        typed.set_password(SecretString::from("yanlis"));
        typed.connect().await;
        assert_eq!(s.credentials.get_password(ADDRESS).map(|p| p.expose_secret().to_owned()).as_deref(), Some("eski"));

        s.server.on_reply("GetFolder", FakeReply::Status(401, String::new()));
        let automatic = s.login();
        assert!(automatic.can_auto_connect());
        automatic.connect().await; // as at start: the remembered password
        assert!(s.credentials.get_password(ADDRESS).is_none());
        assert!(!s.login().can_auto_connect()); // the next start does not send it again
    }

    #[tokio::test]
    async fn a_missing_password_is_shown_under_the_password_field() {
        let s = setup();
        let login = s.login();
        login.set_email(ADDRESS);
        login.connect().await;
        assert_eq!(login.state().read(|l| l.password_error.clone()).as_deref(), Some("Parolanızı girin."));
        assert!(login.state().read(|l| l.error_message.is_none()));
        assert!(s.server.urls().is_empty());
    }

    #[tokio::test]
    async fn a_server_not_found_opens_its_address_with_the_error() {
        let s = setup();
        s.server.on_url(AD1, FakeReply::Status(404, String::new()));
        s.server.on_url(AD2, FakeReply::Status(404, String::new()));
        s.server.on("GetFolder", &folders_answer());
        let login = s.login();
        fill(&login, ADDRESS, "parola");

        login.connect().await;
        let state = login.state().snapshot();
        assert!(state.show_server_field);
        assert!(state.server_error.as_deref().unwrap().starts_with("Autodiscover EWS adresini bulamadı."));
        assert!(state.error_message.is_none());

        // A wrong address is told there too; changing it clears the error.
        login.set_ews_url("http://mail.test.local/EWS/Exchange.asmx");
        login.connect().await;
        assert_eq!(
            login.state().read(|l| l.server_error.clone()).as_deref(),
            Some("EWS adresi https:// ile başlayan tam bir adres olmalı (ör. https://mail.sirket.com/EWS/Exchange.asmx).")
        );
        login.set_ews_url(EWS_URL);
        assert!(login.state().read(|l| l.server_error.is_none()));

        login.connect().await;
        assert!(login.state().read(|l| l.is_connected));
    }

    #[tokio::test]
    async fn connect_with_remember_saves_the_password_only_in_the_store() {
        let s = setup();
        s.server.on("GetFolder", &folders_answer());
        let login = s.login();
        fill(&login, ADDRESS, "Gizli-Parola-9");
        login.set_ews_url(EWS_URL);
        login.set_remember_password(true);
        login.connect().await;
        assert!(login.state().read(|l| l.is_connected));
        assert_eq!(s.credentials.get_password(ADDRESS).unwrap().expose_secret(), "Gizli-Parola-9");
        for name in ["settings.json", "preferences.json"] {
            let text = std::fs::read_to_string(s._dir.path().join(name)).unwrap_or_default();
            assert!(!text.contains("Gizli-Parola-9"), "{name}");
        }

        // Without "remember", a saved password is removed.
        let s2 = setup_with(s.credentials.clone());
        s2.server.on("GetFolder", &folders_answer());
        let login = s2.login();
        fill(&login, ADDRESS, "Gizli-Parola-9");
        login.set_ews_url(EWS_URL);
        login.set_remember_password(false);
        login.connect().await;
        assert!(s.credentials.get_password(ADDRESS).is_none());
    }

    #[tokio::test]
    async fn saved_settings_with_a_remembered_password_connect_on_their_own() {
        let s = setup();
        s.store.save(&AccountSettings { email: ADDRESS.into(), ews_url: EWS_URL.into(), ..Default::default() }).unwrap();
        assert!(!s.login().can_auto_connect());
        assert_eq!(s.login().state().read(|l| l.error_message.clone()).as_deref(), Some("Kayıtlı parola bulunamadı. Parolanızı girip bağlanın; bir sonraki açılışta tekrar sorulmayacak."));
        s.credentials.save_password(ADDRESS, &SecretString::from("parola")).unwrap();
        let login = s.login();
        assert!(login.can_auto_connect());
        assert!(login.state().read(|l| l.error_message.is_none()));
    }

    #[tokio::test]
    async fn an_unavailable_keyring_disables_remember_with_its_reason() {
        let s = setup_with(Arc::new(NoKeyring));
        s.server.on("GetFolder", &folders_answer());
        let login = s.login();
        let state = login.state().snapshot();
        assert!(!state.remember_available);
        assert!(!state.remember_password);
        assert_eq!(
            state.remember_unavailable_text(),
            Some("Sistem anahtarlığı bulunamadı (GNOME Anahtarlığı, KWallet ya da KeePassXC gibi), bu yüzden parola hatırlanamaz.")
        );
        login.set_remember_password(true);
        assert!(!login.state().read(|l| l.remember_password));
        fill(&login, ADDRESS, "parola");
        login.set_ews_url(EWS_URL);
        login.connect().await;
        assert!(login.state().read(|l| l.is_connected));
        assert!(!s.store.load().remember_password);
    }

    async fn wait_until(login: &LoginViewModel, f: impl Fn(&LoginState) -> bool) {
        for _ in 0..200 {
            if login.state().read(&f) {
                return;
            }
            tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        }
        panic!("never happened");
    }

    #[tokio::test]
    async fn after_the_server_refused_the_password_it_is_asked_for_not_tried_again() {
        let s = setup();
        s.store.save(&AccountSettings { email: ADDRESS.into(), ews_url: EWS_URL.into(), ..Default::default() }).unwrap();
        s.credentials.save_password(ADDRESS, &SecretString::from("eski")).unwrap();
        let login = LoginViewModel::after_password_refused(
            s.store.clone(),
            s.credentials.clone(),
            Arc::new(Fake(s.server.clone())),
            Clock::system(),
        );
        // The keyring's password was the refused one: it is not tried again, the user types the new one.
        assert!(!login.can_auto_connect());
        // Nor on the next start: it leaves the keyring.
        assert!(s.credentials.get_password(ADDRESS).is_none());
        login.state().read(|l| {
            assert_eq!(l.email, ADDRESS);
            assert_eq!(l.password.expose_secret(), "");
            assert_eq!(l.error_message.as_deref(), Some(text(S::Mail_PasswordRefused)));
        });
    }

    #[tokio::test]
    async fn after_signing_out_it_never_connects_by_itself() {
        // C# ShowLogin(autoConnect: false): even a password the keyring would not let go is not used to sign back in.
        let s = setup();
        s.store.save(&AccountSettings { email: ADDRESS.into(), ews_url: EWS_URL.into(), remember_password: true, ..Default::default() }).unwrap();
        s.credentials.save_password(ADDRESS, &SecretString::from("kalan")).unwrap();
        let login = LoginViewModel::after_sign_out(s.store.clone(), s.credentials.clone(), Arc::new(Fake(s.server.clone())), Clock::system());
        assert!(!login.can_auto_connect());
        login.state().read(|l| assert_eq!(l.email, ADDRESS));
    }
}
