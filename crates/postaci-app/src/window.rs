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
}
