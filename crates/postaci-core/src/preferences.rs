//! User-adjustable behaviour, stored in preferences.json beside settings.json (C# `UserPreferences`).

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum MarkAsReadMode {
    #[default]
    WhenSelected,
    AfterDelay,
    Never,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum AppTheme {
    #[default]
    System,
    Light,
    Dark,
}

/// The same fields and JSON names as the Windows version's preferences.json; a field the file leaves out takes its
/// default, an unknown one is ignored.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
pub struct UserPreferences {
    pub mark_as_read: MarkAsReadMode,
    pub mark_as_read_delay_seconds: u32,
    pub refresh_interval_seconds: u32,
    pub always_show_remote_images: bool,
    /// Linux only: a web link in a message opens with "noclick_" in its host, so its page does not load.
    pub disarm_links: bool,
    /// Plain-text signature from earlier versions; superseded by `signature_html`.
    pub signature: String,
    pub signature_html: String,
    pub theme: AppTheme,
    /// In the dark theme, messages without colors of their own (and the editors) are shown dark too.
    pub dark_message_bodies: bool,
    pub show_notifications: bool,
    pub show_reminders: bool,
    /// Hosts of the organization's own meeting servers, recognized for "Join meeting".
    pub meeting_hosts: String,
    pub minimize_to_tray: bool,
    pub monochrome_tray_icon: bool,
    pub tray_hint_shown: bool,
    pub ui_font_family: String,
    /// Interface text size in percent of the default.
    pub ui_text_scale: u32,
    pub reading_font_family: String,
    pub reading_font_override: bool,
    /// Reading pane zoom in percent.
    pub reading_zoom: u32,
    pub compose_font_family: String,
    pub compose_font_size: u32,
    /// Pane widths in pixels set with the column splitters; 0 = the layout's default.
    pub mail_folder_pane_width: u32,
    pub mail_list_pane_width: u32,
    pub calendar_sidebar_width: u32,
    pub calendar_detail_pane_width: u32,
    pub contacts_list_pane_width: u32,
    pub compact_folder_list: bool,
    /// Message rows with less spacing and without the preview line.
    pub compact_message_list: bool,
    /// Linux only: how many lines of a message its row shows under the subject, 1 or 2.
    pub message_preview_lines: u32,
    pub show_sender_photos: bool,
    pub conversation_view: bool,
    /// A mail search looks in all folders rather than the open one (the last choice is kept).
    pub search_all_folders: bool,
    /// Folders mail was last moved to (ids, most recent first), offered at the top of Move.
    pub recent_move_folders: Vec<String>,
    /// Folders whose subfolders are hidden in the folder list, by id.
    pub collapsed_folders: Vec<String>,
    pub recent_emojis: Vec<String>,
    pub quiet_hours_enabled: bool,
    /// "HH:mm".
    pub quiet_start: String,
    pub quiet_end: String,
    pub quiet_weekends: bool,
    pub quiet_in_meetings: bool,
    pub notify_high_importance: bool,
    pub attachment_reminder: bool,
    /// "tr", "en", or empty to follow the system.
    pub language: String,
    /// Name of the color set in use; empty or unknown = the default set.
    pub color_set: String,
    /// Linux only: the desktop draws the title bar instead of the app (design 5.3); applies after a restart.
    pub system_title_bar: bool,
    /// Linux only: the main window's size as it was left, in logical pixels (0 = the default), and whether it was
    /// maximized; the size is then the one it goes back to. Where it stands is the desktop's to say (Wayland).
    pub window_width: u32,
    pub window_height: u32,
    pub window_maximized: bool,
    /// Linux only: glass panels; off paints them solid, without the blur (design 6.2).
    pub transparent_panels: bool,
    /// Linux only: local agents may read the calendar (`postaci mcp`, stage 9). Off until the user turns it on.
    pub share_calendar_agents: bool,
    /// Linux only: the panel widget may show the calendar (stage 9b). Off until the user turns it on.
    pub share_calendar_panel: bool,
}

impl UserPreferences {
    /// Whether any other program may read the calendar.
    pub fn shares_calendar(&self) -> bool {
        self.share_calendar_agents || self.share_calendar_panel
    }

    /// Ends every other program's access: it was allowed for one account.
    pub fn stop_sharing_calendar(&mut self) {
        self.share_calendar_agents = false;
        self.share_calendar_panel = false;
    }
}

impl Default for UserPreferences {
    fn default() -> Self {
        UserPreferences {
            mark_as_read: MarkAsReadMode::WhenSelected,
            mark_as_read_delay_seconds: 5,
            refresh_interval_seconds: 60,
            always_show_remote_images: false,
            disarm_links: false,
            signature: String::new(),
            signature_html: String::new(),
            theme: AppTheme::System,
            dark_message_bodies: true,
            show_notifications: true,
            show_reminders: true,
            meeting_hosts: String::new(),
            minimize_to_tray: true,
            monochrome_tray_icon: true,
            tray_hint_shown: false,
            ui_font_family: String::new(),
            ui_text_scale: 100,
            reading_font_family: String::new(),
            reading_font_override: false,
            reading_zoom: 100,
            compose_font_family: String::new(),
            compose_font_size: 11,
            mail_folder_pane_width: 0,
            mail_list_pane_width: 0,
            calendar_sidebar_width: 0,
            calendar_detail_pane_width: 0,
            contacts_list_pane_width: 0,
            compact_folder_list: true,
            compact_message_list: false,
            message_preview_lines: 1,
            show_sender_photos: true,
            conversation_view: false,
            search_all_folders: false,
            recent_move_folders: Vec::new(),
            collapsed_folders: Vec::new(),
            recent_emojis: Vec::new(),
            quiet_hours_enabled: false,
            quiet_start: "18:00".to_owned(),
            quiet_end: "09:00".to_owned(),
            quiet_weekends: false,
            quiet_in_meetings: false,
            notify_high_importance: true,
            attachment_reminder: true,
            language: String::new(),
            color_set: String::new(),
            system_title_bar: false,
            window_width: 0,
            window_height: 0,
            window_maximized: false,
            transparent_panels: true,
            share_calendar_agents: false,
            share_calendar_panel: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tray_icon_is_monochrome_unless_chosen() {
        // Linux panels draw their icons in one color (Windows' default is the colored one).
        assert!(UserPreferences::default().monochrome_tray_icon);
        let p: UserPreferences = serde_json::from_str(r#"{ "MonochromeTrayIcon": false }"#).unwrap();
        assert!(!p.monochrome_tray_icon);
    }

    #[test]
    fn the_system_title_bar_is_off_unless_chosen() {
        assert!(!UserPreferences::default().system_title_bar);
        let p: UserPreferences = serde_json::from_str(r#"{ "SystemTitleBar": true }"#).unwrap();
        assert!(p.system_title_bar);
        assert!(serde_json::to_string(&p).unwrap().contains("\"SystemTitleBar\":true"));
    }

    #[test]
    fn the_windows_size_is_kept_and_an_older_file_has_none() {
        let old: UserPreferences = serde_json::from_str("{}").unwrap();
        assert_eq!((old.window_width, old.window_height, old.window_maximized), (0, 0, false));
        let p = UserPreferences { window_width: 1900, window_height: 1100, window_maximized: true, ..old };
        let json = serde_json::to_string(&p).unwrap();
        assert!(json.contains("\"WindowWidth\":1900") && json.contains("\"WindowMaximized\":true"));
        assert_eq!(serde_json::from_str::<UserPreferences>(&json).unwrap(), p);
    }

    #[test]
    fn transparent_panels_are_on_unless_turned_off() {
        assert!(UserPreferences::default().transparent_panels);
        let p: UserPreferences = serde_json::from_str(r#"{ "TransparentPanels": false }"#).unwrap();
        assert!(!p.transparent_panels);
        assert!(serde_json::to_string(&p).unwrap().contains("\"TransparentPanels\":false"));
        let old: UserPreferences = serde_json::from_str("{}").unwrap();
        assert!(old.transparent_panels);
    }

    #[test]
    fn local_agents_read_the_calendar_only_when_allowed() {
        assert!(!UserPreferences::default().share_calendar_agents);
        let old: UserPreferences = serde_json::from_str("{}").unwrap();
        assert!(!old.share_calendar_agents);
        let p: UserPreferences = serde_json::from_str(r#"{ "ShareCalendarAgents": true }"#).unwrap();
        assert!(p.share_calendar_agents);
        assert!(serde_json::to_string(&p).unwrap().contains("\"ShareCalendarAgents\":true"));
    }

    #[test]
    fn the_panel_shows_the_calendar_only_when_allowed() {
        assert!(!UserPreferences::default().share_calendar_panel && !UserPreferences::default().shares_calendar());
        let mut p: UserPreferences = serde_json::from_str(r#"{ "ShareCalendarPanel": true }"#).unwrap();
        assert!(p.share_calendar_panel && !p.share_calendar_agents && p.shares_calendar());
        assert!(serde_json::to_string(&p).unwrap().contains("\"ShareCalendarPanel\":true"));
        p.share_calendar_agents = true;
        p.stop_sharing_calendar();
        assert!(!p.shares_calendar());
    }

    #[test]
    fn missing_preference_fields_take_defaults() {
        let p: UserPreferences = serde_json::from_str(r#"{ "MarkAsRead": "Never", "Theme": "Dark", "Unknown": 1 }"#).unwrap();
        assert_eq!(p.mark_as_read, MarkAsReadMode::Never);
        assert_eq!(p.theme, AppTheme::Dark);
        assert_eq!(p.mark_as_read_delay_seconds, 5);
        assert_eq!(p.refresh_interval_seconds, 60);
        assert!(p.dark_message_bodies);
        assert!(p.show_notifications);
        assert!(p.compact_folder_list);
        assert!(!p.compact_message_list);
        assert_eq!(p.message_preview_lines, 1);
        assert!(p.show_sender_photos);
        assert_eq!(p.quiet_start, "18:00");
        assert_eq!(p.quiet_end, "09:00");
        assert_eq!(p.compose_font_size, 11);
        assert_eq!(p.reading_zoom, 100);
        assert_eq!(p.ui_text_scale, 100);
        assert!(p.notify_high_importance);
        assert!(p.attachment_reminder);
        assert_eq!(p.language, "");
    }

    #[test]
    fn the_defaults_match_the_windows_version() {
        let p = UserPreferences::default();
        assert_eq!(p.mark_as_read, MarkAsReadMode::WhenSelected);
        assert_eq!(p.theme, AppTheme::System);
        assert!(p.minimize_to_tray);
        assert!(!p.conversation_view);
        assert!(!p.search_all_folders);
        assert!(p.recent_move_folders.is_empty());
        assert_eq!(p.mail_folder_pane_width, 0);
    }
}
