//! The Application section's shortcut list (C# `SettingsPage.xaml.cs` `BuildShortcutList`): by group, so a key used
//! in two places says where, each key in a key cap. Screen readers hear "Yanıtla: Ctrl+R" on the action.

use super::search::shortcut_anchor;
use dioxus::prelude::*;
use postaci_core::settings_page::shortcut_list::shortcuts;
use postaci_core::strings::{text, S};

pub fn shortcut_list() -> Element {
    let mut n = 0usize;
    let groups: Vec<_> = shortcuts()
        .into_iter()
        .map(|g| {
            let rows: Vec<_> = g
                .items
                .into_iter()
                .map(|item| {
                    let at = n;
                    n += 1;
                    (at, item)
                })
                .collect();
            (g.title, rows)
        })
        .collect();
    rsx! {
        div { class: "srow1 shortcuts",
            for (title, rows) in groups {
                h4 { class: "shortcut-group", {text(title)} }
                for (at, item) in rows {
                    {
                        let separator = item.separator.unwrap_or(text(S::Common_Or));
                        let spoken = item.alternatives.iter().map(|a| a.join("+")).collect::<Vec<_>>().join(&format!(" {separator} "));
                        let action = text(item.action);
                        rsx! {
                            div { id: "{shortcut_anchor(at)}", class: "shortcut-row",
                                span { "aria-label": "{action}: {spoken}", "{action}" }
                                span { class: "keys", "aria-hidden": "true",
                                    for (i, alternative) in item.alternatives.iter().enumerate() {
                                        if i > 0 { span { class: "key-sep", "{separator}" } }
                                        for key in alternative.iter() { kbd { class: "key", "{key}" } }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
