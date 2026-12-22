//! The account's connection settings and where they and the preferences are stored (C# `AccountSettings`,
//! `ICredentialStore`, `MemoryCredentialStore`, `SettingsStore`). The password is never in these files: it is in the
//! system keyring, through [`CredentialStore`].

use crate::model::Model;
use crate::preferences::UserPreferences;
use crate::strings::{fmt, S};
use secrecy::SecretString;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;

/// Non-secret connection settings, as settings.json holds them. The Windows file's `UseWindowsAuth` is ignored
/// (Kerberos is not offered).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
pub struct AccountSettings {
    pub email: String,
    /// DOMAIN\\user or UPN; empty means the e-mail address.
    pub user_name: String,
    /// The EWS endpoint; empty means Autodiscover.
    pub ews_url: String,
    pub remember_password: bool,
}

impl Default for AccountSettings {
    fn default() -> Self {
        AccountSettings { email: String::new(), user_name: String::new(), ews_url: String::new(), remember_password: true }
    }
}

impl AccountSettings {
    pub fn effective_user_name(&self) -> String {
        if self.user_name.trim().is_empty() { self.email.trim().to_owned() } else { self.user_name.trim().to_owned() }
    }
}

/// Where passwords are kept: the system keyring in the app, memory in the demo and the tests.
pub trait CredentialStore: Send + Sync {
    fn get_password(&self, user: &str) -> Option<SecretString>;
    fn save_password(&self, user: &str, password: &SecretString) -> Result<(), String>;
    /// Deletes the saved password; none saved is no error. The error says what kind of failure, without the user.
    fn remove_password(&self, user: &str) -> Result<(), String>;
    /// False when there is no keyring to keep the password in ("Remember password" is then off, with the reason).
    fn is_available(&self) -> bool;
}

/// Keeps passwords for as long as the app runs (the demo, which must not write to the keyring).
#[derive(Default)]
pub struct MemoryCredentialStore {
    passwords: Mutex<HashMap<String, SecretString>>,
}

impl CredentialStore for MemoryCredentialStore {
    fn get_password(&self, user: &str) -> Option<SecretString> {
        self.passwords.lock().unwrap().get(&user.to_lowercase()).cloned()
    }

    fn save_password(&self, user: &str, password: &SecretString) -> Result<(), String> {
        self.passwords.lock().unwrap().insert(user.to_lowercase(), password.clone());
        Ok(())
    }

    fn remove_password(&self, user: &str) -> Result<(), String> {
        self.passwords.lock().unwrap().remove(&user.to_lowercase());
        Ok(())
    }

    fn is_available(&self) -> bool {
        true
    }
}

/// settings.json and preferences.json in one folder ([`paths::config_dir`](crate::paths::config_dir) in the app).
#[derive(Debug, Clone)]
pub struct SettingsStore {
    dir: PathBuf,
}

impl SettingsStore {
    pub fn new(dir: PathBuf) -> SettingsStore {
        SettingsStore { dir }
    }

    fn settings_path(&self) -> PathBuf {
        self.dir.join("settings.json")
    }

    fn preferences_path(&self) -> PathBuf {
        self.dir.join("preferences.json")
    }

    pub fn exists(&self) -> bool {
        self.settings_path().is_file()
    }

    /// The saved account, or empty settings when there is none or it cannot be read.
    pub fn load(&self) -> AccountSettings {
        read_json(&self.settings_path())
    }

    pub fn save(&self, settings: &AccountSettings) -> std::io::Result<()> {
        self.write(&self.settings_path(), settings)
    }

    /// Forgets the saved account; the preferences stay.
    pub fn delete_account(&self) {
        let _ = std::fs::remove_file(self.settings_path());
    }

    pub fn load_preferences(&self) -> UserPreferences {
        read_json(&self.preferences_path())
    }

    pub fn save_preferences(&self, preferences: &UserPreferences) -> std::io::Result<()> {
        self.write(&self.preferences_path(), preferences)
    }

    fn write(&self, path: &std::path::Path, value: &impl Serialize) -> std::io::Result<()> {
        std::fs::create_dir_all(&self.dir)?;
        let text = serde_json::to_string_pretty(value).map_err(std::io::Error::other)?;
        std::fs::write(path, text)
    }
}

/// How long the saver waits after a change before writing, so a burst of changes is written once.
const SAVE_PAUSE: Duration = Duration::from_millis(500);

