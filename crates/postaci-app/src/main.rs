//! `postaci`: opens the main window. `--demo` and its options: see [`postaci_app::args`].

use postaci_app::args::Args;
use postaci_app::mail::protocol;
use postaci_app::shell::{App, Startup};
use postaci_app::{window, APP_CSS};
use postaci_core::preferences::AppTheme;

fn main() {
    let args = Args::from_env();
    if args.version {
        println!("{}", postaci_app::args::version_line());
        return;
    }
    // Before anything of the window's: no GTK, no single instance, no settings.
    #[cfg(target_os = "linux")]
    if args.mcp {
        // The agent went away while it was answered: nothing is left to do.
        let _ = postaci_app::mcp::run(args.demo);
        return;
    }
    #[cfg(target_os = "linux")]
    if args.remove_desktop_entry {
        use postaci_app::desktop::appimage::{data_dirs, remove};
        match data_dirs().map(|(home, _)| remove(&home)) {
            Some(Ok(true)) => println!("Removed the desktop entry and icon the AppImage put."),
            Some(Ok(false)) => println!("There is no desktop entry the AppImage put."),
            Some(Err(e)) => eprintln!("The desktop entry could not be removed: {}", e.kind()),
            None => eprintln!("The user's data folder is not known."),
        }
        return;
    }
    // The windows' app id, which names the desktop entry (and so the icon) the desktop shows for them.
    #[cfg(target_os = "linux")]
    gtk::glib::set_prgname(Some(window::APP_ID));
    postaci_app::measure::start();
    window::tune_web_view();
    let clear_opened = || postaci_app::mail::attachments::clear_opened(&postaci_core::paths::cache_dir());
    // One Postacı per session: a second start shows the running one's window and leaves, before clearing anything
    // the running one may still use.
    #[cfg(target_os = "linux")]
    {
        use postaci_app::desktop::instance::{claim, go_on_then, keep, name, second_start, Claim, SecondStart};
        let go_on = || match name(args.demo) {
            Some(name) => {
                let wake = (second_start(&args) == SecondStart::Activate).then(|| std::env::var("XDG_ACTIVATION_TOKEN").unwrap_or_default());
                match claim(name, wake) {
                    Claim::First(instance) => {
                        keep(instance);
                        true
                    }
                    Claim::Running => false,
                    Claim::Alone => true,
                }
            }
            None => true,
        };
        if !go_on_then(go_on, clear_opened) {
            return;
        }
        // From an AppImage: its own desktop entry and icon, so the desktop knows its windows and notifications.
        use postaci_app::desktop::appimage::{data_dirs, integrate, running_from};
        if let (Some(appimage), Some((home, system))) = (running_from(), data_dirs())
            && let Err(e) = integrate(&home, &system, &appimage)
        {
            postaci_core::diagnostics::log("AppImage desktop entry", &format!("{:?}", e.kind()));
        }
    }
    #[cfg(not(target_os = "linux"))]
    clear_opened();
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
    let tray_host = postaci_app::tray::host_available();
    Startup::set(Startup::new(args, preferences, window::button_layout()).with_tray_host(tray_host));
    let config = window::web_config()
        // Made hidden; the app shows it once its page is drawn, unless it starts in the tray.
        .with_window(window::main_window(system_title_bar))
        .with_menu(None)
        .with_disable_context_menu(true)
        .with_custom_head(format!("<style>{}{APP_CSS}</style>", postaci_app::font::font_face_css()))
        // The message frame's pictures and attachments; the frame never leaves its own document.
        .with_asynchronous_custom_protocol("postaci", |_id, request, responder| protocol::handle(request, responder))
        .with_navigation_handler(protocol::allow_navigation);
    dioxus::LaunchBuilder::desktop().with_cfg(config).launch(App);
}
