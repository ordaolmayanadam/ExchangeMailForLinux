//! "Did you forget the attachment?" (C# `AttachmentReminder`): a word that promises an attachment ("ekte",
//! "attached"…) in the subject or in what the user wrote. The quoted original of a reply or forward and the signature
//! are not looked at. Turkish and English are searched together, whatever the interface language.

use crate::message_html::html_to_plain_text;
use regex::Regex;
use std::sync::LazyLock;

/// The answer to "did you forget the attachment?".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AttachmentChoice {
    AddAttachment,
    SendAnyway,
    Cancel,
}

// Folded forms. "ek" alone is left out: "bir ek soru" is no attachment.
static WORDS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\b(ekteki|ektedir|ekte|ekli|ekledim|eklenmistir|ek\s+olarak|ilistirdim|ilistirilmistir|attachments|attachment|attached|enclosed)\b")
        .unwrap()
});

/// The word as written, or none when nothing in the message promises an attachment.
pub fn find(subject: &str, html: &str, signature_html: &str) -> Option<String> {
    let mut text = html_to_plain_text(own_part(html));
    let signature = html_to_plain_text(signature_html);
    let signature = signature.trim();
    if !signature.is_empty() {
        text = text.replace(signature, " ");
    }
    find_in(subject).or_else(|| find_in(&text))
}

fn find_in(text: &str) -> Option<String> {
    if text.trim().is_empty() {
        return None;
    }
    let chars: Vec<char> = text.chars().collect();
    let folded: String = chars.iter().map(|&c| fold(c)).collect();
    let m = WORDS.find(&folded)?;
    // One character for one: the match's character positions are the text's.
    let start = folded[..m.start()].chars().count();
    let len = m.as_str().chars().count();
    Some(chars[start..start + len].iter().collect())
}

/// Lower case without Turkish letters, one character for one.
fn fold(c: char) -> char {
    match c {
        'ç' | 'Ç' => 'c',
        'ğ' | 'Ğ' => 'g',
        'ı' | 'İ' | 'I' => 'i',
        'ö' | 'Ö' => 'o',
        'ş' | 'Ş' => 's',
        'ü' | 'Ü' => 'u',
        c => c.to_lowercase().next().unwrap_or(c),
    }
}

/// The body up to the quoted original Exchange adds to replies and forwards.
fn own_part(html: &str) -> &str {
    let lower = html.to_ascii_lowercase();
    let mut cut = html.len();
    if let Some(reply) = lower.find("divrplyfwdmsg") {
        cut = html[..reply].rfind('<').unwrap_or(0);
    }
    if let Some(rule) = lower.find("<hr") {
        cut = cut.min(rule);
    }
    &html[..cut]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_words() {
        for (html, expected) in [
            ("<p>Fiyat listesini ekte gönderiyorum.</p>", "ekte"),
            ("<p>Ekteki dosyaya bakar mısın?</p>", "Ekteki"),
            ("<p>Rapor EKLİDİR... rapor ekli.</p>", "ekli"),
            ("<p>Sözleşmeyi ek olarak gönderiyorum</p>", "ek olarak"),
            ("<p>Dosyayı iliştirdim.</p>", "iliştirdim"),
            ("<p>Please find the report attached.</p>", "attached"),
            ("<p>See the attachments</p>", "attachments"),
            ("<p>teklif ektedir</p>", "ektedir"),
        ] {
            assert_eq!(find("", html, "").as_deref(), Some(expected), "{html}");
        }
    }

    #[test]
    fn ignores_other_words() {
        for html in
            ["<p>Ekim ayında görüşelim.</p>", "<p>Bir eksik var.</p>", "<p>Bir ek soru: yarın uygun musun?</p>", "<p>Teşekkürler</p>"]
        {
            assert_eq!(find("", html, ""), None, "{html}");
        }
    }

    #[test]
    fn the_subject_counts() {
        assert_eq!(find("Ekte fiyat listesi", "<p>Merhaba</p>", "").as_deref(), Some("Ekte"));
    }

    #[test]
    fn the_quoted_original_does_not_count() {
        let reply = "<p>Tamam, teşekkürler.</p><div id=\"divRplyFwdMsg\"><b>Kimden:</b> Ali</div><div>Raporu ekte bulabilirsin.</div>";
        assert_eq!(find("YNT: Rapor", reply, ""), None);
        let with_rule = "<p>Tamam.</p><hr style=\"display:inline-block\"><div>Raporu ekte bulabilirsin.</div>";
        assert_eq!(find("", with_rule, ""), None);
    }

    #[test]
    fn the_signature_does_not_count() {
        let signature = "<p>Elif Kaya<br>Ekli belgeler gizlidir.</p>";
        assert_eq!(find("", &format!("<p>Merhaba,</p><p><br></p>{signature}"), signature), None);
        assert_eq!(find("", &format!("<p>Dosya ekte.</p>{signature}"), signature).as_deref(), Some("ekte"));
    }
}
