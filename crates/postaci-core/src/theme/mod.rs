//! Color sets ("Renk seti", design 6.3, C# `ColorSet`): every color the app uses, for the light and the dark theme,
//! as one JSON file. The nine keys of the Windows version stay as they are, so a set exported there opens here and
//! the other way round; the keys added here are taken from Buzul when a set lacks them.

pub mod color_math;

use regex::Regex;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::LazyLock;

/// Every key, in the order CSS lists them: first the nine the Windows version shares (`#RRGGBB` only, as Windows
/// reads them), then the ones added here (`#RRGGBB` or `#RRGGBBAA`).
pub const KEYS: [&str; 32] = [
    "accent",
    "statusBusy",
    "statusTentative",
    "statusAway",
    "statusFree",
    "statusCancelled",
    "importance",
    "nowLine",
    "messageBackground",
    "bgBase",
    "bgA",
    "bgB",
    "bgC",
    "panel",
    "panelSolid",
    "panelEdge",
    "field",
    "text",
    "muted",
    "icon",
    "line",
    "onAccent",
    "accentSoft",
    "accentText",
    "hover",
    "selection",
    "unread",
    "unreadSoft",
    "messageText",
    "success",
    "warningBackground",
    "warningText",
];

/// How many of [`KEYS`] the Windows version shares.
const SHARED: usize = 9;

/// A color set: its name and a color for every key, light and dark (uppercase hex).
#[derive(Debug, Clone, PartialEq)]
pub struct Palette {
    pub name: String,
    pub light: HashMap<String, String>,
    pub dark: HashMap<String, String>,
}

impl Palette {
    pub fn values(&self, dark: bool) -> &HashMap<String, String> {
        if dark { &self.dark } else { &self.light }
    }
}

const BUILT_IN: [&str; 4] = [
    include_str!("../../assets/palettes/buzul.json"),
    include_str!("../../assets/palettes/lagun.json"),
    include_str!("../../assets/palettes/kehribar.json"),
    include_str!("../../assets/palettes/grafit.json"),
];

static BUILT_INS: LazyLock<Vec<Palette>> = LazyLock::new(|| {
    let buzul = parse_with(BUILT_IN[0], None).expect("Buzul is complete");
    let mut sets = vec![buzul.clone()];
    sets.extend(BUILT_IN[1..].iter().map(|json| parse_with(json, Some(&buzul)).expect("a built-in set")));
    sets
});

/// Buzul, Lagün, Kehribar and Grafit; the first is the default.
pub fn builtin() -> Vec<Palette> {
    BUILT_INS.clone()
}

/// The default set (Buzul).
pub fn default_palette() -> &'static Palette {
    &BUILT_INS[0]
}

/// Reads a color set; what it lacks comes from Buzul, what it has besides the keys is left out. The error names the
/// key at fault ("light.statusBusy").
pub fn parse(json: &str) -> Result<Palette, String> {
    parse_with(json, Some(default_palette()))
}

