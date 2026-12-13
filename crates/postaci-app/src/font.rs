//! The interface font (design 6.1): Plus Jakarta Sans comes with the app (`assets/fonts`, SIL Open Font License,
//! `OFL.txt` beside it) and is given to the page inside the style, so nothing is loaded from anywhere at run time. The
//! "Arayüz yazı tipi" setting (`ui_font_family`) puts another font in its place; empty means the bundled one.

use base64::Engine;

/// The bundled font's family name.
pub const BUNDLED: &str = "Plus Jakarta Sans";

/// Every weight from 200 to 800 in one (variable) file, with the Turkish letters.
static FONT: &[u8] = include_bytes!("../assets/fonts/PlusJakartaSans-wght.ttf");

/// The `@font-face` rule that gives the page the bundled font (a `data:` address: the page's own policy has no
/// other place to load it from).
pub fn font_face_css() -> String {
    format!(
        "@font-face{{font-family:\"{BUNDLED}\";font-style:normal;font-weight:200 800;font-display:block;src:url(data:font/ttf;base64,{}) format(\"truetype\")}}",
        base64::engine::general_purpose::STANDARD.encode(FONT)
    )
}

/// The `--ui-font` the window's text uses: the chosen font, else the bundled one, then the desktop's.
pub fn ui_font_stack(preference: &str) -> String {
    let chosen: String = preference.chars().filter(|c| !matches!(c, '"' | '\'' | '\\' | ';' | '{' | '}' | '<' | '>')).collect();
    match chosen.trim() {
        "" => format!("\"{BUNDLED}\",system-ui,\"Cantarell\",\"Noto Sans\",sans-serif"),
        name => format!("\"{name}\",system-ui,sans-serif"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use base64::Engine;

    #[test]
    fn the_bundled_font_is_given_to_the_page_inside_the_style() {
        let css = font_face_css();
        assert!(css.starts_with("@font-face{font-family:\"Plus Jakarta Sans\";"), "{}", &css[..80]);
        assert!(css.contains("font-weight:200 800;"));
        let data = css.split("base64,").nth(1).and_then(|s| s.split(')').next()).unwrap();
        let font = base64::engine::general_purpose::STANDARD.decode(data).unwrap();
        assert_eq!(font, include_bytes!("../assets/fonts/PlusJakartaSans-wght.ttf"));
    }

    #[test]
    fn the_interface_font_is_the_bundled_one_unless_another_is_chosen() {
        assert!(ui_font_stack("").starts_with("\"Plus Jakarta Sans\","));
        assert!(ui_font_stack("  ").starts_with("\"Plus Jakarta Sans\","));
        assert_eq!(ui_font_stack(" Noto Sans "), "\"Noto Sans\",system-ui,sans-serif");
        // A name never ends the declaration or the rule.
        let odd = ui_font_stack("x\";}body{color:red");
        assert_eq!(odd.matches('"').count(), 2, "{odd}");
        assert!(!odd.contains([';', '{', '}']), "{odd}");
    }
}
