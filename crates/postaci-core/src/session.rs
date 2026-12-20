//! An authenticated connection to one mailbox (C# `MailSession`, `DirectoryPhotos`).

use crate::clock::Clock;
use crate::model::Model;
use crate::preferences::UserPreferences;
use crate::settings::AccountSettings;
use crate::theme::library::ColorSetLibrary;
use postaci_ews::EwsClient;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use tokio::sync::{OnceCell, Semaphore};

/// An authenticated connection to one mailbox, shared by every page.
#[derive(Clone)]
pub struct MailSession {
    pub client: EwsClient,
    pub account: AccountSettings,
    /// Shared, live preferences; the settings page edits these.
    pub preferences: Model<UserPreferences>,
    pub clock: Clock,
    pub photos: DirectoryPhotos,
    /// The color sets and the one in use, which every window of the session follows.
    pub color_sets: ColorSetLibrary,
}

impl MailSession {
    /// Routes every request to the server holding the mailbox (`X-AnchorMailbox`).
    pub fn new(client: EwsClient, account: AccountSettings, preferences: UserPreferences, clock: Clock) -> MailSession {
        MailSession::with_preferences(client, account, Model::new(preferences), clock)
    }

    /// With preferences shared with the rest of the app (the window's theme follows them before and after sign-in).
    pub fn with_preferences(client: EwsClient, account: AccountSettings, preferences: Model<UserPreferences>, clock: Clock) -> MailSession {
        if !account.email.trim().is_empty() {
            client.set_anchor_mailbox(Some(account.email.trim().to_owned()));
        }
        let color_sets = ColorSetLibrary::new(None);
        color_sets.select(Some(&preferences.read(|p| p.color_set.clone())));
        MailSession { photos: DirectoryPhotos::new(client.clone()), client, account, preferences, clock, color_sets }
    }

    /// With the app's color sets (read from its folder, shared with the sign-in page); the preferred one is chosen.
    pub fn with_color_sets(mut self, library: ColorSetLibrary) -> MailSession {
        library.select(Some(&self.preferences.read(|p| p.color_set.clone())));
        self.color_sets = library;
        self
    }
}

type Photo = Option<Arc<Vec<u8>>>;

/// Company directory photos by address, shared by the message list and the contacts page: each address is looked up
/// once per session, a few at a time.
#[derive(Clone)]
pub struct DirectoryPhotos {
    client: EwsClient,
    photos: Arc<Mutex<HashMap<String, Arc<OnceCell<Photo>>>>>,
    /// A list asks for many people at once; a few lookups at a time keep the server unhurried.
    lookups: Arc<Semaphore>,
}

impl DirectoryPhotos {
    pub fn new(client: EwsClient) -> DirectoryPhotos {
        DirectoryPhotos { client, photos: Arc::default(), lookups: Arc::new(Semaphore::new(4)) }
    }

    /// The photo of `address`, or none (outside the company, no photo, an error).
    pub async fn get(&self, address: &str) -> Photo {
        let address = address.trim();
        if address.is_empty() || !address.contains('@') {
            return None;
        }
        let cell = self.photos.lock().unwrap().entry(address.to_lowercase()).or_default().clone();
        cell.get_or_init(|| async {
            let _permit = self.lookups.acquire().await.ok()?;
            self.client.get_directory_person(address).await.ok().flatten()?.photo.map(Arc::new)
        })
        .await
        .clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use postaci_ews::fake::FakeEwsServer;

    const NO_RESULTS: &str = r#"<m:ResolveNamesResponse><m:ResponseMessages><m:ResolveNamesResponseMessage ResponseClass="Error"><m:MessageText>No results were found.</m:MessageText><m:ResponseCode>ErrorNameResolutionNoResults</m:ResponseCode></m:ResolveNamesResponseMessage></m:ResponseMessages></m:ResolveNamesResponse>"#;

    fn session(server: &FakeEwsServer) -> MailSession {
        let account = AccountSettings { email: "ali@sirket.example".into(), ..AccountSettings::default() };
        MailSession::new(server.client(), account, UserPreferences::default(), Clock::system())
    }

    #[test]
    fn a_session_starts_with_the_preferred_color_set() {
        let server = FakeEwsServer::new();
        let account = AccountSettings::default();
        let prefs = UserPreferences { color_set: "Kehribar".into(), ..UserPreferences::default() };
        let session = MailSession::new(server.client(), account, prefs, Clock::system());
        assert_eq!(session.color_sets.current().name, "Kehribar");
        let shared = crate::theme::library::ColorSetLibrary::new(None);
        let session = session.with_color_sets(shared.clone());
        assert_eq!(shared.current().name, "Kehribar", "the preference picks the shared library's set too");
        shared.select(Some("Lagün"));
        assert_eq!(session.color_sets.current().name, "Lagün");
    }

    #[tokio::test]
    async fn the_session_routes_requests_to_the_mailbox() {
        let server = FakeEwsServer::new();
        server.on("ResolveNames", NO_RESULTS);
        let s = session(&server);
        let _ = s.client.get_directory_person("ayse@sirket.example").await;
        assert_eq!(server.anchor_mailboxes().last().unwrap().as_deref(), Some("ali@sirket.example"));
    }

    #[tokio::test]
    async fn a_photo_is_looked_up_once_per_address() {
        let server = FakeEwsServer::new();
        server.on("ResolveNames", NO_RESULTS);
        let s = session(&server);
        assert!(s.photos.get("Ayse@sirket.example").await.is_none());
        let asked = server.operations().len();
        assert!(asked > 0);
        assert!(s.photos.get("ayse@sirket.example").await.is_none());
        assert_eq!(server.operations().len(), asked);
    }

    #[tokio::test]
    async fn no_lookup_for_what_is_not_an_address() {
        let server = FakeEwsServer::new();
        let s = session(&server);
        assert!(s.photos.get("Ayşe Kaya").await.is_none());
        assert!(s.photos.get("  ").await.is_none());
        assert!(server.operations().is_empty());
    }
}
