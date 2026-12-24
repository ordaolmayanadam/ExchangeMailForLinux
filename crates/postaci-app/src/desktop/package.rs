//! The files the packages install for the app (`packaging/`): its desktop entry, written with the program each
//! package starts, and its AppStream record.

/// The desktop entry, with `@EXEC@` where the program goes.
pub const DESKTOP_TEMPLATE: &str = include_str!("../../../../packaging/io.github.ordaolmayanadam.Postaci.desktop");
/// The AppStream record.
pub const METAINFO: &str = include_str!("../../../../packaging/io.github.ordaolmayanadam.Postaci.metainfo.xml");
/// The app's icon (the Windows version's), installed under the app id.
pub const ICON: &str = include_str!("../../assets/icons/postaci.svg");

/// The desktop entry starting `program`.
pub fn desktop_entry(program: &str) -> String {
    DESKTOP_TEMPLATE.replace("@EXEC@", &postaci_core::startup::exec_argument(program))
}

#[cfg(test)]
mod tests {
    use super::*;
    use postaci_core::app_info::{APP_ID, VERSION};

    fn key<'a>(entry: &'a str, name: &str) -> Option<&'a str> {
        entry.lines().find_map(|l| l.strip_prefix(name)?.strip_prefix('='))
    }

    #[test]
    fn the_desktop_entry_names_the_app_by_its_id() {
        let entry = desktop_entry("/usr/bin/postaci");
        assert!(entry.starts_with("[Desktop Entry]\n"));
        assert_eq!(key(&entry, "Exec"), Some("/usr/bin/postaci"));
        assert_eq!(key(&entry, "Icon"), Some(APP_ID));
        // The window's app id: the desktop finds the entry, and so the icon, for the window by it.
        assert_eq!(key(&entry, "StartupWMClass"), Some(APP_ID));
        assert_eq!(key(&entry, "Name"), Some("Postacı"));
        assert_eq!(key(&entry, "Type"), Some("Application"));
        // One main category (Office as a second one drew desktop-file-validate's hint).
        assert_eq!(key(&entry, "Categories"), Some("Network;Email;"));
        assert!(!entry.contains("@EXEC@"));
    }

    #[test]
    fn the_appstream_record_is_the_apps_and_this_versions() {
        assert!(METAINFO.contains(&format!("<id>{APP_ID}</id>")));
        assert!(METAINFO.contains(&format!(r#"<launchable type="desktop-id">{APP_ID}.desktop</launchable>"#)));
        let newest = METAINFO.split("<release ").nth(1).unwrap_or_default();
        assert!(newest.starts_with(&format!(r#"version="{VERSION}""#)), "the newest release is this one: {newest}");
        assert!(METAINFO.contains("<project_license>MIT</project_license>"));
        assert!(METAINFO.contains("<binary>postaci</binary>"));
    }

    #[test]
    fn the_panel_widget_is_this_version_and_stands_for_the_clock() {
        let widget: serde_json::Value = serde_json::from_str(include_str!("../../../../plasma/package/metadata.json")).unwrap();
        assert_eq!(widget["KPlugin"]["Id"], format!("{APP_ID}.Calendar"));
        assert_eq!(widget["KPlugin"]["Version"], VERSION);
        assert_eq!(widget["X-Plasma-Provides"], serde_json::json!(["org.kde.plasma.time", "org.kde.plasma.date"]), "offered in the clock's place");
        let settings = include_str!("../../../../plasma/package/contents/config/main.xml");
        assert!(settings.contains(&format!("<default>{APP_ID}</default>")), "it asks the app, not the demo");
    }

    #[test]
    fn a_program_path_with_spaces_is_quoted() {
        let entry = desktop_entry("/home/u/Uygulamalar ve Araçlar/Postaci.AppImage");
        assert!(entry.contains("\nExec=\"/home/u/Uygulamalar ve Araçlar/Postaci.AppImage\"\n"), "{entry}");
        assert!(desktop_entry("/usr/bin/postaci").contains("\nExec=/usr/bin/postaci\n"));
    }

    /// The release page shows this section (`packaging/release-notes.sh`).
    #[test]
    fn the_change_log_starts_with_this_version() {
        let log = include_str!("../../../../CHANGELOG.md");
        let newest = log.split("\n## ").nth(1).unwrap_or_default();
        let (heading, notes) = newest.split_once('\n').unwrap_or_default();
        assert!(heading.starts_with(&format!("{VERSION} (")), "{heading}");
        assert!(!notes.trim().is_empty(), "what changed");
    }

    #[test]
    fn the_rpms_newest_change_is_this_version() {
        let spec = include_str!("../../../../packaging/rpm/postaci.spec");
        let newest = spec.split("%changelog\n").nth(1).and_then(|c| c.lines().next()).unwrap_or_default();
        assert!(newest.ends_with(&format!(" - {VERSION}-1")), "{newest}");
        assert!(spec.contains(&format!("%global app_id {APP_ID}")));
    }
}
