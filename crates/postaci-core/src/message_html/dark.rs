//! Dark message bodies (C# `DarkMessageColors`): the colors a message sets itself, adapted to the dark page. Light
//! backgrounds darken (white becomes the page), dark text lightens; hues stay, so a blue signature is still blue.
//! Works in OKLab, so lightness changes keep how colors look to the eye.

use regex::{Captures, Regex};
use std::collections::HashMap;
use std::sync::LazyLock;

/// Backgrounds lighter than this are darkened; white becomes the page itself.
const LIGHT_BACKGROUND: f64 = 0.6;
/// Text darker than this is lightened, up to `TEXT_LIGHTEST` for black; this keeps text readable on the page.
const DARK_TEXT: f64 = 0.72;
const TEXT_LIGHTEST: f64 = 0.93;
/// Grays (backgrounds this close to neutral) take the page's own slight tint, so a white table matches the page.
const NEUTRAL: f64 = 0.02;

/// Borders follow the background when light (a light gray rule stays a faint line) and the text when dark (a black
/// rule stays visible).
#[derive(Clone, Copy, PartialEq)]
enum Role {
    Background,
    Foreground,
    Border,
}

/// The message's own colors adapted to the dark page `page` ("#3A3A42"). A message with a dark variant of its own
/// (`prefers-color-scheme`) is left as it is.
pub fn apply(html: &str, page: &str) -> String {
    if html.to_lowercase().contains("prefers-color-scheme") {
        return html.to_owned();
    }
    let Some(page) = parse_hex(page.trim_start_matches('#')).map(to_lab) else { return html.to_owned() };
    let html = STYLE_BLOCK.replace_all(html, |c: &Captures| format!("{}{}{}", &c["open"], declarations(&c["css"], page), &c["close"]));
    TAG.replace_all(&html, |c: &Captures| {
        let tag = &c["name"];
        let attrs = ATTRIBUTE.replace_all(&c["attrs"], |a: &Captures| attribute(a, tag, page));
        format!("{tag}{attrs}")
    })
    .into_owned()
}

/// Black text as it is shown on the dark page: what text without a color of its own is drawn in.
pub fn text(page: &str) -> String {
    parse_hex(page.trim_start_matches('#')).and_then(|p| convert("black", Role::Foreground, false, to_lab(p))).unwrap_or_else(|| "CanvasText".to_owned())
}

fn attribute(a: &Captures, tag: &str, page: Lab) -> String {
    let whole = a.get(0).unwrap();
    let Some(value) = a.name("v1").or(a.name("v2")).or(a.name("v3")) else { return whole.as_str().to_owned() };
    let name = a["n"].to_ascii_lowercase();
    let changed = match name.as_str() {
        "style" => Some(declarations(value.as_str(), page)),
        "bgcolor" => convert(value.as_str(), Role::Background, true, page),
        "color" => convert(value.as_str(), Role::Foreground, true, page),
        "text" | "link" | "vlink" | "alink" if tag.eq_ignore_ascii_case("<body") => convert(value.as_str(), Role::Foreground, true, page),
        _ => None,
    };
    match changed {
        Some(changed) if changed != value.as_str() => {
            let (start, end) = (value.start() - whole.start(), value.end() - whole.start());
            format!("{}{changed}{}", &whole.as_str()[..start], &whole.as_str()[end..])
        }
        _ => whole.as_str().to_owned(),
    }
}

fn declarations(css: &str, page: Lab) -> String {
    DECLARATION
        .replace_all(css, |m: &Captures| {
            let property = m["p"].to_ascii_lowercase();
            let role = if property.starts_with("background") {
                Role::Background
            } else if property == "color" || property.starts_with("text-") {
                Role::Foreground
            } else {
                Role::Border
            };
            let value = VALUE_TOKEN.replace_all(&m["v"], |t: &Captures| match t.name("c") {
                Some(c) => convert(c.as_str(), role, false, page).unwrap_or_else(|| c.as_str().to_owned()),
                None => t[0].to_owned(),
            });
            let whole = m.get(0).unwrap();
            format!("{}{value}", &whole.as_str()[..m.name("v").unwrap().start() - whole.start()])
        })
        .into_owned()
}

