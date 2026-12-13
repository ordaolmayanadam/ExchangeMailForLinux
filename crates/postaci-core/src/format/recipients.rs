//! Addresses typed into a recipient box (C# `RecipientParser`).

use postaci_ews::model::MailboxAddress;
use regex::Regex;
use std::sync::LazyLock;

static ANGLE_ADDRESS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"<([^<>]+)>").unwrap());
static SIMPLE_ADDRESS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"^[^\s@<>"]+@[^\s@<>"]+\.[^\s@<>"]+$"#).unwrap());

fn same_address(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

/// The address of a token: what is in angle brackets, else the token itself; with where the brackets begin.
fn address_of(token: &str) -> (&str, Option<usize>) {
    match ANGLE_ADDRESS.captures(token) {
        Some(c) => (c.get(1).map_or("", |m| m.as_str()).trim(), c.get(0).map(|m| m.start())),
        None => (token, None),
    }
}

/// Parses "Ali Veli <ali@sirket.com>; ayse@sirket.com" into addresses, each once; the tokens that are not addresses
/// come second.
pub fn parse(text: &str) -> (Vec<String>, Vec<String>) {
    let (mut result, mut invalid) = (Vec::<String>::new(), Vec::new());
    for raw in split_tokens(text) {
        let token = raw.trim();
        if token.is_empty() {
            continue;
        }
        let (address, _) = address_of(token);
        if SIMPLE_ADDRESS.is_match(address) {
            if !result.iter().any(|r| same_address(r, address)) {
                result.push(address.to_owned());
            }
        } else {
            invalid.push(token.to_owned());
        }
    }
    (result, invalid)
}

/// The complete addresses with the names typed before them ("Ali Veli <ali@sirket.com>"); others are skipped.
pub fn parse_named(text: &str) -> Vec<MailboxAddress> {
    let mut result: Vec<MailboxAddress> = Vec::new();
    for raw in split_tokens(text) {
        let token = raw.trim();
        let (address, angle) = address_of(token);
        if !SIMPLE_ADDRESS.is_match(address) || result.iter().any(|r| same_address(&r.address, address)) {
            continue;
        }
        let name = angle.map(|i| token[..i].trim().trim_matches('"').trim()).unwrap_or("");
        result.push(MailboxAddress {
            name: (!name.is_empty()).then(|| name.to_owned()),
            address: address.to_owned(),
        });
    }
    result
}

/// The text after the last separator: the part the user is typing.
pub fn last_token(text: &str) -> &str {
    text.rfind([';', ',']).map_or(text, |i| &text[i + 1..]).trim()
}

/// The text with its last token replaced by `replacement` and a separator after it.
pub fn replace_last_token(text: &str, replacement: &str) -> String {
    let prefix = match text.rfind([';', ',']) {
        Some(i) => format!("{} ", text[..=i].trim_end()),
        None => String::new(),
    };
    format!("{prefix}{replacement}; ")
}

/// Splits on ; and , but not inside quotes ("Veli, Ali" <ali@x>).
pub(crate) fn split_tokens(text: &str) -> Vec<&str> {
    let (mut tokens, mut start, mut in_quotes) = (Vec::new(), 0, false);
    for (i, c) in text.char_indices() {
        match c {
            '"' => in_quotes = !in_quotes,
            ';' | ',' if !in_quotes => {
                tokens.push(&text[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    tokens.push(&text[start..]);
    tokens
}

#[cfg(test)]
mod tests {
    use super::*;
    use postaci_ews::model::MailboxAddress;

    #[test]
    fn names_quotes_and_invalid_tokens() {
        let (list, invalid) =
            parse("Ali Veli <ali@sirket.com>; \"Kaya, Ayşe\" <ayse@sirket.com>, ali@sirket.com; Mehmet; ");
        assert_eq!(list, ["ali@sirket.com", "ayse@sirket.com"]);
        assert_eq!(invalid, ["Mehmet"]);
    }

    #[test]
    fn the_same_address_in_other_case_counts_once() {
        let (list, _) = parse("ALI@sirket.com; ali@SIRKET.com");
        assert_eq!(list, ["ALI@sirket.com"]);
    }

    #[test]
    fn named_addresses_keep_the_typed_names() {
        assert_eq!(
            parse_named("\"Kaya, Ayşe\" <ayse@sirket.com>; veli@sirket.com; Mehmet; AYSE@sirket.com"),
            [
                MailboxAddress { name: Some("Kaya, Ayşe".into()), address: "ayse@sirket.com".into() },
                MailboxAddress { name: None, address: "veli@sirket.com".into() },
            ]
        );
        assert!(parse_named("  ").is_empty());
    }

    #[test]
    fn replaces_the_token_being_typed() {
        assert_eq!(last_token("ali@sirket.com; ays"), "ays");
        assert_eq!(
            replace_last_token("ali@sirket.com; ays", "Ayşe Kaya <ayse@sirket.com>"),
            "ali@sirket.com; Ayşe Kaya <ayse@sirket.com>; "
        );
        assert_eq!(replace_last_token("x", "x@y.com"), "x@y.com; ");
    }
}
