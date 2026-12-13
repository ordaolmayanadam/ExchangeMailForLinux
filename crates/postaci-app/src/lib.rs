//! Postacı's desktop interface (Dioxus; WebKitGTK on Linux). The pages draw the core's view models and hold no logic
//! of their own: what a page does is in `postaci-core`.

pub mod args;
pub mod bind;
pub mod desktop;
pub mod font;
pub mod icons;
pub mod pages;
pub mod session;
#[cfg(target_os = "linux")]
pub mod keyring_store;
pub mod measure;
pub mod mail;
pub mod shell;
pub mod shortcuts;
pub mod theme;
pub mod titlebar;
pub mod window;

/// The page's style: layout, sizes and the Buzul look. Colors come only from the palette's variables.
pub const APP_CSS: &str = include_str!("../assets/app.css");

#[cfg(test)]
mod tests {
    use super::APP_CSS;

    /// The declarations of the rule whose selector is exactly `selector`.
    fn rule(selector: &str) -> &'static str {
        let start = APP_CSS.find(&format!("\n{selector}{{")).unwrap_or_else(|| panic!("no rule {selector}")) + selector.len() + 2;
        &APP_CSS[start..start + APP_CSS[start..].find('}').unwrap()]
    }

    #[test]
    fn the_window_text_uses_the_interface_font() {
        assert!(rule(".win").contains("font-family:var(--ui-font)"));
    }

    #[test]
    fn the_message_list_and_its_rows_are_laid_out_on_their_own() {
        // Without it a scroll step re-lays and repaints the whole window: 10 frames a second instead of 40 (Task 16).
        assert!(rule(".items").contains("contain:strict"));
        assert!(rule(".it").contains("contain:strict"));
        assert!(rule(".dh").contains("contain:strict"));
    }
}