fn convert(text: &str, role: Role, legacy: bool, page: Lab) -> Option<String> {
    let (rgb, alpha) = parse(text.trim(), legacy)?;
    let lab = to_lab(rgb);
    let chroma = (lab.a * lab.a + lab.b * lab.b).sqrt();
    let result = if role == Role::Background || role == Role::Border && lab.l > LIGHT_BACKGROUND {
        if lab.l <= LIGHT_BACKGROUND {
            return Some(text.to_owned());
        }
        let l = page.l + (1.0 - lab.l) * (LIGHT_BACKGROUND - page.l) / (1.0 - LIGHT_BACKGROUND);
        if chroma < NEUTRAL { Lab { l, ..page } } else { Lab { l, ..lab } }
    } else {
        if lab.l >= DARK_TEXT {
            return Some(text.to_owned());
        }
        Lab { l: TEXT_LIGHTEST - lab.l * (TEXT_LIGHTEST - DARK_TEXT) / DARK_TEXT, ..lab }
    };
    Some(format_color(to_rgb(result), alpha))
}

type Rgb = (f64, f64, f64);

fn parse(text: &str, legacy: bool) -> Option<(Rgb, f64)> {
    if let Some(hex) = text.strip_prefix('#') {
        return parse_hex(hex).map(|rgb| (rgb, hex_alpha(hex)));
    }
    // HTML attributes also take hex without the #, as browsers do (bgcolor="FFFFFF").
    if legacy && text.len() == 6 && let Some(rgb) = parse_hex(text) {
        return Some((rgb, 1.0));
    }
    // CSS spells every gray also as grey.
    let lower = text.to_ascii_lowercase();
    if let Some(rgb) = NAMED.get(lower.as_str()).or_else(|| NAMED.get(lower.replace("grey", "gray").as_str())) {
        return Some((*rgb, 1.0));
    }
    if let Some(args) = HSL_FUNCTION.captures(text) {
        return parse_hsl(&args["args"]);
    }
    let args = RGB_FUNCTION.captures(text)?;
    let parts: Vec<&str> = args["args"].split([',', ' ', '/']).filter(|p| !p.is_empty()).collect();
    if !(3..=4).contains(&parts.len()) {
        return None;
    }
    let mut channels = [0.0, 0.0, 0.0, 1.0];
    for (i, part) in parts.iter().enumerate() {
        let (number, percent) = match part.strip_suffix('%') {
            Some(n) => (n, true),
            None => (*part, false),
        };
        let v: f64 = number.parse().ok()?;
        channels[i] = (if percent { v / 100.0 } else if i < 3 { v / 255.0 } else { v }).clamp(0.0, 1.0);
    }
    Some(((channels[0], channels[1], channels[2]), channels[3]))
}

fn parse_hsl(args: &str) -> Option<(Rgb, f64)> {
    let parts: Vec<&str> = args.split([',', ' ', '/']).filter(|p| !p.is_empty()).collect();
    if !(3..=4).contains(&parts.len()) {
        return None;
    }
    let share = |p: &str| -> Option<f64> { Some((p.strip_suffix('%')?.parse::<f64>().ok()? / 100.0).clamp(0.0, 1.0)) };
    let hue: f64 = parts[0].strip_suffix("deg").unwrap_or(parts[0]).parse().ok()?;
    let (s, l) = (share(parts[1])?, share(parts[2])?);
    let alpha = match parts.get(3) {
        Some(p) => share(p).or_else(|| p.parse().ok())?.clamp(0.0, 1.0),
        None => 1.0,
    };
    let channel = |n: f64| {
        let k = (n + hue / 30.0).rem_euclid(12.0);
        l - s * l.min(1.0 - l) * (k - 3.0).min(9.0 - k).clamp(-1.0, 1.0)
    };
    Some(((channel(0.0), channel(8.0), channel(4.0)), alpha))
}

fn parse_hex(hex: &str) -> Option<Rgb> {
    if ![3, 4, 6, 8].contains(&hex.len()) || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let channel = |i: usize| {
        let v = if hex.len() <= 4 { u8::from_str_radix(&hex[i..i + 1].repeat(2), 16) } else { u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16) };
        f64::from(v.unwrap_or(0)) / 255.0
    };
    Some((channel(0), channel(1), channel(2)))
}

fn hex_alpha(hex: &str) -> f64 {
    let v = match hex.len() {
        4 => u8::from_str_radix(&hex[3..4].repeat(2), 16).ok(),
        8 => u8::from_str_radix(&hex[6..8], 16).ok(),
        _ => None,
    };
    v.map_or(1.0, |v| f64::from(v) / 255.0)
}

fn format_color((r, g, b): Rgb, alpha: f64) -> String {
    let byte = |v: f64| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    if alpha >= 1.0 {
        format!("#{:02x}{:02x}{:02x}", byte(r), byte(g), byte(b))
    } else {
        let a = format!("{alpha:.3}");
        let a = a.trim_end_matches('0').trim_end_matches('.');
        format!("rgba({},{},{},{a})", byte(r), byte(g), byte(b))
    }
}

