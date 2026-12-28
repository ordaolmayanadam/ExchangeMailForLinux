//! The message frame (C# `HtmlViewer`, design 5.4): the body in an `<iframe srcdoc>` whose `sandbox` lets no script
//! run, the document the core's `prepare` makes (its Content-Security-Policy first), pictures from `postaci://`.
//! A link in the body opens in the default browser; the frame stays.

use dioxus::prelude::*;
use postaci_core::message_html::BodyOptions;
use postaci_core::preferences::UserPreferences;

/// The reading zooms Settings offers (C# `SettingsViewModel.ReadingZooms`), in percent.
pub const READING_ZOOMS: [u32; 8] = [80, 90, 100, 110, 125, 150, 175, 200];

/// The frame's `sandbox`: nothing allowed. No script, form, plugin, pop-up or way out to the page; a link still
/// navigates the frame itself, which is where the app catches it.
pub const SANDBOX: &str = "";

/// The next reading zoom up (`direction` > 0) or down from `current`, staying at the ends (Ctrl+wheel).
pub fn step_zoom(current: u32, direction: i32) -> u32 {
    if direction > 0 {
        READING_ZOOMS.iter().copied().find(|&z| z > current).unwrap_or(READING_ZOOMS[READING_ZOOMS.len() - 1])
    } else {
        READING_ZOOMS.iter().copied().rev().find(|&z| z < current).unwrap_or(READING_ZOOMS[0])
    }
}

/// How the open message's body is shown: dark only while the app is dark and "Koyu ileti gövdeleri" is on; in the
/// dark app otherwise on a light page of its own (C# `PageColorScheme.Light`), as with "Açık arka plan". With the
/// reading font and zoom of Settings; `dark_background` is the color set's dark `messageBackground`.
pub fn body_options(p: &UserPreferences, app_dark: bool, allow_remote: bool, light_background: bool, dark_background: &str) -> BodyOptions {
    BodyOptions {
        allow_remote,
        disarm_links: p.disarm_links,
        dark: app_dark,
        light_background: light_background || !p.dark_message_bodies,
        font_family: p.reading_font_family.clone(),
        override_fonts: p.reading_font_override,
        zoom: p.reading_zoom as f32 / 100.0,
        dark_background: dark_background.to_owned(),
    }
}

/// The body, as the core's `prepare` made it. A new document replaces the frame's whole content.
#[component]
pub fn MessageFrame(document: String, label: String) -> Element {
    rsx! {
        iframe { class: "message-frame", title: "{label}", "sandbox": SANDBOX, "referrerpolicy": "no-referrer", "srcdoc": "{document}" }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use postaci_core::preferences::UserPreferences;

    #[test]
    fn reading_zoom_steps_like_the_settings() {
        assert_eq!(step_zoom(100, 1), 110);
        assert_eq!(step_zoom(110, 1), 125);
        assert_eq!(step_zoom(100, -1), 90);
        assert_eq!(step_zoom(200, 1), 200);
        assert_eq!(step_zoom(80, -1), 80);
        // A value of no step (an old file) goes to the next step that way.
        assert_eq!(step_zoom(105, 1), 110);
        assert_eq!(step_zoom(105, -1), 100);
    }

    fn shown_dark(o: &BodyOptions) -> bool {
        o.dark && !o.light_background
    }

    #[test]
    fn bodies_are_dark_only_in_the_dark_app_with_dark_bodies_on() {
        let mut p = UserPreferences { reading_zoom: 125, reading_font_family: "Noto Serif".into(), ..UserPreferences::default() };
        let o = body_options(&p, true, false, false, "#3A3A42");
        assert!(shown_dark(&o) && !o.allow_remote);
        assert_eq!(o.zoom, 1.25);
        assert_eq!(o.font_family, "Noto Serif");
        assert_eq!(o.dark_background, "#3A3A42");
        assert!(!shown_dark(&body_options(&p, false, false, false, "#3A3A42")));
        // "Açık arka plan" on this message.
        let o = body_options(&p, true, true, true, "#3A3A42");
        assert!(o.allow_remote && !shown_dark(&o) && o.dark);
        // Dark bodies off in the dark app: the message on its own light page, not on the dark one (C# `Light`).
        p.dark_message_bodies = false;
        let o = body_options(&p, true, false, false, "#3A3A42");
        assert!(o.dark && !shown_dark(&o));
    }

    #[test]
    fn links_are_disarmed_only_when_chosen() {
        let link = r#"<a href="https://portal.ornek.com.tr/x">x</a>"#;
        let shown = |p: &UserPreferences| postaci_core::message_html::prepare(link, &body_options(p, false, false, false, ""));
        assert!(shown(&UserPreferences::default()).contains(link));
        assert!(shown(&UserPreferences { disarm_links: true, ..UserPreferences::default() }).contains("https://portal.ornek.com.noclick_tr/x"));
    }

    #[test]
    fn the_frame_lets_no_script_run() {
        assert!(!SANDBOX.contains("allow-scripts"));
        assert!(!SANDBOX.contains("allow-same-origin"));
        assert!(!SANDBOX.contains("allow-forms"));
        assert!(!SANDBOX.contains("allow-top-navigation"));
    }
}