/// Writes the live preferences to preferences.json a moment after they change (C# `SettingsViewModel` saves on every
/// change; here every page changes the same model, so one writer serves them all). A failed write is told in
/// [`error`](PreferenceSaver::error) until a later one succeeds. Stops when dropped.
pub struct PreferenceSaver {
    store: SettingsStore,
    model: Model<UserPreferences>,
    error: Model<Option<String>>,
    task: tokio::task::JoinHandle<()>,
}

impl PreferenceSaver {
    /// Starts watching; needs a tokio runtime.
    pub fn start(store: SettingsStore, model: Model<UserPreferences>) -> PreferenceSaver {
        let error = Model::new(None);
        let mut changes = model.subscribe();
        let (s, m, e) = (store.clone(), model.clone(), error.clone());
        let task = tokio::spawn(async move {
            while changes.changed().await.is_ok() {
                tokio::time::sleep(SAVE_PAUSE).await;
                changes.borrow_and_update();
                report(&e, s.save_preferences(&m.snapshot()));
            }
        });
        PreferenceSaver { store, model, error, task }
    }

    /// The last write's failure ("Ayarlar kaydedilemedi: …"), or None.
    pub fn error(&self) -> &Model<Option<String>> {
        &self.error
    }

    /// Writes now (before the app restarts).
    pub fn flush(&self) -> std::io::Result<()> {
        let result = self.store.save_preferences(&self.model.snapshot());
        let told = result.as_ref().map(|_| ()).map_err(|e| std::io::Error::new(e.kind(), e.to_string()));
        report(&self.error, told);
        result
    }
}

fn report(error: &Model<Option<String>>, result: std::io::Result<()>) {
    let message = result.err().map(|e| {
        crate::diagnostics::log("save_preferences", &format!("{:?}", e.kind()));
        fmt(S::Settings_SaveFailed, &[&e])
    });
    // Only a change wakes the page.
    if error.read(|current| *current != message) {
        error.update(|current| *current = message);
    }
}

impl Drop for PreferenceSaver {
    fn drop(&mut self) {
        self.task.abort();
    }
}