#[derive(Clone, Copy)]
struct Lab {
    l: f64,
    a: f64,
    b: f64,
}

// OKLab (Björn Ottosson): sRGB → linear → LMS → Lab, and back.
fn to_lab((r, g, b): Rgb) -> Lab {
    let (r, g, b) = (linear(r), linear(g), linear(b));
    let l = (0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b).cbrt();
    let m = (0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b).cbrt();
    let s = (0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b).cbrt();
    Lab {
        l: 0.2104542553 * l + 0.7936177850 * m - 0.0040720468 * s,
        a: 1.9779984951 * l - 2.4285922050 * m + 0.4505937099 * s,
        b: 0.0259040371 * l + 0.7827717662 * m - 0.8086757660 * s,
    }
}

/// Back to sRGB; a color outside it keeps its lightness and hue and loses as little chroma as needed.
fn to_rgb(lab: Lab) -> Rgb {
    let rgb = linear_rgb(lab);
    if in_gamut(rgb) {
        return encode(rgb);
    }
    let (mut low, mut high) = (0.0, 1.0);
    for _ in 0..20 {
        let mid = (low + high) / 2.0;
        if in_gamut(linear_rgb(Lab { a: lab.a * mid, b: lab.b * mid, ..lab })) {
            low = mid;
        } else {
            high = mid;
        }
    }
    encode(linear_rgb(Lab { a: lab.a * low, b: lab.b * low, ..lab }))
}

fn linear_rgb(lab: Lab) -> Rgb {
    let l = (lab.l + 0.3963377774 * lab.a + 0.2158037573 * lab.b).powi(3);
    let m = (lab.l - 0.1055613458 * lab.a - 0.0638541728 * lab.b).powi(3);
    let s = (lab.l - 0.0894841775 * lab.a - 1.2914855480 * lab.b).powi(3);
    (
        4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s,
        -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s,
        -0.0041960863 * l - 0.7034186147 * m + 1.7076147010 * s,
    )
}

fn in_gamut((r, g, b): Rgb) -> bool {
    [r, g, b].iter().all(|c| (-1e-4..=1.0 + 1e-4).contains(c))
}

fn linear(c: f64) -> f64 {
    if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}

fn gamma(c: f64) -> f64 {
    if c <= 0.0031308 { 12.92 * c } else { 1.055 * c.max(0.0).powf(1.0 / 2.4) - 0.055 }
}

fn encode((r, g, b): Rgb) -> Rgb {
    (gamma(r), gamma(g), gamma(b))
}

static STYLE_BLOCK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?is)(?P<open><style\b[^>]*>)(?P<css>.*?)(?P<close></style\s*>)").unwrap());
static TAG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)(?P<name><[a-z][a-z0-9]*)(?P<attrs>[^>]*)").unwrap());
/// Every attribute in order, so a value that merely contains "color=" is never mistaken for an attribute.
static ATTRIBUTE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"\s*(?P<n>[^\s=/>"']+)(?:\s*=\s*(?:"(?P<v1>[^"]*)"|'(?P<v2>[^']*)'|(?P<v3>[^\s>]+)))?"#).unwrap()
});
/// A ":" right after "a" or "td.x" in a selector never names one of these properties; what comes before the name
/// keeps "-color" in mso-color-alt or background-color from matching on its own (the C# look-behind).
static DECLARATION: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(?:^|[^\w-])(?P<p>background-color|background|color|border(?:-(?:top|right|bottom|left|block|inline)(?:-(?:start|end))?)?(?:-color)?|outline(?:-color)?|text-decoration(?:-color)?|column-rule(?:-color)?)\s*:\s*(?P<v>[^;{}]*)").unwrap()
});
/// url(...) and quoted strings are kept whole, so a file named white.png stays as it is.
static VALUE_TOKEN: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"(?i)url\([^)]*\)|"[^"]*"|'[^']*'|(?P<c>#[0-9a-f]{3,8}\b|(?:rgb|hsl)a?\([^)]*\)|\b[a-z]+\b)"#).unwrap());
static RGB_FUNCTION: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^rgba?\((?P<args>[^)]*)\)$").unwrap());

static HSL_FUNCTION: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^hsla?\((?P<args>[^)]*)\)$").unwrap());

/// The CSS named colors, and the system colors of a page and its text as on a light page (Outlook writes windowtext).
static NAMED: LazyLock<HashMap<&'static str, Rgb>> = LazyLock::new(|| {
    NAMED_COLORS
        .split_whitespace()
        .filter_map(|entry| {
            let (name, hex) = entry.split_once(':')?;
            Some((name, parse_hex(hex)?))
        })
        .collect()
});

