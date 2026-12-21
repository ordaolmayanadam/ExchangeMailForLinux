//! The product's name (C# `AppInfo`).

pub const NAME: &str = "Postacı";

/// ASCII form for folders, the executable and the keyring entry.
pub const ID: &str = "Postaci";

/// The app's id (reverse DNS on its repository): Wayland's app_id, the desktop file's and the icon's name, the bus
/// name. Folders and the keyring keep [`ID`].
pub const APP_ID: &str = "io.github.ordaolmayanadam.Postaci";

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_name_and_id() {
        assert_eq!(NAME, "Postacı");
        assert_eq!(ID, "Postaci");
        assert!(!VERSION.is_empty());
    }

    #[test]
    fn the_app_id_is_reverse_dns_on_the_repository() {
        // Wayland's app_id, the desktop file's and the icon's name, the bus name: one id.
        assert_eq!(APP_ID, "io.github.ordaolmayanadam.Postaci");
    }
}
