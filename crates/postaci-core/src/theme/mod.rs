//! Color sets ("Renk seti", design 6.3, C# `ColorSet`): every color the app uses, for the light and the dark theme,
//! as one JSON file. The nine keys of the Windows version stay as they are, so a set exported there opens here and
//! the other way round; the keys added here are taken from Buzul when a set lacks them.

pub mod color_math;
pub mod editor;
pub mod library;

use crate::strings::S;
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
pub const SHARED: usize = 9;

/// The editor's groups of [`KEYS`], each under its title: first the nine shared with Windows, in its order.
pub const KEY_GROUPS: [(S, &[&str]); 5] = [
    (S::Settings_LinuxColorGroupShared, &KEYS_SHARED),
    (S::Settings_LinuxColorGroupBackground, &["bgBase", "bgA", "bgB", "bgC", "panel", "panelSolid", "panelEdge", "field"]),
    (S::Settings_LinuxColorGroupText, &["text", "muted", "icon", "line", "messageText"]),
    (S::Settings_LinuxColorGroupAccent, &["onAccent", "accentSoft", "accentText", "hover", "selection", "unread", "unreadSoft"]),
    (S::Settings_LinuxColorGroupState, &["success", "warningBackground", "warningText"]),
];

const KEYS_SHARED: [&str; SHARED] = {
    let mut shared = [""; SHARED];
    let mut i = 0;
    while i < SHARED {
        shared[i] = KEYS[i];
        i += 1;
    }
    shared
};

/// A color set: its name and a color for every key, light and dark (uppercase hex). An unset accent (Windows: the
/// system's accent, here "Varsayılan vurgu") is drawn with Buzul's, which the maps hold; [`get`](Palette::get) and
/// [`to_json`](Palette::to_json) tell it apart.
#[derive(Debug, Clone, PartialEq)]
pub struct Palette {
    pub name: String,
    pub light: HashMap<String, String>,
    pub dark: HashMap<String, String>,
    /// Light, dark: the accent is unset.
    unset_accent: [bool; 2],
}

impl Palette {
    /// The colors to draw with, every key present.
    pub fn values(&self, dark: bool) -> &HashMap<String, String> {
        if dark { &self.dark } else { &self.light }
    }

    /// One of Postacı's own sets (by name), which is never changed: editing it makes a copy.
    pub fn is_built_in(&self) -> bool {
        BUILT_INS.iter().any(|b| b.name == self.name)
    }

    /// The color the set gives `key`; None for an unset accent and an unknown key.
    pub fn get(&self, dark: bool, key: &str) -> Option<&str> {
        if key == "accent" && self.unset_accent[usize::from(dark)] {
            return None;
        }
        self.values(dark).get(key).map(String::as_str)
    }

    /// The set with `key` changed for one theme; None unsets the accent and changes no other key.
    pub fn with(&self, dark: bool, key: &str, value: Option<&str>) -> Palette {
        let mut changed = self.clone();
        if !KEYS.contains(&key) {
            return changed;
        }
        let accent = key == "accent";
        let color = match value {
            Some(v) => v.to_uppercase(),
            None if accent => default_accent(dark),
            None => return changed,
        };
        if accent {
            changed.unset_accent[usize::from(dark)] = value.is_none();
        }
        let values = if dark { &mut changed.dark } else { &mut changed.light };
        values.insert(key.to_owned(), color);
        changed
    }

    /// The set as a file: its name, then every key in the order of [`KEYS`], light and dark; an unset accent is null
    /// (as the Windows version writes it).
    pub fn to_json(&self) -> String {
        let quote = |s: &str| serde_json::to_string(s).unwrap_or_default();
        let theme = |dark: bool| {
            KEYS.iter()
                .map(|key| {
                    let value = self.get(dark, key).map_or_else(|| "null".to_owned(), quote);
                    format!("    {}: {value}", quote(key))
                })
                .collect::<Vec<_>>()
                .join(",\n")
        };
        format!("{{\n  \"name\": {},\n  \"light\": {{\n{}\n  }},\n  \"dark\": {{\n{}\n  }}\n}}\n", quote(&self.name), theme(false), theme(true))
    }
}

fn default_accent(dark: bool) -> String {
    default_palette().values(dark)["accent"].clone()
}

const BUILT_IN: [&str; 5] = [
    include_str!("../../assets/palettes/buzul.json"),
    include_str!("../../assets/palettes/lagun.json"),
    include_str!("../../assets/palettes/kehribar.json"),
    include_str!("../../assets/palettes/grafit.json"),
    include_str!("../../assets/palettes/yuksek-karsitlik.json"),
];

static BUILT_INS: LazyLock<Vec<Palette>> = LazyLock::new(|| {
    let buzul = parse_with(BUILT_IN[0], None).expect("Buzul is complete");
    let mut sets = vec![buzul.clone()];
    sets.extend(BUILT_IN[1..].iter().map(|json| parse_with(json, Some(&buzul)).expect("a built-in set")));
    sets
});