const NAMED_COLORS: &str = "aliceblue:f0f8ff antiquewhite:faebd7 aqua:00ffff aquamarine:7fffd4 azure:f0ffff beige:f5f5dc bisque:ffe4c4 \
black:000000 blanchedalmond:ffebcd blue:0000ff blueviolet:8a2be2 brown:a52a2a burlywood:deb887 cadetblue:5f9ea0 chartreuse:7fff00 \
chocolate:d2691e coral:ff7f50 cornflowerblue:6495ed cornsilk:fff8dc crimson:dc143c cyan:00ffff darkblue:00008b darkcyan:008b8b \
darkgoldenrod:b8860b darkgray:a9a9a9 darkgreen:006400 darkkhaki:bdb76b darkmagenta:8b008b darkolivegreen:556b2f darkorange:ff8c00 \
darkorchid:9932cc darkred:8b0000 darksalmon:e9967a darkseagreen:8fbc8f darkslateblue:483d8b darkslategray:2f4f4f darkturquoise:00ced1 \
darkviolet:9400d3 deeppink:ff1493 deepskyblue:00bfff dimgray:696969 dodgerblue:1e90ff firebrick:b22222 floralwhite:fffaf0 \
forestgreen:228b22 fuchsia:ff00ff gainsboro:dcdcdc ghostwhite:f8f8ff gold:ffd700 goldenrod:daa520 gray:808080 green:008000 \
greenyellow:adff2f honeydew:f0fff0 hotpink:ff69b4 indianred:cd5c5c indigo:4b0082 ivory:fffff0 khaki:f0e68c lavender:e6e6fa \
lavenderblush:fff0f5 lawngreen:7cfc00 lemonchiffon:fffacd lightblue:add8e6 lightcoral:f08080 lightcyan:e0ffff \
lightgoldenrodyellow:fafad2 lightgray:d3d3d3 lightgreen:90ee90 lightpink:ffb6c1 lightsalmon:ffa07a lightseagreen:20b2aa \
lightskyblue:87cefa lightslategray:778899 lightsteelblue:b0c4de lightyellow:ffffe0 lime:00ff00 limegreen:32cd32 linen:faf0e6 \
magenta:ff00ff maroon:800000 mediumaquamarine:66cdaa mediumblue:0000cd mediumorchid:ba55d3 mediumpurple:9370db \
mediumseagreen:3cb371 mediumslateblue:7b68ee mediumspringgreen:00fa9a mediumturquoise:48d1cc mediumvioletred:c71585 \
midnightblue:191970 mintcream:f5fffa mistyrose:ffe4e1 moccasin:ffe4b5 navajowhite:ffdead navy:000080 oldlace:fdf5e6 olive:808000 \
olivedrab:6b8e23 orange:ffa500 orangered:ff4500 orchid:da70d6 palegoldenrod:eee8aa palegreen:98fb98 paleturquoise:afeeee \
palevioletred:db7093 papayawhip:ffefd5 peachpuff:ffdab9 peru:cd853f pink:ffc0cb plum:dda0dd powderblue:b0e0e6 purple:800080 \
rebeccapurple:663399 red:ff0000 rosybrown:bc8f8f royalblue:4169e1 saddlebrown:8b4513 salmon:fa8072 sandybrown:f4a460 \
seagreen:2e8b57 seashell:fff5ee sienna:a0522d silver:c0c0c0 skyblue:87ceeb slateblue:6a5acd slategray:708090 snow:fffafa \
springgreen:00ff7f steelblue:4682b4 tan:d2b48c teal:008080 thistle:d8bfd8 tomato:ff6347 turquoise:40e0d0 violet:ee82ee \
wheat:f5deb3 white:ffffff whitesmoke:f5f5f5 yellow:ffff00 yellowgreen:9acd32 window:ffffff canvas:ffffff windowtext:000000 canvastext:000000";

#[cfg(test)]
mod tests {
    use super::*;
    use regex::Regex;

    const PAGE: &str = "#3A3A42";

