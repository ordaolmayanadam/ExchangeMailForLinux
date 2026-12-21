//! The unread count on the app's launcher (C# `NotificationService.SetBadge`): the `com.canonical.Unity.LauncherEntry`
//! signal, which Ubuntu's dock, Dash to Dock and KDE's task manager show. A desktop without it ignores the signal.

use std::collections::HashMap;
use zbus::zvariant::Value;

/// The app, as the launcher knows it: its installed desktop file.
pub(crate) const APP_URI: &str = "application://io.github.ordaolmayanadam.Postaci.desktop";
const PATH: &str = "/io/github/ordaolmayanadam/Postaci/LauncherEntry";
/// The most the badge shows (C#: the same).
const MAX: u32 = 99;

/// The count shown and whether it shows at all.
pub fn properties(count: u32) -> (i64, bool) {
    (i64::from(count.min(MAX)), count > 0)
}

/// Shows `count` on the launcher; 0 hides it.
pub async fn set(count: u32) {
    let Some(bus) = super::session_bus().await else { return };
    let (shown, visible) = properties(count);
    let mut properties: HashMap<&str, Value<'_>> = HashMap::new();
    properties.insert("count", Value::I64(shown));
    properties.insert("count-visible", Value::Bool(visible));
    if bus.emit_signal(None::<&str>, PATH, "com.canonical.Unity.LauncherEntry", "Update", &(APP_URI, properties)).await.is_err() {
        postaci_core::diagnostics::log("Badge", "not sent");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_badge_caps_at_ninety_nine_and_hides_at_zero() {
        assert_eq!(properties(0), (0, false));
        assert_eq!(properties(7), (7, true));
        assert_eq!(properties(99), (99, true));
        assert_eq!(properties(250), (99, true));
    }
}