fn parse_with(json: &str, fallback: Option<&Palette>) -> Result<Palette, String> {
    use crate::strings::{fmt, text, S};
    let root: Value = serde_json::from_str(json).map_err(|e| fmt(S::ColorSet_BrokenJson, &[&e.to_string()]))?;
    let Value::Object(root) = root else { return Err(text(S::ColorSet_NotAnObject).to_owned()) };
    let name = match root.get("name") {
        Some(Value::String(name)) => name.clone(),
        _ => fallback.map(|f| f.name.clone()).ok_or("Missing key: name")?,
    };
    let theme = |theme: &str, fallback: Option<&HashMap<String, String>>| -> Result<HashMap<String, String>, String> {
        let values = match root.get(theme) {
            None => None,
            Some(Value::Object(values)) => Some(values),
            Some(_) => return Err(fmt(S::ColorSet_ThemeNotAnObject, &[&theme])),
        };
        let mut colors = HashMap::new();
        for (index, key) in KEYS.iter().enumerate() {
            let pattern = if index < SHARED { &*OPAQUE } else { &*COLOR };
            let color = match values.and_then(|v| v.get(*key)) {
                // The Windows version's "the system's accent": here, the default's.
                Some(Value::Null) if *key == "accent" => None,
                Some(Value::String(c)) if pattern.is_match(c) => Some(c.to_uppercase()),
                Some(_) => return Err(fmt(S::ColorSet_BadColor, &[&format!("{theme}.{key}")])),
                None => None,
            };
            let color = match color.or_else(|| fallback.and_then(|f| f.get(*key).cloned())) {
                Some(c) => c,
                None => return Err(format!("Missing key: {theme}.{key}")),
            };
            colors.insert((*key).to_owned(), color);
        }
        Ok(colors)
    };
    Ok(Palette { light: theme("light", fallback.map(|f| &f.light))?, dark: theme("dark", fallback.map(|f| &f.dark))?, name })
}

static OPAQUE: LazyLock<Regex> = LazyLock::new(|| Regex::new("^#[0-9A-Fa-f]{6}$").unwrap());
static COLOR: LazyLock<Regex> = LazyLock::new(|| Regex::new("^#[0-9A-Fa-f]{6}(?:[0-9A-Fa-f]{2})?$").unwrap());

