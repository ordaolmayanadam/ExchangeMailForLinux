//! `postaci`: opens the main window. `--demo` and its options: see [`postaci_app::args`].

use dioxus::desktop::{Config, LogicalSize, WindowBuilder};
use postaci_app::args::Args;
use postaci_app::mail::protocol;
use postaci_app::shell::{App, Startup};
use postaci_app::{window, APP_CSS};
use postaci_core::app_info;
use postaci_core::preferences::AppTheme;

fn main() {
    postaci_app::measure::start();
    window::tune_web_view();
    postaci_app::mail::attachments::clear_opened(&postaci_core::paths::cache_dir());
    let args = Args::from_env();
    // One Postacı per session: a second start shows the running one's window and leaves.
    #[cfg(target_os = "linux")]
    if let Some(name) = postaci_app::desktop::instance::name(args.demo) {
        use postaci_app::desktop::instance::{claim, keep, second_start, Claim, SecondStart};
        let wake = (second_start(&args) == SecondStart::Activate).then(|| std::env::var("XDG_ACTIVATION_TOKEN").unwrap_or_default());
        match claim(name, wake) {
            Claim::First(instance) => keep(instance),
            Claim::Running => return,
            Claim::Alone => {}
        }
    }
    // With --demo, from a folder of its own.
    let mut preferences = postaci_app::session::settings_store(&args).load_preferences();
    if let Some(language) = &args.demo_language {
        preferences.language = language.clone();
    }
    match args.demo_theme.as_deref() {
        Some("light") => preferences.theme = AppTheme::Light,
        Some("dark") => preferences.theme = AppTheme::Dark,
        _ => {}
    }
    postaci_app::session::apply_locale(&preferences.language);
    let system_title_bar = preferences.system_title_bar;
    // A start for the tray opens the window hidden; the app shows it when there is no tray or signing in needs the user.
    let hidden = args.tray;
    let tray_host = postaci_app::tray::host_available();
    Startup::set(Startup::new(args, preferences, window::button_layout()).with_tray_host(tray_host));
    let config = Config::new()
        .with_window(
            WindowBuilder::new()
                .with_title(app_info::NAME)
                .with_decorations(system_title_bar)
                .with_visible(!hidden)
                .with_inner_size(LogicalSize::new(1440.0, 900.0))
                .with_min_inner_size(LogicalSize::new(720.0, 480.0)),
        )
        .with_menu(None)
        .with_disable_context_menu(true)
        .with_custom_head(format!("<style>{}{APP_CSS}</style>", postaci_app::font::font_face_css()))
        // The message frame's pictures and attachments; the frame never leaves its own document.
        .with_asynchronous_custom_protocol("postaci", |_id, request, responder| protocol::handle(request, responder))
        .with_navigation_handler(protocol::allow_navigation);
    dioxus::LaunchBuilder::desktop().with_cfg(config).launch(App);
}