fn read_json<T: Default + for<'de> Deserialize<'de>>(path: &std::path::Path) -> T {
    std::fs::read_to_string(path).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::preferences::MarkAsReadMode;
    use crate::test_dir::TestDir;
    use secrecy::{ExposeSecret, SecretString};

    fn account() -> AccountSettings {
        AccountSettings {
            email: "ali@sirket.example".into(),
            user_name: "SIRKET\\ali".into(),
            ews_url: "https://posta.sirket.example/EWS/Exchange.asmx".into(),
            remember_password: false,
        }
    }

    #[test]
    fn settings_round_trip_through_json() {
        let dir = TestDir::new();
        let store = SettingsStore::new(dir.path().to_path_buf());
        assert!(!store.exists());
        store.save(&account()).unwrap();
        assert!(store.exists());
        assert_eq!(store.load(), account());
        let text = std::fs::read_to_string(dir.path().join("settings.json")).unwrap();
        assert!(text.contains("\"Email\": \"ali@sirket.example\""), "{text}");
        store.delete_account();
        assert!(!store.exists());
        assert_eq!(store.load(), AccountSettings::default());
    }

    #[test]
    fn a_windows_settings_file_with_use_windows_auth_still_loads() {
        let dir = TestDir::new();
        std::fs::write(
            dir.path().join("settings.json"),
            r#"{ "Email": "ali@sirket.example", "UserName": "", "EwsUrl": "", "UseWindowsAuth": true, "RememberPassword": true }"#,
        )
        .unwrap();
        let loaded = SettingsStore::new(dir.path().to_path_buf()).load();
        assert_eq!(loaded.email, "ali@sirket.example");
        assert!(loaded.remember_password);
    }

    #[test]
    fn a_broken_settings_file_gives_empty_settings() {
        let dir = TestDir::new();
        std::fs::write(dir.path().join("settings.json"), "{ not json").unwrap();
        std::fs::write(dir.path().join("preferences.json"), "[]").unwrap();
        let store = SettingsStore::new(dir.path().to_path_buf());
        assert_eq!(store.load(), AccountSettings::default());
        assert_eq!(store.load_preferences(), UserPreferences::default());
    }

    #[test]
    fn preferences_round_trip_with_enum_names() {
        let dir = TestDir::new();
        let store = SettingsStore::new(dir.path().to_path_buf());
        let p = UserPreferences {
            mark_as_read: MarkAsReadMode::AfterDelay,
            collapsed_folders: vec!["AAMk1".into()],
            ..UserPreferences::default()
        };
        store.save_preferences(&p).unwrap();
        assert_eq!(store.load_preferences(), p);
        let text = std::fs::read_to_string(dir.path().join("preferences.json")).unwrap();
        assert!(text.contains("\"MarkAsRead\": \"AfterDelay\""), "{text}");
    }

    #[test]
    fn effective_user_name_falls_back_to_email() {
        let mut a = account();
        assert_eq!(a.effective_user_name(), "SIRKET\\ali");
        a.user_name = "  ".into();
        a.email = " ali@sirket.example ".into();
        assert_eq!(a.effective_user_name(), "ali@sirket.example");
    }

    #[test]
    fn memory_store_saves_and_removes() {
        let store = MemoryCredentialStore::default();
        assert!(store.is_available());
        assert!(store.get_password("ali").is_none());
        store.save_password("ali", &SecretString::from("gizli")).unwrap();
        assert_eq!(store.get_password("ALI").unwrap().expose_secret(), "gizli");
        store.remove_password("Ali").unwrap();
        assert!(store.get_password("ali").is_none());
    }

    #[test]
    fn settings_never_contain_the_password() {
        let dir = TestDir::new();
        let store = SettingsStore::new(dir.path().to_path_buf());
        let credentials = MemoryCredentialStore::default();
        credentials.save_password("ali", &SecretString::from("Parola-123")).unwrap();
        store.save(&account()).unwrap();
        store.save_preferences(&UserPreferences::default()).unwrap();
        for name in ["settings.json", "preferences.json"] {
            let text = std::fs::read_to_string(dir.path().join(name)).unwrap();
            assert!(!text.contains("Parola-123"), "{name}");
            assert!(!text.contains("\"Password\""), "{name}: {text}");
        }
    }

    #[tokio::test(start_paused = true)]
    async fn the_saver_writes_once_for_a_burst() {
        let dir = TestDir::new();
        let store = SettingsStore::new(dir.path().to_path_buf());
        let model = Model::new(UserPreferences::default());
        let saver = PreferenceSaver::start(store.clone(), model.clone());
        let file = dir.path().join("preferences.json");
        model.update(|p| p.reading_zoom = 110);
        model.update(|p| p.reading_zoom = 125);
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        assert!(!file.exists(), "waits for the burst to end");
        tokio::time::sleep(std::time::Duration::from_millis(600)).await;
        assert_eq!(store.load_preferences().reading_zoom, 125);
        let written = std::fs::metadata(&file).unwrap().modified().unwrap();
        tokio::time::sleep(std::time::Duration::from_secs(2)).await;
        assert_eq!(std::fs::metadata(&file).unwrap().modified().unwrap(), written, "nothing changed, nothing written");
        assert_eq!(saver.error().snapshot(), None);
    }

    #[tokio::test(start_paused = true)]
    async fn a_failed_save_is_told_and_cleared_by_the_next() {
        let dir = TestDir::new();
        // A file where the folder should be: the folder cannot be made.
        let blocked = dir.path().join("postaci");
        std::fs::write(&blocked, "not a folder").unwrap();
        let model = Model::new(UserPreferences::default());
        let saver = PreferenceSaver::start(SettingsStore::new(blocked.clone()), model.clone());
        model.update(|p| p.reading_zoom = 110);
        tokio::time::sleep(std::time::Duration::from_secs(1)).await;
        let error = saver.error().snapshot().expect("the failure is told");
        assert!(error.starts_with("Ayarlar kaydedilemedi"), "{error}");

        std::fs::remove_file(&blocked).unwrap();
        model.update(|p| p.reading_zoom = 125);
        tokio::time::sleep(std::time::Duration::from_secs(1)).await;
        assert_eq!(saver.error().snapshot(), None);
        assert_eq!(SettingsStore::new(blocked).load_preferences().reading_zoom, 125);
    }

    #[test]
    fn flush_writes_now() {
        let dir = TestDir::new();
        let store = SettingsStore::new(dir.path().to_path_buf());
        let model = Model::new(UserPreferences { compose_font_size: 14, ..UserPreferences::default() });
        let runtime = tokio::runtime::Builder::new_current_thread().enable_time().build().unwrap();
        let saver = runtime.block_on(async { PreferenceSaver::start(store.clone(), model.clone()) });
        saver.flush().unwrap();
        assert_eq!(store.load_preferences().compose_font_size, 14);
    }

}