/// The set as CSS custom properties for `:root`: "--accent: #2F6BFF; --status-busy: …". With transparency off the
/// panels are solid (`--panel` takes `panelSolid`).
pub fn css_variables(p: &Palette, dark: bool, transparent: bool) -> String {
    let values = p.values(dark);
    KEYS.iter()
        .map(|key| {
            let value = if *key == "panel" && !transparent { &values["panelSolid"] } else { &values[*key] };
            format!("{}: {value};", kebab(key))
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn kebab(key: &str) -> String {
    let mut name = String::from("--");
    for c in key.chars() {
        if c.is_ascii_uppercase() {
            name.push('-');
            name.push(c.to_ascii_lowercase());
        } else {
            name.push(c);
        }
    }
    name
}

#[cfg(test)]
mod tests {
    use super::*;
    use regex::Regex;

    const WINDOWS: &str = r##"{
      "name": "Windows",
      "light": { "accent": null, "statusBusy": "#0F6CBD", "statusTentative": "#C19C00", "statusAway": "#8764B8", "statusFree": "#8A8A8A",
                 "statusCancelled": "#C42B1C", "importance": "#C42B1C", "nowLine": "#C42B1C", "messageBackground": "#FFFFFF" },
      "dark":  { "accent": null, "statusBusy": "#0F6CBD", "statusTentative": "#C19C00", "statusAway": "#8764B8", "statusFree": "#8A8A8A",
                 "statusCancelled": "#C42B1C", "importance": "#FF99A4", "nowLine": "#FF99A4", "messageBackground": "#3A3A42" }
    }"##;

    #[test]
    fn the_built_in_sets_are_buzul_lagun_kehribar_grafit() {
        let sets = builtin();
        assert_eq!(sets.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["Buzul", "Lagün", "Kehribar", "Grafit"]);
        let buzul = &sets[0];
        assert_eq!(buzul.light["accent"], "#2F6BFF");
        assert_eq!(buzul.dark["accent"], "#4F86FF");
        assert_eq!(buzul.light["selection"], "#FFFFFF");
        assert_eq!(buzul.dark["messageBackground"], "#182236");
        assert_eq!(buzul.dark["messageText"], "#E7EDF7");
        assert_eq!(buzul.light["panel"], "#FFFFFFB8");
        assert_eq!(buzul.light["warningBackground"], "#FFF4CE");
        assert_eq!(sets[3].dark["onAccent"], "#15171C");
        for set in &sets {
            for theme in [&set.light, &set.dark] {
                assert_eq!(theme.len(), KEYS.len(), "{}", set.name);
                assert!(KEYS.iter().all(|k| theme.contains_key(*k)), "{}", set.name);
            }
        }
    }

    #[test]
    fn shared_nine_keys_stay_rrggbb() {
        let opaque = Regex::new("^#[0-9A-F]{6}$").unwrap();
        for set in builtin() {
            for theme in [&set.light, &set.dark] {
                for key in &KEYS[..9] {
                    assert!(opaque.is_match(&theme[*key]), "{}.{key} = {}", set.name, theme[*key]);
                }
            }
        }
        let error = parse(r##"{ "light": { "statusBusy": "#11223344" } }"##).unwrap_err();
        assert!(error.contains("light.statusBusy"), "{error}");
        // The keys added here take transparency.
        assert_eq!(parse(r##"{ "dark": { "panel": "#121a2bb0" } }"##).unwrap().dark["panel"], "#121A2BB0");
    }

    #[test]
    fn a_palette_from_windows_with_only_nine_keys_opens() {
        let set = parse(WINDOWS).unwrap();
        assert_eq!(set.name, "Windows");
        assert_eq!(set.light["statusBusy"], "#0F6CBD");
        assert_eq!(set.dark["messageBackground"], "#3A3A42");
        assert_eq!(set.dark["importance"], "#FF99A4");
        // No accent of its own ("the system's" on Windows) and none of the keys added here: Buzul's.
        let buzul = &builtin()[0];
        assert_eq!(set.light["accent"], buzul.light["accent"]);
        assert_eq!(set.dark["bgBase"], buzul.dark["bgBase"]);
        assert_eq!(set.light.len(), KEYS.len());
    }

    #[test]
    fn unknown_palette_keys_are_ignored() {
        let set = parse(r##"{ "name": "Mine", "future": 1, "light": { "statusBusy": "#112233", "glow": "#000000" } }"##).unwrap();
        assert_eq!(set.name, "Mine");
        assert_eq!(set.light["statusBusy"], "#112233");
        assert!(!set.light.contains_key("glow"));
        assert_eq!(set.dark, builtin()[0].dark);
    }

    #[test]
    fn a_bad_color_names_its_key() {
        for (json, key) in [
            (r#"{ "dark": { "statusBusy": "blue" } }"#, "dark.statusBusy"),
            (r##"{ "light": { "statusFree": "#12345" } }"##, "light.statusFree"),
            (r#"{ "light": { "statusFree": 5 } }"#, "light.statusFree"),
            (r#"{ "light": { "accent": "blue" } }"#, "light.accent"),
        ] {
            assert!(parse(json).unwrap_err().contains(key), "{json}");
        }
    }

    #[test]
    fn a_broken_file_is_an_error() {
        for json in ["not json", "[1, 2]", r#"{ "dark": [] }"#] {
            assert!(parse(json).is_err(), "{json}");
        }
        assert!(parse(r#"{ "light": { } }"#).is_ok());
    }

    #[test]
    fn css_variables_name_every_key() {
        let buzul = &builtin()[0];
        let light = css_variables(buzul, false, true);
        assert!(light.contains("--accent: #2F6BFF;"), "{light}");
        assert!(light.contains("--message-background: #FFFFFF;"));
        assert!(light.contains("--status-busy: #2F6BFF;"));
        assert!(light.contains("--bg-a: #B9D4FF;"));
        assert!(light.contains("--panel: #FFFFFFB8;"));
        assert_eq!(light.matches(';').count(), KEYS.len());
        let dark = css_variables(buzul, true, true);
        assert!(dark.contains("--accent: #4F86FF;"));
        // Without transparency the panels are solid.
        let solid = css_variables(buzul, false, false);
        assert!(solid.contains("--panel: #F8FAFD;"), "{solid}");
        assert!(solid.contains("--panel-solid: #F8FAFD;"));
    }
}
