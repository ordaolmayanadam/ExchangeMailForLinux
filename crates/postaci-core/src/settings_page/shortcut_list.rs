//! The keyboard shortcuts, for the list in Settings (C# `Helpers/Shortcuts.cs`, same order and groups). The shortcuts
//! themselves are in the app's `shortcuts.rs`; a window probe checks that every one here is handled there.

use crate::strings::S;

/// One shortcut: what it does and its keys, as one or more alternatives (each pressed together).
#[derive(Debug, Clone, PartialEq)]
pub struct ShortcutEntry {
    pub action: S,
    pub alternatives: Vec<Vec<&'static str>>,
    /// Between the alternatives: "veya" (`Common_Or`) when None, "/" for a pair of opposite keys.
    pub separator: Option<&'static str>,
}

/// A group of the list ("Posta", "Takvim"…), so a key used in two places says where.
#[derive(Debug, Clone, PartialEq)]
pub struct ShortcutGroup {
    pub title: S,
    pub items: Vec<ShortcutEntry>,
}

fn s(action: S, alternatives: &[&[&'static str]]) -> ShortcutEntry {
    ShortcutEntry { action, alternatives: alternatives.iter().map(|a| a.to_vec()).collect(), separator: None }
}

pub fn shortcuts() -> Vec<ShortcutGroup> {
    vec![
        ShortcutGroup {
            title: S::Shortcuts_GroupNavigation,
            items: vec![
                s(S::Shortcuts_GoToMail, &[&["Ctrl", "1"]]),
                s(S::Shortcuts_GoToCalendar, &[&["Ctrl", "2"]]),
                s(S::Shortcuts_GoToContacts, &[&["Ctrl", "3"]]),
                s(S::Shortcuts_GoToInbox, &[&["Ctrl", "Shift", "I"]]),
                // The Linux version's own.
                s(S::Palette_LinuxTitle, &[&["Ctrl", "K"]]),
                s(S::Shortcuts_NextPane, &[&["F6"]]),
                s(S::Shortcuts_PreviousPane, &[&["Shift", "F6"]]),
            ],
        },
        ShortcutGroup {
            title: S::Nav_Mail,
            items: vec![
                s(S::Mail_New, &[&["Ctrl", "N"]]),
                s(S::Mail_Reply, &[&["Ctrl", "R"]]),
                s(S::Mail_ReplyAll, &[&["Ctrl", "Shift", "R"]]),
                s(S::Mail_Forward, &[&["Ctrl", "F"]]),
                s(S::Common_Delete, &[&["Ctrl", "D"], &["Delete"]]),
                s(S::Mail_Move, &[&["Ctrl", "Shift", "V"]]),
                s(S::Mail_MarkRead, &[&["Ctrl", "Q"]]),
                s(S::Mail_MarkUnread, &[&["Ctrl", "U"]]),
                s(S::Shortcuts_Print, &[&["Ctrl", "P"]]),
                s(S::Shortcuts_Search, &[&["Ctrl", "E"]]),
                s(S::Shortcuts_SelectAll, &[&["Ctrl", "A"]]),
                ShortcutEntry { separator: Some("/"), ..s(S::Shortcuts_Conversation, &[&["→"], &["←"]]) },
                s(S::Shortcuts_LeaveSelectMode, &[&["Esc"]]),
                s(S::Mail_SendReceive, &[&["F9"]]),
                s(S::Common_Refresh, &[&["F5"]]),
            ],
        },
        ShortcutGroup { title: S::Shortcuts_GroupCompose, items: vec![s(S::Shortcuts_SendDraft, &[&["Ctrl", "Enter"], &["Ctrl", "S"]])] },
        ShortcutGroup { title: S::Nav_Calendar, items: vec![s(S::Shortcuts_NewEvent, &[&["Ctrl", "N"]])] },
        ShortcutGroup { title: S::Nav_Settings, items: vec![s(S::Shortcuts_SearchSettings, &[&["Ctrl", "E"]])] },
    ]
}
