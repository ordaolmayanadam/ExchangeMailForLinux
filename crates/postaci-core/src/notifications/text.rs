//! Text from mail (sender, subject, preview, place) made fit for a desktop notification (C# `NotificationText`).
//! Windows refused a notification over one character XML does not allow; a freedesktop server shows it, but control
//! characters still garble it, a server that reads markup would take `<b>` in a subject as formatting, and cutting a
//! text in the middle of an emoji leaves half of it.

use unicode_segmentation::UnicodeSegmentation;

/// The text without control characters (tab and line breaks stay) and the two noncharacters XML refuses.
pub fn clean(text: &str) -> String {
    text.chars().filter(|c| allowed(*c)).collect()
}

fn allowed(c: char) -> bool {
    !(c.is_control() && !matches!(c, '\t' | '\n' | '\r')) && !matches!(c, '\u{fffe}' | '\u{ffff}')
}

/// The cleaned text, cut to at most `max` characters (and "…") when longer; an emoji, joined ones included, stays
/// whole or goes whole.
pub fn shorten(text: &str, max: usize) -> String {
    let clean = clean(text);
    if clean.chars().count() <= max {
        return clean;
    }
    let mut out = String::new();
    let mut length = 0;
    for grapheme in clean.graphemes(true) {
        let n = grapheme.chars().count();
        if length + n > max {
            break;
        }
        out.push_str(grapheme);
        length += n;
    }
    out.push('…');
    out
}

/// For a server that reads markup in the body (`body-markup`): `&`, `<` and `>` as entities.
pub fn markup(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn control_characters_are_left_out() {
        assert_eq!(clean("Fatura\u{1} hazır\u{b}"), "Fatura hazır");
        assert_eq!(clean("a\u{fffe}b"), "ab");
    }

    #[test]
    fn what_is_allowed_stays_as_it_is() {
        let text = "Merhaba 👋🏽 · ğüşiöç\tson\nsatır";
        assert_eq!(clean(text), text);
        assert_eq!(clean(""), "");
    }

    #[test]
    fn shortening_never_splits_an_emoji() {
        // The hand and its skin tone sit on either side of the limit: cut there, the tone would be left alone.
        let text = format!("{}👋🏽devamı", "a".repeat(139));
        assert_eq!(shorten(&text, 140), format!("{}…", "a".repeat(139)));
    }

    #[test]
    fn shortening_keeps_a_joined_emoji_whole_or_leaves_it_out() {
        let family = "👨‍👩‍👧"; // three people joined into one emoji
        assert_eq!(shorten(&format!("ab{family}cd"), 4), "ab…");
        assert_eq!(shorten(&format!("ab{family}cd"), 7), format!("ab{family}…"));
        assert_eq!(shorten("ab🇹🇷cd", 3), "ab…", "a flag is two letters, kept together");
    }

    #[test]
    fn short_text_is_not_shortened_and_is_cleaned() {
        assert_eq!(shorten("kı\u{2}sa", 140), "kısa");
        assert_eq!(shorten(&"a".repeat(140), 140), "a".repeat(140));
        assert_eq!(shorten(&"a".repeat(141), 140), format!("{}…", "a".repeat(140)));
        assert_eq!(shorten(&"ş".repeat(141), 140), format!("{}…", "ş".repeat(140)), "letters, not bytes");
    }

    #[test]
    fn markup_characters_are_escaped_for_servers_that_read_markup() {
        assert_eq!(markup("<b>Acil</b> & önemli"), "&lt;b&gt;Acil&lt;/b&gt; &amp; önemli");
        assert_eq!(markup("düz metin"), "düz metin");
    }
}
