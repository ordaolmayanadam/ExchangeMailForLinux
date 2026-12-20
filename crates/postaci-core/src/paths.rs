//! Where Postacı keeps its files (design 5.2): settings under `$XDG_CONFIG_HOME/postaci`, the diagnostics log under
//! `$XDG_STATE_HOME/postaci`, temporary files under `$XDG_CACHE_HOME/postaci`. `POSTACI_HOME` puts all three in one
//! folder (tests, a portable copy).

use std::path::{Path, PathBuf};

/// The three folders.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dirs {
    pub config: PathBuf,
    pub state: PathBuf,
    pub cache: PathBuf,
}

/// The folders from these environment variables (empty counts as unset).
pub fn dirs_from(env: &dyn Fn(&str) -> Option<String>) -> Dirs {
    let get = |k: &str| env(k).filter(|v| !v.trim().is_empty()).map(PathBuf::from);
    if let Some(home) = get("POSTACI_HOME") {
        return Dirs { config: home.join("config"), state: home.join("state"), cache: home.join("cache") };
    }
    let home = get("HOME").or_else(|| get("USERPROFILE")).unwrap_or_else(|| PathBuf::from("."));
    let xdg = |name: &str, fallback: &[&str]| {
        get(name).unwrap_or_else(|| fallback.iter().fold(home.clone(), |p, part| p.join(part))).join("postaci")
    };
    Dirs {
        config: xdg("XDG_CONFIG_HOME", &[".config"]),
        state: xdg("XDG_STATE_HOME", &[".local", "state"]),
        cache: xdg("XDG_CACHE_HOME", &[".cache"]),
    }
}

fn dirs() -> Dirs {
    dirs_from(&|k| std::env::var(k).ok())
}

/// Settings, preferences and color sets.
pub fn config_dir() -> PathBuf {
    dirs().config
}

/// The user's color sets, one JSON file each, in a config folder (the demo's has its own).
pub fn color_sets_dir(config: &Path) -> PathBuf {
    config.join("ColorSets")
}

/// The diagnostics log.
pub fn state_dir() -> PathBuf {
    dirs().state
}

/// Temporary files (opened attachments), cleared at startup.
pub fn cache_dir() -> PathBuf {
    dirs().cache
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn env<'a>(pairs: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<String> + 'a {
        move |k| pairs.iter().find(|(n, _)| *n == k).map(|(_, v)| v.to_string())
    }

    #[test]
    fn xdg_folders_come_first() {
        let e = env(&[("XDG_CONFIG_HOME", "/x/conf"), ("XDG_STATE_HOME", "/x/state"), ("XDG_CACHE_HOME", "/x/cache"), ("HOME", "/h")]);
        assert_eq!(dirs_from(&e).config, PathBuf::from("/x/conf/postaci"));
        assert_eq!(dirs_from(&e).state, PathBuf::from("/x/state/postaci"));
        assert_eq!(dirs_from(&e).cache, PathBuf::from("/x/cache/postaci"));
    }

    #[test]
    fn without_xdg_the_home_folders_are_used() {
        let e = env(&[("HOME", "/h"), ("XDG_CONFIG_HOME", "")]);
        let d = dirs_from(&e);
        assert_eq!(d.config, PathBuf::from("/h/.config/postaci"));
        assert_eq!(d.state, PathBuf::from("/h/.local/state/postaci"));
        assert_eq!(d.cache, PathBuf::from("/h/.cache/postaci"));
    }

    #[test]
    fn postaci_home_holds_everything() {
        let e = env(&[("POSTACI_HOME", "/p"), ("XDG_CONFIG_HOME", "/x/conf"), ("HOME", "/h")]);
        let d = dirs_from(&e);
        assert_eq!(d.config, PathBuf::from("/p/config"));
        assert_eq!(d.state, PathBuf::from("/p/state"));
        assert_eq!(d.cache, PathBuf::from("/p/cache"));
    }

    #[test]
    fn color_sets_live_in_the_config_folder() {
        assert_eq!(color_sets_dir(Path::new("/c/postaci")), PathBuf::from("/c/postaci/ColorSets"));
        assert_eq!(color_sets_dir(Path::new("/c/postaci/demo")), PathBuf::from("/c/postaci/demo/ColorSets"));
    }
}
