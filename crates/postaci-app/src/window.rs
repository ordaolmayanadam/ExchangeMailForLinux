//! Where the window buttons go: the desktop's own order (GNOME's `button-layout`, which KDE's GTK settings write too),
//! so the app's title bar matches the other windows.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowButton {
    Minimize,
    Maximize,
    Close,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ButtonLayout {
    pub left: Vec<WindowButton>,
    pub right: Vec<WindowButton>,
}

impl Default for ButtonLayout {
    /// What most desktops use: minimize, maximize and close on the right.
    fn default() -> Self {
        ButtonLayout { left: Vec::new(), right: vec![WindowButton::Minimize, WindowButton::Maximize, WindowButton::Close] }
    }
}

/// `button-layout` as gsettings prints it ("'appmenu:minimize,maximize,close'"): the buttons before the colon go
/// left, the rest right; names other than these three (appmenu, icon, spacer) are left out. A value with no button,
/// or without a colon, gives the default, so the window can always be closed.
pub fn parse_button_layout(value: &str) -> ButtonLayout {
    let value = value.trim().trim_matches('\'');
    let Some((left, right)) = value.split_once(':') else { return ButtonLayout::default() };
    let buttons = |side: &str| -> Vec<WindowButton> {
        side.split(',')
            .filter_map(|name| match name.trim() {
                "minimize" => Some(WindowButton::Minimize),
                "maximize" => Some(WindowButton::Maximize),
                "close" => Some(WindowButton::Close),
                _ => None,
            })
            .collect()
    };
    let layout = ButtonLayout { left: buttons(left), right: buttons(right) };
    if layout.left.is_empty() && layout.right.is_empty() { ButtonLayout::default() } else { layout }
}

/// The desktop's button order, read once at start.
pub fn button_layout() -> ButtonLayout {
    std::process::Command::new("gsettings")
        .args(["get", "org.gnome.desktop.wm.preferences", "button-layout"])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| parse_button_layout(&String::from_utf8_lossy(&o.stdout)))
        .unwrap_or_default()
}

/// Whether the web view draws without DMA-BUF: under WSL (WSLg has no GPU; with DMA-BUF the window manages 6 frames a
/// second and shows after 3 s, without it 60 frames and under a second), unless `WEBKIT_DISABLE_DMABUF_RENDERER` is
/// already set. `proc_version` is `/proc/version`.
pub fn dma_buf_off(proc_version: Option<&str>, already: Option<&str>) -> bool {
    already.is_none() && proc_version.is_some_and(|v| v.to_ascii_lowercase().contains("microsoft"))
}

/// Applies [`dma_buf_off`]. `main` calls it first, before any other thread exists.
pub fn tune_web_view() {
    let version = std::fs::read_to_string("/proc/version").ok();
    let already = std::env::var("WEBKIT_DISABLE_DMABUF_RENDERER").ok();
    if dma_buf_off(version.as_deref(), already.as_deref()) {
        // SAFETY: no other thread exists yet to read the environment.
        unsafe { std::env::set_var("WEBKIT_DISABLE_DMABUF_RENDERER", "1") };
    }
}

/// Every window's settings start here. Dioxus by default answers a Wayland session by writing `GDK_BACKEND=x11` and
/// `WEBKIT_DISABLE_DMABUF_RENDERER=1` into the app's environment once GTK is up: the first window stays on Wayland,
/// but what the app starts inherits them, so a restart came back on XWayland, unscaled. The app stays on Wayland
/// and draws with DMA-BUF; [`tune_web_view`] turns that off where it has to, and so can the person, by setting it.
pub fn web_config() -> dioxus::desktop::Config {
    dioxus::desktop::Config::new().with_disable_dma_buf_on_wayland(false)
}

/// Brings the window to the front (a notification or the tray was clicked): shown, no longer minimized, focused.
/// `token` is the desktop's activation token for the click: GTK's `set_startup_id` hands it on (xdg-activation on
/// Wayland), without which a Wayland desktop may only mark the window as wanting attention.
pub fn bring_to_front(token: Option<String>) {
    let window = dioxus::desktop::window();
    window.set_visible(true);
    window.set_minimized(false);
    #[cfg(target_os = "linux")]
    if let Some(token) = activation_token(token) {
        use dioxus::desktop::tao::platform::unix::WindowExtUnix;
        use gtk::prelude::GtkWindowExt;
        window.window.gtk_window().set_startup_id(&token);
    }
    #[cfg(not(target_os = "linux"))]
    let _ = activation_token(token);
    window.set_focus();
}

