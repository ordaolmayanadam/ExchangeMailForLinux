//! "Remember password" (design 5.2): the password goes to the system keyring through the Secret Service (GNOME
//! Keyring, KWallet, KeePassXC), under the service "Postacı" and the user name. Never to a file. Without a keyring
//! the option is off and the sign-in page says why.

use postaci_core::app_info;
use postaci_core::settings::CredentialStore;
use secrecy::{ExposeSecret, SecretString};

pub struct SecretServiceStore {
    available: bool,
}

impl SecretServiceStore {
    /// Asks the keyring once whether it is there.
    pub fn new() -> SecretServiceStore {
        let available = off_runtime(|| match keyring::Entry::new(app_info::NAME, "") {
            Ok(entry) => matches!(entry.get_password(), Ok(_) | Err(keyring::Error::NoEntry)),
            Err(keyring::Error::Invalid(..)) => probe(),
            Err(_) => false,
        });
        SecretServiceStore { available }
    }
}

impl Default for SecretServiceStore {
    fn default() -> Self {
        SecretServiceStore::new()
    }
}

/// An empty user name is refused by some back ends: ask with a name no account has.
fn probe() -> bool {
    keyring::Entry::new(app_info::NAME, "postaci-probe")
        .map(|e| matches!(e.get_password(), Ok(_) | Err(keyring::Error::NoEntry)))
        .unwrap_or(false)
}

/// The keyring crate drives its D-Bus calls on a runtime of its own; on a thread of its own it cannot meet the app's.
fn off_runtime<T: Send>(f: impl FnOnce() -> T + Send) -> T {
    std::thread::scope(|s| s.spawn(f).join().expect("keyring thread"))
}

impl CredentialStore for SecretServiceStore {
    fn get_password(&self, user: &str) -> Option<SecretString> {
        if !self.available || user.is_empty() {
            return None;
        }
        off_runtime(|| keyring::Entry::new(app_info::NAME, user).ok()?.get_password().ok().map(SecretString::from))
    }

    fn save_password(&self, user: &str, password: &SecretString) -> Result<(), String> {
        if !self.available {
            return Err("no keyring".into());
        }
        off_runtime(|| {
            keyring::Entry::new(app_info::NAME, user)
                .and_then(|e| e.set_password(password.expose_secret()))
                .map_err(|e| error_kind(&e))
        })
    }

    fn remove_password(&self, user: &str) -> Result<(), String> {
        if !self.available || user.is_empty() {
            return Ok(());
        }
        off_runtime(|| match keyring::Entry::new(app_info::NAME, user).and_then(|e| e.delete_credential()) {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(error_kind(&e)),
        })
    }

    fn is_available(&self) -> bool {
        self.available
    }
}

/// What went wrong, without the user name or the password (they are in some of the error texts).
fn error_kind(e: &keyring::Error) -> String {
    match e {
        keyring::Error::NoStorageAccess(_) => "keyring locked or not reachable",
        keyring::Error::PlatformFailure(_) => "keyring failure",
        keyring::Error::TooLong(..) => "value too long",
        _ => "keyring error",
    }
    .into()
}
