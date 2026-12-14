//! Recipient pills in a new message (C# `RecipientTokens`, `RecipientPillViewModel` and `RecipientBox`'s key rules)
//! and the To/Cc/Bcc text behind them ("Elif Kaya <elif@x>; ali@y"), which stays what the message is built from.
//! Text that is no address yet stays text.

use super::mail_tips::LARGE_AUDIENCE;
use crate::format::recipients::{last_token, parse, parse_named, split_tokens};
use postaci_ews::model::{MailboxAddress, RecipientMailTips};
use postaci_ews::EwsClient;
use std::collections::{HashMap, HashSet};

/// People for the name being typed last in a recipient field, from the directory; nothing for fewer than two
/// letters, a typed address or when the server cannot answer.
pub async fn suggest(client: &EwsClient, field_text: &str) -> Vec<MailboxAddress> {
    let token = last_token(field_text);
    if token.chars().count() < 2 || token.contains('@') {
        return Vec::new();
    }
    client.resolve_names(token).await.unwrap_or_default()
}

/// The directory's name for a recipient typed as an address, or none: the pill then keeps the address.
pub async fn find_name(client: &EwsClient, address: &str) -> Option<String> {
    let found = client.resolve_names(address).await.ok()?;
    let name = found.into_iter().find(|f| same(&f.address, address))?.name?;
    let name = name.trim();
    (!name.is_empty() && !same(name, address)).then(|| name.to_owned())
}

/// How a recipient pill is drawn: plain, marked by a warning, or as outside the organization.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RecipientMark {
    #[default]
    None,
    Warning,
    External,
}

/// One recipient pill. `is_address` is false for typed text that is no address (sending then reports it); `mark`
/// follows the MailTips.
#[derive(Debug, Clone, PartialEq)]
pub struct RecipientPill {
    pub address: MailboxAddress,
    pub is_address: bool,
    pub mark: RecipientMark,
}

impl RecipientPill {
    pub fn new(address: MailboxAddress) -> RecipientPill {
        RecipientPill { address, is_address: true, mark: RecipientMark::None }
    }

    /// Typed text as a pill: an address when it is one.
    pub fn from_text(text: &str) -> RecipientPill {
        match try_parse(text) {
            Some(address) => RecipientPill::new(address),
            None => RecipientPill {
                address: MailboxAddress { name: None, address: text.trim().to_owned() },
                is_address: false,
                mark: RecipientMark::None,
            },
        }
    }

    /// Whether the pill shows only an address, so the directory's name can be looked up for it.
    pub fn needs_name(&self) -> bool {
        self.is_address
            && match &self.address.name {
                None => true,
                Some(n) => n.trim().is_empty() || same(n, &self.address.address),
            }
    }

    /// Gives a pill typed as an address the person's name; the address stays.
    pub fn set_name(&mut self, name: &str) {
        if self.needs_name() && !name.trim().is_empty() {
            self.address.name = Some(name.trim().to_owned());
        }
    }

    /// Marked by a warning (also a typed text that is no address).
    pub fn has_warning(&self) -> bool {
        self.mark == RecipientMark::Warning || !self.is_address
    }

    pub fn is_external(&self) -> bool {
        self.mark == RecipientMark::External && self.is_address
    }

    /// The person's initials on their color; outside the organization the globe instead.
    pub fn shows_initials(&self) -> bool {
        self.is_address && !self.is_external()
    }
}