    fn rgb(hex: &str) -> (u8, u8, u8) {
        let c = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).unwrap();
        (c(1), c(3), c(5))
    }

    fn luminance((r, g, b): (u8, u8, u8)) -> f64 {
        let l = |v: u8| {
            let v = f64::from(v) / 255.0;
            if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * l(r) + 0.7152 * l(g) + 0.0722 * l(b)
    }

    #[test]
    fn white_backgrounds_become_the_page() {
        let html = apply(r#"<body bgcolor=white><table style="background-color:#FFFFFF"><tr><td bgcolor="FFFFFF">x</td></tr></table></body>"#, PAGE);
        assert!(!html.contains("white"));
        assert!(!html.to_lowercase().contains("ffffff"));
        assert_eq!(Regex::new("(?i)#3A3A42").unwrap().find_iter(&html).count(), 3, "{html}");
    }

    #[test]
    fn dark_text_turns_light_and_keeps_its_hue() {
        let html = apply(r##"<p><span style='color:black'>a</span><span style='color:#1F497D'>b</span><font color="#C00000">c</font></p>"##, PAGE);
        let colors: Vec<_> = Regex::new("#[0-9a-f]{6}").unwrap().find_iter(&html).map(|m| rgb(m.as_str())).collect();
        assert_eq!(colors.len(), 3, "{html}");
        for c in &colors {
            assert!(luminance(*c) > 0.35, "{c:?} is still dark");
        }
        assert!(colors[1].2 > colors[1].0, "the signature blue is still blue");
        assert!(colors[2].0 > colors[2].1, "the red is still red");
    }

    #[test]
    fn colors_that_suit_a_dark_page_are_kept() {
        let html = r#"<td style="background:#1F3864;color:#FFFFFF">Banner</td><p style="color:rgb(230,230,230)">x</p>"#;
        assert_eq!(apply(html, PAGE), html);
    }

    #[test]
    fn outlook_style_blocks_and_body_link_colors_are_adapted() {
        let html = concat!(
            "<html><head><style><!-- p.MsoNormal{margin:0cm;font-family:\"Calibri\",sans-serif} a:link{color:#0563C1;text-decoration:underline} ",
            "span.EmailStyle17{mso-style-type:personal;color:#1F497D} --></style></head><body lang=TR link=\"#0563C1\" vlink=\"#954F72\">",
            "<div style='border:none;border-top:solid #E1E1E1 1.0pt;padding:3.0pt 0cm 0cm 0cm'>x</div></body></html>"
        );
        let result = apply(html, PAGE);
        for gone in ["#0563C1", "#1F497D", "#954F72", "#E1E1E1"] {
            assert!(!result.contains(gone), "{gone} in {result}");
        }
        assert!(result.contains("mso-style-type:personal"));
        assert!(result.contains("font-family:\"Calibri\""));
    }

    #[test]
    fn images_urls_and_text_are_never_changed() {
        let html = r#"<div style="background:url(white.png) no-repeat" title="color=black"><img src="data:image/png;base64,AAAA">black and white</div>"#;
        assert_eq!(apply(html, PAGE), html);
    }

    #[test]
    fn messages_with_their_own_dark_variant_are_left_alone() {
        let html = "<style>body{background:#fff;color:#000}@media (prefers-color-scheme: dark){body{background:#111;color:#eee}}</style>";
        assert_eq!(apply(html, PAGE), html);
    }

    #[test]
    fn transparency_is_kept() {
        let html = apply(r#"<div style="background-color:rgba(255,255,255,0.5)">x</div>"#, PAGE);
        assert!(Regex::new(r"rgba\(\d+,\d+,\d+,0\.5\)").unwrap().is_match(&html), "{html}");
        assert!(!html.contains("255,255,255"));
    }

    #[test]
    fn system_colors_and_hsl_are_adapted_too() {
        let of = |css: &str| apply(&format!("<p style=\"{css}\">x</p>"), PAGE);
        assert_eq!(of("color:windowtext"), of("color:black"), "Outlook writes it for the plain text color");
        assert_eq!(of("color:CanvasText"), of("color:black"));
        assert_eq!(of("background:window"), of("background:white"));
        assert_eq!(of("color:hsl(0, 0%, 0%)"), of("color:black"));
        assert_eq!(of("color:hsl(240deg 100% 50%)"), of("color:#0000ff"));
        assert_eq!(of("color:hsla(120,100%,25%,0.5)"), of("color:rgba(0,127.5,0,0.5)"));
        assert_eq!(of("color:hsl(var(--x))"), "<p style=\"color:hsl(var(--x))\">x</p>");
    }

    #[test]
    fn grey_is_spelled_both_ways_and_short_hex_works() {
        let html = apply(r#"<p style="color:dimgrey;background:#fff">a</p><p style="color:DimGray">b</p>"#, PAGE);
        assert!(!html.contains("dimgrey") && !html.contains("DimGray"), "{html}");
        assert!(html.contains("background:#3a3a42"), "{html}");
    }
}