/// The app id of the windows (Wayland's `app_id`, X11's class): GTK sends the program name, set to this at start.
pub const APP_ID: &str = postaci_core::app_info::APP_ID;

/// The token to hand to the window: none when the desktop gave none (an empty one included).
fn activation_token(token: Option<String>) -> Option<String> {
    token.filter(|t| !t.trim().is_empty())
}

/// A window's frame: the desktop's title bar, or the app's own. With its own the window is transparent, so the page
/// can round its corners, and [`own_frame`] makes GTK draw the frame's shadow. Made hidden: GTK takes a frame only
/// before the window is first shown.
pub fn frame(builder: dioxus::desktop::WindowBuilder, system_title_bar: bool) -> dioxus::desktop::WindowBuilder {
    builder.with_decorations(true).with_transparent(!system_title_bar).with_visible(false)
}

/// The radius of a window's corners (CSS `--wr`), for GTK's frame around it.
pub const CORNER_RADIUS: u32 = 8;

/// What GTK draws around a window with the app's title bar: the theme's shadow, as around every other window's frame
/// (a desktop draws none around a window without its title bar), rounded as the page; the window itself transparent,
/// so the page's corners show; a maximized or tiled window square. No colour of its own.
pub fn frame_css() -> String {
    format!(
        "window.postaci-frame, window.postaci-frame > decoration {{ background-color: transparent; }}
window.postaci-frame > decoration {{ border-radius: {CORNER_RADIUS}px; }}
window.postaci-frame.maximized > decoration, window.postaci-frame.tiled > decoration, window.postaci-frame.tiled-top > decoration,
window.postaci-frame.tiled-bottom > decoration, window.postaci-frame.tiled-left > decoration,
window.postaci-frame.tiled-right > decoration {{ border-radius: 0; }}
window.postaci-frame .titlebar {{ min-height: 0; padding: 0; margin: 0; border: none; background: none; box-shadow: none; }}"
    )
}

/// Gives the window GTK's client-side frame without a title bar (the page draws its own): GTK then draws the shadow
/// outside the frame, tells the desktop where the frame is, so it places, snaps and previews the frame alone, and
/// lets the shadow resize the window. Before the window is first shown; false when it was too late.
pub fn own_frame() -> bool {
    #[cfg(target_os = "linux")]
    {
        use dioxus::desktop::tao::platform::unix::WindowExtUnix;
        use gtk::prelude::{CssProviderExt, GtkWindowExt, StyleContextExt, WidgetExt};
        let window = dioxus::desktop::window();
        let gtk_window = window.window.gtk_window();
        if gtk_window.is_realized() {
            return false;
        }
        thread_local!(static CSS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) });
        if !CSS.with(|done| done.replace(true)) {
            let provider = gtk::CssProvider::new();
            if provider.load_from_data(frame_css().as_bytes()).is_ok()
                && let Some(screen) = gtk::prelude::WidgetExt::screen(gtk_window)
            {
                gtk::StyleContext::add_provider_for_screen(&screen, &provider, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);
            }
        }
        // An empty title bar, never shown: the frame is client-side, the title bar the page's.
        let bar = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        bar.set_no_show_all(true);
        gtk_window.set_titlebar(Some(&bar));
        // tao makes a transparent window app-paintable, which keeps GTK from drawing the frame.
        gtk_window.set_app_paintable(false);
        gtk_window.style_context().add_class("postaci-frame");
        true
    }
    #[cfg(not(target_os = "linux"))]
    false
}

/// The main window as it is made. Always hidden: Dioxus then applies the page's changes at once rather than on the
/// next animation frame, which a hidden window never gets (WebKit stops them), so a window hidden later (closed to
/// the tray) would hold up every task of the app, the tray's click among them. The app shows it once its page is
/// drawn ([`start_visibility`]).
pub fn main_window(system_title_bar: bool) -> dioxus::desktop::WindowBuilder {
    use dioxus::desktop::LogicalSize;
    frame(dioxus::desktop::WindowBuilder::new(), system_title_bar)
        .with_title(postaci_core::app_info::NAME)
        .with_visible(false)
        .with_inner_size(LogicalSize::new(1440.0, 900.0))
        .with_min_inner_size(LogicalSize::new(720.0, 480.0))
}