fn same(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

/// The addresses in the text as pills, and what is not (yet) an address.
pub fn split(text: &str) -> (Vec<MailboxAddress>, String) {
    let (mut pills, mut rest) = (Vec::<MailboxAddress>::new(), Vec::new());
    for token in split_tokens(text).into_iter().map(str::trim).filter(|t| !t.is_empty()) {
        match try_parse(token) {
            Some(address) => {
                if !pills.iter().any(|p| same(&p.address, &address.address)) {
                    pills.push(address);
                }
            }
            None => rest.push(token),
        }
    }
    (pills, rest.join("; "))
}

/// Typed text as one address ("ali@x" or "Ali <ali@x>").
pub fn try_parse(text: &str) -> Option<MailboxAddress> {
    let mut found = parse_named(text);
    if found.len() == 1 { found.pop() } else { None }
}

/// The text for the pills and the text still being typed.
pub fn join(pills: &[MailboxAddress], rest: &str) -> String {
    let mut parts: Vec<String> = pills.iter().map(format_recipient).collect();
    if !rest.trim().is_empty() {
        parts.push(rest.trim().to_owned());
    }
    parts.join("; ")
}

/// Whether two recipient texts name the same addresses, whatever their order, names or case.
pub fn same_addresses(a: &str, b: &str) -> bool {
    let set = |text: &str| -> HashSet<String> {
        let (valid, invalid) = parse(text);
        valid.into_iter().chain(invalid).map(|s| s.to_lowercase()).collect()
    };
    set(a) == set(b)
}

/// One recipient as text: "Elif Kaya <elif@x>", a name with a separator quoted.
pub fn format_recipient(m: &MailboxAddress) -> String {
    match m.name.as_deref() {
        Some(name) if !name.trim().is_empty() && name != m.address => {
            if name.contains([',', ';', '"', '<', '>']) {
                format!("\"{}\" <{}>", name.replace('"', ""), m.address)
            } else {
                format!("{name} <{}>", m.address)
            }
        }
        _ => m.address.clone(),
    }
}

/// The pills Exchange's MailTips mark: any warning, or only being outside the organization. Keys are lower case.
pub fn marks(tips: &[RecipientMailTips], message_bytes: i64) -> HashMap<String, RecipientMark> {
    let mut marks = HashMap::new();
    for t in tips {
        let external = t.external_member_count.unwrap_or(0);
        let total = t.total_member_count.unwrap_or(0);
        let warning = t.invalid_recipient
            || t.delivery_restricted
            || t.mailbox_full
            || t.out_of_office.is_some()
            || t.is_moderated
            || t.custom_tip.is_some()
            || total >= LARGE_AUDIENCE
            || t.max_message_size.is_some_and(|max| max > 0 && message_bytes > max)
            || (external > 0 && total > 1);
        if warning {
            marks.insert(t.address.to_lowercase(), RecipientMark::Warning);
        } else if external > 0 {
            marks.insert(t.address.to_lowercase(), RecipientMark::External);
        }
    }
    marks
}

/// A recipient box's state: its pills and the text being typed. The box only draws it and passes keys here.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RecipientField {
    pub pills: Vec<RecipientPill>,
    pub typing: String,
}

impl RecipientField {
    /// The recipients of a text (a reply's, a draft's): addresses as pills, the rest as typed text.
    pub fn from_value(text: &str) -> RecipientField {
        let (pills, typing) = split(text);
        RecipientField { pills: pills.into_iter().map(RecipientPill::new).collect(), typing }
    }

    /// The recipients as text: "Elif Kaya <elif@x>; ali@y; still typing".
    pub fn value(&self) -> String {
        join(&self.pills.iter().map(|p| p.address.clone()).collect::<Vec<_>>(), &self.typing)
    }

    fn has(&self, address: &str) -> bool {
        self.pills.iter().any(|p| p.is_address && same(&p.address.address, address))
    }

    fn push(&mut self, pill: RecipientPill) {
        if !(pill.is_address && self.has(&pill.address.address)) {
            self.pills.push(pill);
        }
    }

    /// The box's text after typing: every part ended by ";" becomes a pill (text that is no address a warned
    /// one), the rest stays typed.
    pub fn type_text(&mut self, text: &str) {
        let mut parts: Vec<&str> = text.split(';').collect();
        let rest = parts.pop().unwrap_or("");
        // After a pill the box starts afresh: no space left over from "; ".
        self.typing = if parts.is_empty() { rest } else { rest.trim_start() }.to_owned();
        for part in parts.into_iter().map(str::trim).filter(|p| !p.is_empty()) {
            self.push(RecipientPill::from_text(part));
        }
    }

    /// Enter: typed text that is one address becomes a pill (once). Whether it did.
    pub fn commit(&mut self) -> bool {
        let Some(address) = try_parse(self.typing.trim()) else { return false };
        self.push(RecipientPill::new(address));
        self.typing.clear();
        true
    }

