//! The product's name (C# `AppInfo`).

pub const NAME: &str = "Postacı";

/// ASCII form for folders, the executable and the keyring entry.
pub const ID: &str = "Postaci";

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
}