/// How the window starts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Visibility {
    Shown,
    /// Not shown at all: the app waits in the tray.
    Hidden,
    /// On the taskbar only (a start for the tray on a desktop without one: an invisible app could not be reached).
    Minimized,
}

/// The window at a start (C# `App.OnLaunched`): a start for the tray (`--tray`) keeps it hidden when there is a tray
/// and the saved account signs in by itself; signing in that needs the user shows it.
pub fn start_visibility(for_tray: bool, tray: bool, can_auto_connect: bool) -> Visibility {
    match (for_tray && can_auto_connect, tray) {
        (false, _) => Visibility::Shown,
        (true, true) => Visibility::Hidden,
        (true, false) => Visibility::Minimized,
    }
}

/// Closing the main window for good (not to the tray): what made it reachable goes with it, the app's name on the
/// session bus and the tray icon. Compose windows may keep the process running; a later start then opens a window of
/// its own rather than waking this one, whose page is gone.
pub fn close_for_good(release_name: impl FnOnce(), remove_icon: impl FnOnce()) {
    release_name();
    remove_icon();
}

/// What closing the main window does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloseAction {
    /// Hides it to the tray; the first time, a notice says the app still runs.
    Hide { hint: bool },
    Quit,
}

/// Closing the main window (C# `MainWindow.OnClosing`): to the tray when it is there and the preference asks for it.
pub fn close_action(preferences: &postaci_core::preferences::UserPreferences, tray: bool) -> CloseAction {
    if tray && preferences.minimize_to_tray { CloseAction::Hide { hint: !preferences.tray_hint_shown } } else { CloseAction::Quit }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_apps_own_frame_is_transparent_around_its_round_corners() {
        let own = frame(dioxus::desktop::WindowBuilder::new(), false);
        assert!(own.window.decorations && own.window.transparent, "GTK's client-side frame, without its title bar");
        assert!(!own.window.visible, "the frame is set before the window is shown");
        let system = frame(dioxus::desktop::WindowBuilder::new(), true);
        assert!(system.window.decorations && !system.window.transparent, "the desktop draws the system title bar's corners");
        assert!(main_window(false).window.transparent);
    }

    #[test]
    fn gtk_draws_the_own_frame_rounded_as_the_page_and_without_a_colour() {
        let css = frame_css();
        assert!(css.contains(&format!("border-radius: {CORNER_RADIUS}px")));
        assert!(css.contains("window.postaci-frame.maximized > decoration"), "a maximized window is square");
        assert!(!css.contains("box-shadow:") || css.contains("box-shadow: none"), "the theme's shadow");
        assert!(!css.contains('#') && !css.contains("rgb"), "no colour of its own");
    }

    #[test]
    fn the_main_window_is_made_hidden_so_hiding_it_later_does_not_stop_the_app() {
        let builder = main_window(false);
        assert!(!builder.window.visible);
        assert!(main_window(true).window.decorations);
    }

    #[test]
    fn a_start_for_the_tray_never_shows_the_window() {
        assert_eq!(start_visibility(true, true, true), Visibility::Hidden);
        assert_eq!(start_visibility(false, true, true), Visibility::Shown, "an ordinary start");
    }

    #[test]
    fn a_start_for_the_tray_shows_the_window_when_signing_in_needs_the_user() {
        assert_eq!(start_visibility(true, true, false), Visibility::Shown);
    }

    #[test]
    fn without_a_tray_a_start_for_the_tray_is_minimized() {
        assert_eq!(start_visibility(true, false, true), Visibility::Minimized);
        assert_eq!(start_visibility(true, false, false), Visibility::Shown);
    }

    #[test]
    fn the_app_id_is_the_same_everywhere() {
        let id = postaci_core::app_info::APP_ID;
        assert_eq!(APP_ID, id, "the windows' app id");
        assert_eq!(crate::desktop::instance::name(false), Some(id), "the bus name");
        assert_eq!(crate::desktop::notify_dbus::DESKTOP_ENTRY, id, "the notifications' desktop entry");
        assert_eq!(crate::desktop::badge::APP_URI, format!("application://{id}.desktop"), "the launcher badge");
        assert_eq!(crate::desktop::autostart::FILE, format!("{id}.desktop"), "the autostart file");
    }

    #[test]
    fn the_install_names_the_desktop_entry_and_the_icon_by_the_windows_app_id() {
        // The desktop finds a Wayland window's icon through the desktop entry named by its app id; the entry is the
        // packages' own (`packaging/`), starting the installed program.
        let script = include_str!("../../../tools/fedora-kur.sh");
        assert!(script.contains(&format!("packaging/{APP_ID}.desktop")), "the packages' entry");
        assert!(script.contains("s#@EXEC@#$bin_dir/postaci#"), "starting the installed program");
        assert!(script.contains(&format!("\"$apps_dir/{APP_ID}.desktop\"")), "the entry's file");
        assert!(script.contains("icons_dir=\"$HOME/.local/share/icons/hicolor/scalable/apps\""));
        assert!(script.contains(&format!("\"$icons_dir/{APP_ID}.svg\"")), "the icon, by the id");
        // What the install wrote before 1.0, under the old id, goes.
        assert!(script.contains("rm -f \"$apps_dir/postaci.desktop\" \"$icons_dir/postaci.svg\""));
    }

    #[test]
    fn only_a_real_activation_token_is_handed_to_the_window() {
        assert_eq!(activation_token(Some("kwin-42".into())), Some("kwin-42".to_string()));
        assert_eq!(activation_token(Some("  ".into())), None, "a start without one sends an empty token");
        assert_eq!(activation_token(None), None);
    }

    #[test]
    fn closing_for_good_lets_go_of_the_name_and_the_icon() {
        let gone = std::cell::RefCell::new(Vec::new());
        close_for_good(|| gone.borrow_mut().push("name"), || gone.borrow_mut().push("icon"));
        assert_eq!(*gone.borrow(), ["name", "icon"]);
    }

    #[test]
    fn closing_hides_to_the_tray_once_with_a_hint() {
        use postaci_core::preferences::UserPreferences;
        let to_tray = UserPreferences { minimize_to_tray: true, tray_hint_shown: false, ..UserPreferences::default() };
        assert_eq!(close_action(&to_tray, true), CloseAction::Hide { hint: true });
        assert_eq!(close_action(&UserPreferences { tray_hint_shown: true, ..to_tray.clone() }, true), CloseAction::Hide { hint: false });
        assert_eq!(close_action(&to_tray, false), CloseAction::Quit, "no tray: closing quits");
        assert_eq!(close_action(&UserPreferences { minimize_to_tray: false, ..to_tray }, true), CloseAction::Quit);
    }
    use WindowButton::*;

    #[test]
    fn button_layout_parses_gnome_values() {
        assert_eq!(parse_button_layout("'appmenu:minimize,maximize,close'"), ButtonLayout { left: vec![], right: vec![Minimize, Maximize, Close] });
        assert_eq!(parse_button_layout("close,minimize:"), ButtonLayout { left: vec![Close, Minimize], right: vec![] });
        assert_eq!(parse_button_layout("appmenu:close"), ButtonLayout { left: vec![], right: vec![Close] });
    }

    #[test]
    fn button_layout_defaults_when_unreadable() {
        let default = ButtonLayout { left: vec![], right: vec![Minimize, Maximize, Close] };
        assert_eq!(ButtonLayout::default(), default);
        assert_eq!(parse_button_layout(""), default);
        assert_eq!(parse_button_layout("appmenu:"), default);
        assert_eq!(parse_button_layout("rubbish"), default);
    }

    #[test]
    fn under_wsl_the_web_view_draws_without_dma_buf_unless_told_otherwise() {
        let wsl = "Linux version 6.6.87.2-microsoft-standard-WSL2 (root@x) #1 SMP";
        let native = "Linux version 6.12.10-arch1-1 (linux@archlinux) #1 SMP PREEMPT_DYNAMIC";
        assert!(dma_buf_off(Some(wsl), None));
        assert!(!dma_buf_off(Some(native), None));
        assert!(!dma_buf_off(None, None));
        assert!(!dma_buf_off(Some(wsl), Some("0"))); // the user's own choice stays
    }
}

