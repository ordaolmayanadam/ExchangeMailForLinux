//! Postacı's desktop interface (Dioxus; WebKitGTK on Linux). The pages draw the core's view models and hold no logic
//! of their own: what a page does is in `postaci-core`.

pub mod args;
pub mod bind;
pub mod compose;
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

    /// A pixel length in a rule's declarations, e.g. `px(".rail", "width:")`.
    fn px(selector: &str, property: &str) -> f64 {
        let declarations = rule(selector);
        let at = declarations.find(property).unwrap_or_else(|| panic!("{selector} has no {property}")) + property.len();
        declarations[at..].split("px").next().unwrap().trim().parse().unwrap()
    }

    #[test]
    fn the_rail_icons_sit_in_the_middle_of_their_buttons() {
        // The rail's icons are 18 px (shell.rs); the button is as wide as the rail.
        assert_eq!(px(".rail-item", "padding:0 "), (px(".rail", "width:") - 18.0) / 2.0);
    }

    #[test]
    fn a_selected_folder_or_message_has_no_bar_beside_it() {
        // Unlike Windows: the highlight alone shows the selection.
        assert!(!APP_CSS.contains(".on::before"), "a bar beside the selection");
    }

    #[test]
    fn the_count_under_the_list_has_no_line_above_it() {
        assert!(!rule(".status").contains("border-top"));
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