    /// Backspace in an empty box removes the last pill. Whether it did.
    pub fn backspace(&mut self) -> bool {
        self.typing.is_empty() && self.pills.pop().is_some()
    }

    pub fn remove(&mut self, index: usize) {
        if index < self.pills.len() {
            self.pills.remove(index);
        }
    }

    /// A picked suggestion: a pill (unless already there); the typing is cleared.
    pub fn add(&mut self, address: MailboxAddress) {
        self.push(RecipientPill::new(address));
        self.typing.clear();
    }

    pub fn apply_marks(&mut self, marks: &HashMap<String, RecipientMark>) {
        for pill in &mut self.pills {
            pill.mark = marks.get(&pill.address.address.to_lowercase()).copied().unwrap_or_default();
        }
    }

    /// The directory's name for a pill typed as a bare address. Whether a pill changed.
    pub fn set_name(&mut self, address: &str, name: &str) -> bool {
        let mut changed = false;
        for pill in self.pills.iter_mut().filter(|p| same(&p.address.address, address) && p.needs_name()) {
            pill.set_name(name);
            changed |= !pill.needs_name();
        }
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn addresses(pills: &[MailboxAddress]) -> Vec<&str> {
        pills.iter().map(|p| p.address.as_str()).collect()
    }

    fn tip(address: &str) -> RecipientMailTips {
        RecipientMailTips {
            address: address.into(),
            out_of_office: None,
            mailbox_full: false,
            custom_tip: None,
            total_member_count: None,
            external_member_count: None,
            max_message_size: None,
            delivery_restricted: false,
            is_moderated: false,
            invalid_recipient: false,
        }
    }

    #[test]
    fn text_becomes_pills_and_back() {
        let (pills, typing) = split("Elif Kaya <elif@sirket.com>; ali@ornek.example, \"Kaya, Can\" <can@sirket.com>; yaz");
        assert_eq!(addresses(&pills), ["elif@sirket.com", "ali@ornek.example", "can@sirket.com"]);
        assert_eq!(pills[2].name.as_deref(), Some("Kaya, Can"));
        assert_eq!(typing, "yaz");
        assert_eq!(join(&pills, "yaz"), "Elif Kaya <elif@sirket.com>; ali@ornek.example; \"Kaya, Can\" <can@sirket.com>; yaz");
        assert_eq!(join(&pills[..1], " "), "Elif Kaya <elif@sirket.com>");
    }

    #[test]
    fn a_typed_word_that_is_no_address_stays_text() {
        let (pills, typing) = split("elif");
        assert_eq!((pills.len(), typing.as_str()), (0, "elif"));
    }

    #[test]
    fn typed_text_becomes_a_pill_only_as_an_address() {
        for (text, pill) in [("ali@ornek.example", true), ("Ali <ali@ornek.example>", true), ("ali", false), ("", false)] {
            assert_eq!(try_parse(text).is_some(), pill, "{text}");
        }
    }

    #[test]
    fn warnings_mark_their_pills() {
        let tips = [
            RecipientMailTips { mailbox_full: true, ..tip("FULL@sirket.com") },
            RecipientMailTips { total_member_count: Some(1), external_member_count: Some(1), ..tip("out@ornek.example") },
            tip("ok@sirket.com"),
            RecipientMailTips { total_member_count: Some(300), ..tip("big@sirket.com") },
        ];
        let marks = marks(&tips, 0);
        assert_eq!(marks["full@sirket.com"], RecipientMark::Warning);
        assert_eq!(marks["out@ornek.example"], RecipientMark::External);
        assert_eq!(marks["big@sirket.com"], RecipientMark::Warning);
        assert!(!marks.contains_key("ok@sirket.com"));
    }

    #[test]
    fn same_addresses_ignore_order_names_and_case() {
        assert!(same_addresses("elif@sirket.com; can@sirket.com", "Can Demir <CAN@sirket.com>; Elif <elif@sirket.com>"));
        assert!(same_addresses("", ""));
        assert!(!same_addresses("elif@sirket.com", "elif@sirket.com; can@sirket.com"));
        assert!(!same_addresses("elif@sirket.com", "elif@sirket.com; yazilan"));
    }

    #[test]
    fn a_name_with_a_comma_survives_pills_and_back() {
        let field = RecipientField::from_value("\"Yılmaz, Ali\" <ali@x.com>; ALI@x.com; ayse@x.com");
        assert_eq!(field.pills.len(), 2);
        assert_eq!(field.pills[0].address.name.as_deref(), Some("Yılmaz, Ali"));
        assert_eq!(field.typing, "");
        let again = RecipientField::from_value(&field.value());
        assert_eq!(again.pills, field.pills);
        let (valid, invalid) = crate::format::recipients::parse(&field.value());
        assert_eq!(valid, ["ali@x.com", "ayse@x.com"]);
        assert!(invalid.is_empty());
    }

    #[test]
    fn typing_a_semicolon_makes_pills_and_keeps_the_rest() {
        let mut field = RecipientField::default();
        field.type_text("ali@x.com; ayse");
        assert_eq!(field.pills.len(), 1);
        assert_eq!(field.pills[0].address.address, "ali@x.com");
        assert_eq!(field.typing, "ayse");
        field.type_text("ali@x.com; ayse; ALI@X.COM;");
        assert_eq!(field.pills.len(), 2, "the same address is not added again");
        assert_eq!(field.typing, "");
    }

    #[test]
    fn enter_makes_a_pill_only_of_an_address() {
        let mut field = RecipientField { typing: "ayse".into(), ..RecipientField::default() };
        assert!(!field.commit());
        assert_eq!((field.pills.len(), field.typing.as_str()), (0, "ayse"));
        field.typing = "ayse@x.com".into();
        assert!(field.commit());
        assert_eq!((field.pills.len(), field.typing.as_str()), (1, ""));
        field.typing = "AYSE@x.com".into();
        assert!(field.commit(), "the typing goes even when the address is already there");
        assert_eq!((field.pills.len(), field.typing.as_str()), (1, ""));
    }

    #[test]
    fn backspace_removes_the_last_pill_only_when_nothing_is_typed() {
        let mut field = RecipientField::from_value("a@x.com; b@x.com; ya");
        assert!(!field.backspace());
        assert_eq!(field.pills.len(), 2);
        field.typing.clear();
        assert!(field.backspace());
        assert_eq!(addresses(&field.pills.iter().map(|p| p.address.clone()).collect::<Vec<_>>()), ["a@x.com"]);
        field.remove(0);
        assert!(field.pills.is_empty());
        assert!(!field.backspace());
    }

    #[test]
    fn a_word_that_is_no_address_becomes_a_warned_pill_when_ended() {
        let mut field = RecipientField::default();
        field.type_text("ayse;");
        assert_eq!(field.pills.len(), 1);
        assert!(!field.pills[0].is_address);
        assert!(field.pills[0].has_warning());
        assert!(!field.pills[0].shows_initials());
        assert_eq!(field.value(), "ayse");
    }

    #[test]
    fn a_found_name_replaces_only_a_bare_address() {
        let mut field = RecipientField::from_value("emma@x.com; Can <can@x.com>");
        assert!(field.pills[0].needs_name() && !field.pills[1].needs_name());
        assert!(field.set_name("EMMA@x.com", "Emma Clarke"));
        assert!(!field.set_name("can@x.com", "Can Demir"));
        assert_eq!(field.pills[0].address.name.as_deref(), Some("Emma Clarke"));
        assert_eq!(field.pills[1].address.name.as_deref(), Some("Can"));
        assert_eq!(field.value(), "Emma Clarke <emma@x.com>; Can <can@x.com>");
    }

    #[test]
    fn a_picked_suggestion_and_marks() {
        let mut field = RecipientField { typing: "em".into(), ..RecipientField::default() };
        field.add(MailboxAddress { name: Some("Emma".into()), address: "emma@x.com".into() });
        field.add(MailboxAddress { name: None, address: "EMMA@x.com".into() });
        assert_eq!((field.pills.len(), field.typing.as_str()), (1, ""));
        field.apply_marks(&HashMap::from([("emma@x.com".to_string(), RecipientMark::External)]));
        assert!(field.pills[0].is_external() && !field.pills[0].shows_initials() && !field.pills[0].has_warning());
        field.apply_marks(&HashMap::new());
        assert_eq!(field.pills[0].mark, RecipientMark::None);
    }
}
