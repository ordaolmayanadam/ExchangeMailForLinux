//! The About section (C# `SettingsPage.xaml` AboutSection): the name and version, the privacy note, and the
//! diagnostic log's folder.

use super::search::card_anchor;
use crate::icons::Icon;
use dioxus::prelude::*;
use postaci_core::app_info;
use postaci_core::settings_page::layout::CardId;
use postaci_core::strings::{fmt, S};

pub fn about_card() -> Element {
    let version = fmt(S::Settings_VersionFormat, &[&app_info::VERSION]);
    let anchor = card_anchor(CardId::About);
    rsx! {
        div { id: "{anchor}", class: "scard",
            Icon { name: "mail", size: 18 }
            div { class: "sct",
                b { {app_info::NAME} }
                small { "{version}" }
            }
            div {}
        }
    }
}

/// Opens the folder of the diagnostic log; made first when nothing was logged yet.
pub fn open_diagnostics() {
    spawn(async move {
        let dir = postaci_core::paths::state_dir();
        let _ = std::fs::create_dir_all(&dir);
        if !crate::desktop::open_file(&dir).await {
            postaci_core::diagnostics::log("Open diagnostics", "failed");
        }
    });
}
