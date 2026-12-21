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

/// Brings the window to the front (a notification or the tray was clicked): shown, no longer minimized, focused.
/// `token` is the desktop's activation token for the click. It is not handed to the window yet: that takes GTK's
/// `set_startup_id`, which needs the `gtk` crate. Without it, a Wayland desktop may only mark the window as wanting
/// attention.
pub fn bring_to_front(token: Option<String>) {
    let _ = token;
    let window = dioxus::desktop::window();
    window.set_visible(true);
    window.set_minimized(false);
    window.set_focus();
}

#[cfg(test)]
mod tests {
    use super::*;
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

