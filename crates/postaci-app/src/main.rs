//! `postaci`: opens the main window. `--demo` and its options: see [`postaci_app::args`].

use dioxus::desktop::{Config, LogicalSize, WindowBuilder};
use postaci_app::args::Args;
use postaci_app::shell::{App, Startup};
use postaci_app::{window, APP_CSS};
use postaci_core::app_info;
use postaci_core::preferences::{AppTheme, UserPreferences};
use postaci_core::strings::{lang_from_preference, set_language};

fn main() {
    let args = Args::from_env();
    // Task 13 reads preferences.json (for --demo from a folder of its own); until then the defaults.
    let mut preferences = UserPreferences::default();
    if let Some(language) = &args.demo_language {
        preferences.language = language.clone();
    }
    match args.demo_theme.as_deref() {
        Some("light") => preferences.theme = AppTheme::Light,
        Some("dark") => preferences.theme = AppTheme::Dark,
        _ => {}
    }
    set_language(lang_from_preference(&preferences.language, std::env::var("LANG").ok().as_deref()));
    let system_title_bar = preferences.system_title_bar;
    Startup::set(Startup { args, preferences, layout: window::button_layout() });
    let config = Config::new()
        .with_window(
            WindowBuilder::new()
                .with_title(app_info::NAME)
                .with_decorations(system_title_bar)
                .with_inner_size(LogicalSize::new(1440.0, 900.0))
                .with_min_inner_size(LogicalSize::new(720.0, 480.0)),
        )
        .with_menu(None)
        .with_disable_context_menu(true)
        .with_custom_head(format!("<style>{APP_CSS}</style>"));
    dioxus::LaunchBuilder::desktop().with_cfg(config).launch(App);
}