/// Buzul, Lagün, Kehribar, Grafit and Yüksek karşıtlık; the first is the default.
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
    use crate::strings::{fmt, text};
    let root: Value = serde_json::from_str(json).map_err(|e| fmt(S::ColorSet_BrokenJson, &[&e.to_string()]))?;
    let Value::Object(root) = root else { return Err(text(S::ColorSet_NotAnObject).to_owned()) };
    let name = match root.get("name") {
        Some(Value::String(name)) => name.clone(),
        _ => fallback.map(|f| f.name.clone()).ok_or("Missing key: name")?,
    };
    let mut unset_accent = [false; 2];
    let mut theme = |theme: &str, fallback: Option<&HashMap<String, String>>| -> Result<HashMap<String, String>, String> {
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
                // Null, or left out (the Windows default's accent is unset): "Varsayılan vurgu".
                Some(Value::Null) | None if *key == "accent" && fallback.is_some() => {
                    unset_accent[usize::from(theme == "dark")] = true;
                    None
                }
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
    let light = theme("light", fallback.map(|f| &f.light))?;
    let dark = theme("dark", fallback.map(|f| &f.dark))?;
    Ok(Palette { light, dark, name, unset_accent })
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
    fn every_glow_of_buzul_is_blue() {
        for (theme, colors) in [("light", &default_palette().light), ("dark", &default_palette().dark)] {
            for key in ["bgA", "bgB", "bgC"] {
                let c = |i: usize| i32::from_str_radix(&colors[key][i..i + 2], 16).unwrap();
                let (r, g, b) = (c(1), c(3), c(5));
                assert!(b - g >= 10 && b > r, "{theme} {key} {} turns green", colors[key]);
            }
        }
    }

    #[test]
    fn the_built_in_sets_are_buzul_lagun_kehribar_grafit() {
        let sets = builtin();
        assert_eq!(sets[..4].iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["Buzul", "Lagün", "Kehribar", "Grafit"]);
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

    #[test]
    fn accent_on_one_theme_only() {
        let set = parse(r##"{ "light": { "accent": "#0d60b2" } }"##).unwrap();
        assert_eq!(set.get(false, "accent"), Some("#0D60B2"));
        assert_eq!(set.get(true, "accent"), None, "unset: the default accent");
        assert_eq!(set.dark["accent"], default_palette().dark["accent"], "drawn with Buzul's");
        let windows = parse(r#"{ "light": { "accent": null } }"#).unwrap();
        assert_eq!(windows.get(false, "accent"), None);
    }

    #[test]
    fn json_round_trips() {
        for set in builtin() {
            assert_eq!(parse(&set.to_json()).unwrap(), set, "{}", set.name);
        }
        let unset = default_palette().with(false, "accent", None);
        assert!(unset.to_json().contains("\"accent\": null"));
        assert_eq!(parse(&unset.to_json()).unwrap(), unset);
        // Every key, in the order of KEYS.
        let json = default_palette().to_json();
        let at: Vec<usize> = KEYS.iter().map(|k| json.find(&format!("\"{k}\"")).unwrap()).collect();
        assert!(at.windows(2).all(|w| w[0] < w[1]));
    }

    #[test]
    fn keys_and_get_with() {
        assert_eq!(&KEYS[..SHARED], ["accent", "statusBusy", "statusTentative", "statusAway", "statusFree", "statusCancelled", "importance", "nowLine", "messageBackground"]);
        let buzul = default_palette();
        for key in KEYS {
            assert_eq!(buzul.with(false, key, buzul.get(false, key)).get(false, key), buzul.get(false, key), "{key}");
        }
        let changed = buzul.with(false, "nowLine", Some("#123456"));
        assert_eq!(changed.get(false, "nowLine"), Some("#123456"));
        assert_eq!(buzul.get(false, "nowLine"), Some("#D13438"));
        assert_eq!(buzul.with(false, "accent", Some("#ABCDEF")).with(false, "accent", None).get(false, "accent"), None);
        assert_eq!(buzul.get(false, "nope"), None);
        assert_eq!(buzul.with(false, "text", None), *buzul, "only the accent can be unset");
        let mut groups: Vec<&str> = KEY_GROUPS.iter().flat_map(|(_, keys)| keys.iter().copied()).collect();
        assert_eq!(&groups[..SHARED], &KEYS[..SHARED], "the shared nine first, in the Windows order");
        groups.sort_unstable();
        let mut keys = KEYS.to_vec();
        keys.sort_unstable();
        assert_eq!(groups, keys, "the groups list every key once");
    }

    #[test]
    fn the_built_ins_end_with_high_contrast() {
        let sets = builtin();
        assert_eq!(sets.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), ["Buzul", "Lagün", "Kehribar", "Grafit", "Yüksek karşıtlık"]);
        assert!(sets.iter().all(Palette::is_built_in));
        assert!(!Palette { name: "Benim".into(), ..sets[0].clone() }.is_built_in());
    }

    #[test]
    fn the_high_contrast_set_reads_at_seven_to_one() {
        let hc = builtin().pop().unwrap();
        for dark in [false, true] {
            let values = hc.values(dark);
            assert_eq!(values["panel"], values["panelSolid"], "solid panels");
            for key in KEYS {
                if let Some(r) = color_math::readability(&hc, key, dark, &values[key]) {
                    assert!(r.ratio >= 7.0, "{key} dark={dark}: {:.2}", r.ratio);
                }
            }
        }
    }
}
