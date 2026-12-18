//! Color arithmetic for color sets (C# `ColorMath`): the WCAG contrast ratio behind the editor's readability notes.
//! Windows checks four colors against fixed backgrounds (white, black, WinUI's page); a Linux set carries its own text
//! and background colors, so each checked color is measured against its counterpart in the same set (design, "Renk
//! seti"). WinUI's accent shades and `ReadableOnPage`/`TextOn` have no use here: the sets name those colors
//! themselves (`onAccent`, `accentText`), and the CSS mixes the status colors (`color-mix`).

use super::Palette;

/// A checked color's contrast with its counterpart, and whether it reaches the minimum.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Readability {
    pub ok: bool,
    pub ratio: f64,
    pub minimum: f64,
}

/// What a color is measured against, and how much contrast it needs: text 4.5, marks and icons 3 (WCAG).
fn counterpart(key: &str) -> Option<(&'static str, f64)> {
    Some(match key {
        "accent" => ("onAccent", 4.5),
        "onAccent" => ("accent", 4.5),
        "text" | "muted" | "accentText" => ("panelSolid", 4.5),
        "messageText" => ("messageBackground", 4.5),
        "messageBackground" => ("messageText", 4.5),
        "warningText" => ("warningBackground", 4.5),
        "warningBackground" => ("warningText", 4.5),
        "importance" | "nowLine" | "icon" | "unread" | "success" => ("panelSolid", 3.0),
        _ => return None,
    })
}

/// The WCAG contrast ratio of two colors, from 1 (the same) to 21 (black and white). Transparency is ignored.
pub fn contrast(a: &str, b: &str) -> f64 {
    let (la, lb) = (luminance(a), luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

/// `color` (`#RRGGBB` or `#RRGGBBAA`) laid over `background` as an opaque `#RRGGBB`; the background's own
/// transparency is ignored.
pub fn over(color: &str, background: &str) -> String {
    let ((r, g, b), a) = (rgb(color), alpha(color));
    let (br, bg, bb) = rgb(background);
    let mix = |c: u8, under: u8| (f64::from(c) * a + f64::from(under) * (1.0 - a)).round() as u8;
    format!("#{:02X}{:02X}{:02X}", mix(r, br), mix(g, bg), mix(b, bb))
}

/// Whether `value`, put in the set as `key` for the light or dark theme, stays readable against its counterpart in
/// the same set; None for colors without a check (the status colors, the backgrounds and tints).
pub fn readability(palette: &Palette, key: &str, dark: bool, value: &str) -> Option<Readability> {
    let (against, minimum) = counterpart(key)?;
    let values = palette.values(dark);
    let other = values.get(against)?;
    // A see-through color is seen over what is behind it: the text over its background, the background over the page.
    let (front, back) = if alpha(value) < 1.0 { (over(value, other), other.clone()) } else { (value.to_owned(), over(other, value)) };
    let ratio = contrast(&front, &back);
    Some(Readability { ok: ratio >= minimum, ratio, minimum })
}

fn luminance(hex: &str) -> f64 {
    let (r, g, b) = rgb(hex);
    let channel = |v: u8| {
        let c = f64::from(v) / 255.0;
        if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * channel(r) + 0.7152 * channel(g) + 0.0722 * channel(b)
}

fn rgb(hex: &str) -> (u8, u8, u8) {
    let byte = |i: usize| hex.get(i..i + 2).and_then(|h| u8::from_str_radix(h, 16).ok()).unwrap_or(0);
    (byte(1), byte(3), byte(5))
}

fn alpha(hex: &str) -> f64 {
    hex.get(7..9).and_then(|h| u8::from_str_radix(h, 16).ok()).map_or(1.0, |a| f64::from(a) / 255.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::default_palette;

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 0.05
    }

    #[test]
    fn contrast_known_pairs() {
        assert!(close(contrast("#000000", "#FFFFFF"), 21.0));
        assert!(close(contrast("#FFFFFF", "#000000"), 21.0));
        assert!(close(contrast("#777777", "#777777"), 1.0));
        assert!(close(contrast("#0D60B2", "#FFFFFF"), 6.3));
    }

    #[test]
    fn readability_thresholds() {
        // Changed for Linux: each color against its counterpart in Buzul.
        let buzul = default_palette();
        let check = |key: &str, dark: bool, value: &str| readability(buzul, key, dark, value).expect(key);
        assert!(check("accent", false, "#1F55E0").ok, "white on a deep blue");
        assert!(!check("accent", false, "#FFD800").ok, "white on yellow");
        assert!(check("text", false, "#16202F").ok);
        assert!(!check("muted", false, "#E0E4EA").ok, "a muted text close to the panel");
        assert!(check("messageBackground", true, "#2C2C2C").ok == (contrast("#2C2C2C", &buzul.dark["messageText"]) >= 4.5));
        let importance = check("importance", false, "#D13438");
        assert!(importance.ok && importance.minimum == 3.0);
        assert!(!check("nowLine", false, "#FFE0E0").ok);
        assert!(check("warningText", false, "#5C4400").ok);
        assert!(check("onAccent", false, "#000000").ratio >= 1.0);
    }

    #[test]
    fn status_colors_get_no_note() {
        for key in ["statusBusy", "statusFree", "bgBase", "accentSoft", "line"] {
            assert_eq!(readability(default_palette(), key, false, "#FFFF00"), None, "{key}");
        }
    }

    #[test]
    fn a_transparent_color_is_measured_over_its_background() {
        assert_eq!(over("#00000080", "#FFFFFF"), "#7F7F7F");
        assert_eq!(over("#123456", "#FFFFFF"), "#123456");
        // Half-transparent dark text on the light panel reads less than the same text opaque.
        let buzul = default_palette();
        let faint = readability(buzul, "text", false, "#16202F40").unwrap();
        let solid = readability(buzul, "text", false, "#16202F").unwrap();
        assert!(faint.ratio < solid.ratio && !faint.ok);
    }
}
