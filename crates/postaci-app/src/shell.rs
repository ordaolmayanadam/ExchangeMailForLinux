//! The window's frame: the theme, the title bar and (from Task 13) the page.

use crate::args::Args;
use crate::theme::{is_dark, use_system_dark, ThemeRoot};
use crate::titlebar::{ResizeEdges, TitleBar};
use crate::window::ButtonLayout;
use dioxus::prelude::*;
use postaci_core::app_info;
use postaci_core::preferences::UserPreferences;
use postaci_core::theme::default_palette;
use std::sync::OnceLock;

/// What `main` learned before the window opened.
pub struct Startup {
    pub args: Args,
    pub preferences: UserPreferences,
    pub layout: ButtonLayout,
}

static STARTUP: OnceLock<Startup> = OnceLock::new();

impl Startup {
    pub fn set(startup: Startup) {
        let _ = STARTUP.set(startup);
    }

    pub fn get() -> &'static Startup {
        STARTUP.get().expect("main sets the startup state before the window opens")
    }
}

#[component]
pub fn App() -> Element {
    let startup = Startup::get();
    let system_dark = use_system_dark();
    let dark = is_dark(startup.preferences.theme, system_dark());
    let own_title_bar = !startup.preferences.system_title_bar;
    rsx! {
        ThemeRoot { palette: default_palette().clone(), dark,
            if own_title_bar {
                TitleBar { title: app_info::NAME, layout: startup.layout.clone() }
            }
            div { class: "content" }
            if own_title_bar {
                ResizeEdges {}
            }
        }
    }
}
