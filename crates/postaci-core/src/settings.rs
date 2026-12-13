//! The account's connection settings and where they and the preferences are stored (C# `AccountSettings`,
//! `ICredentialStore`, `MemoryCredentialStore`, `SettingsStore`). The password is never in these files: it is in the
//! system keyring, through [`CredentialStore`].

use crate::preferences::UserPreferences;
use secrecy::SecretString;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;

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
    fn remove_password(&self, user: &str);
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

    fn remove_password(&self, user: &str) {
        self.passwords.lock().unwrap().remove(&user.to_lowercase());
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

fn read_json<T: Default + for<'de> Deserialize<'de>>(path: &std::path::Path) -> T {
    std::fs::read_to_string(path).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::preferences::{MarkAsReadMode, UserPreferences};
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
        store.remove_password("Ali");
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
}
