//! The editor's emoji box (C# `EmojiChoices`): the emoji most used in work mail, the last picked first.

/// How many of the last picked emoji move to the front.
pub const RECENT_COUNT: usize = 8;

pub const COMMON: [&str; 32] = [
    "👍", "😊", "🙏", "✅", "😂", "🎉", "👏", "❤️", //
    "🙂", "😉", "😅", "🤔", "😍", "😎", "😢", "😮", //
    "👌", "🤝", "👋", "💪", "🙌", "👀", "🔥", "⭐", //
    "📎", "📅", "📌", "💡", "⚠️", "❌", "☕", "🚀",
];

/// The box's emoji: the last picked first, then the rest of [`COMMON`] in its order.
pub fn ordered(recent: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::with_capacity(COMMON.len());
    for e in recent.iter().map(String::as_str).filter(|e| COMMON.contains(e)).chain(COMMON) {
        if !out.iter().any(|o| o == e) {
            out.push(e.to_owned());
        }
    }
    out
}

/// The last picked emoji after picking `emoji`: it first, at most [`RECENT_COUNT`].
pub fn picked(recent: &[String], emoji: &str) -> Vec<String> {
    std::iter::once(emoji.to_owned()).chain(recent.iter().filter(|e| *e != emoji).cloned()).take(RECENT_COUNT).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    fn list(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn without_recent_emoji_the_box_shows_the_common_ones_in_order() {
        assert_eq!(ordered(&[]), list(&COMMON));
        assert_eq!(COMMON.iter().collect::<HashSet<_>>().len(), 32);
    }

    #[test]
    fn the_last_picked_come_first_without_repeats() {
        let ordered = ordered(&list(&["🚀", "☕"]));
        assert_eq!(ordered[..4], list(&["🚀", "☕", "👍", "😊"]));
        assert_eq!(ordered.len(), COMMON.len());
        assert_eq!(ordered.iter().collect::<HashSet<_>>().len(), ordered.len());
    }

    #[test]
    fn a_recent_emoji_no_longer_in_the_box_is_left_out() {
        let ordered = ordered(&list(&["🦄", "🎉"]));
        assert_eq!(ordered[0], "🎉");
        assert!(!ordered.contains(&"🦄".to_string()));
        assert_eq!(ordered.len(), COMMON.len());
    }

    #[test]
    fn picking_moves_the_emoji_to_the_front_and_keeps_at_most_eight() {
        let recent = list(&["👍", "😊", "🙏", "✅", "😂", "🎉", "👏", "❤️"]);
        assert_eq!(picked(&recent, "🙏"), list(&["🙏", "👍", "😊", "✅", "😂", "🎉", "👏", "❤️"]));
        let with_new = picked(&recent, "🚀");
        assert_eq!(with_new.len(), RECENT_COUNT);
        assert_eq!(with_new[0], "🚀");
        assert!(!with_new.contains(&"❤️".to_string()));
    }

    #[test]
    fn recent_emoji_are_kept_with_the_preferences() {
        let dir = crate::test_dir::TestDir::new();
        let store = crate::settings::SettingsStore::new(dir.path().to_path_buf());
        let p = crate::preferences::UserPreferences { recent_emojis: picked(&list(&["👍"]), "☕"), ..Default::default() };
        store.save_preferences(&p).unwrap();
        assert_eq!(store.load_preferences().recent_emojis, list(&["☕", "👍"]));
    }
}
