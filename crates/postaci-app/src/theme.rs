//! The palette on the page: every color the CSS uses is a `var(--key)` set here from the color set (design 6.3), in
//! the light or dark values the theme preference and the desktop's color scheme choose.

use crate::bind::use_model;
use dioxus::prelude::*;
use postaci_core::model::Model;
use postaci_core::preferences::{AppTheme, UserPreferences};
use postaci_core::format::{avatar, file_kind};
use postaci_core::theme::library::ColorSetLibrary;
use postaci_core::theme::{css_variables, Palette};

/// Dark or light: the preference, or the desktop's color scheme when it says "system".
pub fn is_dark(theme: AppTheme, system_dark: bool) -> bool {
    match theme {
        AppTheme::Light => false,
        AppTheme::Dark => true,
        AppTheme::System => system_dark,
    }
}

/// The desktop's color scheme, followed while the app runs (the XDG settings portal; light when there is none).
pub fn use_system_dark() -> Signal<bool> {
    let mut dark = use_signal(|| false);
    use_future(move || async move {
        #[cfg(target_os = "linux")]
        {
            use ashpd::desktop::settings::{ColorScheme, Settings};
            use futures_util::StreamExt;
            let Ok(settings) = Settings::new().await else { return };
            if let Ok(scheme) = settings.color_scheme().await {
                dark.set(scheme == ColorScheme::PreferDark);
            }
            let Ok(mut changes) = settings.receive_color_scheme_changed().await else { return };
            while let Some(scheme) = changes.next().await {
                dark.set(scheme == ColorScheme::PreferDark);
            }
        }
        #[cfg(not(target_os = "linux"))]
        let _ = &mut dark;
    });
    dark
}

/// The desktop's color scheme, for the parts that follow the theme themselves (the message body).
#[derive(Clone, Copy)]
pub struct SystemDark(pub Signal<bool>);

/// The window's root: the palette's variables, the Buzul background, and glass panels unless `transparent` is off.
#[component]
pub fn ThemeRoot(
    palette: Palette,
    dark: bool,
    #[props(default = true)] transparent: bool,
    /// The "Arayüz yazı tipi" preference; empty: the bundled font.
    #[props(default)]
    font: String,
    /// The "Boyut" of the interface font, in percent: every text size but the title bar's grows with it.
    #[props(default = 100)]
    scale: u32,
    /// Round corners: the app's own title bar, not maximized.
    #[props(default)]
    rounded: bool,
    children: Element,
) -> Element {
    let variables = format!(
        "{} {} {} --ui-font: {}; --ui-scale: {};",
        css_variables(&palette, dark, transparent),
        avatar::css_variables(dark),
        file_kind::css_variables(),
        crate::font::ui_font_stack(&font),
        f64::from(scale) / 100.0
    );
    let scheme = if dark { "dark" } else { "light" };
    let class = match (transparent, rounded) {
        (true, false) => "win",
        (false, false) => "win solid",
        (true, true) => "win round",
        (false, true) => "win solid round",
    };
    rsx! {
        div { class, "data-m": scheme, style: "{variables} color-scheme: {scheme};", {children} }
    }
}

/// The window's root as the preferences and the color set say, followed while they change: the set, the theme and
/// the panels at once; the interface font and size as the app started (they need a restart, as on Windows), so they
/// come as properties.
#[component]
pub fn LiveTheme(
    preferences: Model<UserPreferences>,
    color_sets: ColorSetLibrary,
    font: String,
    scale: u32,
    #[props(default)] rounded: bool,
    children: Element,
) -> Element {
    let prefs = use_model(&preferences);
    let library = use_model(color_sets.state());
    let system_dark = try_use_context::<SystemDark>().map(|d| (d.0)()).unwrap_or(false);
    rsx! {
        ThemeRoot { palette: library.current.clone(), dark: is_dark(prefs.theme, system_dark),
            transparent: prefs.transparent_panels, font, scale, rounded, {children} }
    }
}

/// The dark message page of the set in use (its dark `messageBackground`), followed while it changes.
pub fn use_message_background(color_sets: &ColorSetLibrary) -> String {
    let library = use_model(color_sets.state());
    library.current.dark["messageBackground"].clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_theme_preference_wins_over_the_desktop() {
        assert!(!is_dark(AppTheme::Light, true));
        assert!(is_dark(AppTheme::Dark, false));
        assert!(is_dark(AppTheme::System, true));
        assert!(!is_dark(AppTheme::System, false));
    }
}
