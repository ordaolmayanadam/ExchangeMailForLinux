//! Lines shared by the contact card and the person card (C# `ContactText`).

use crate::format::recipients::parse;

/// "Department · Company" (or any two parts), whichever are known; "" for neither.
pub fn organization(first: Option<&str>, second: Option<&str>) -> String {
    [first, second].into_iter().flatten().map(str::trim).filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ")
}

/// The contact editor's initials: the name they come from (first and last name) and what picks their color, as the
/// list will (the address when it is one, else the name).
pub fn preview(given: &str, surname: &str, email: &str) -> (String, String) {
    let name = format!("{} {}", given.trim(), surname.trim()).trim().to_owned();
    let (addresses, _) = parse(email);
    let key = match addresses.as_slice() {
        [one] => one.clone(),
        _ => name.clone(),
    };
    (name, key)
}

/// A "tel:" link for a phone number: its digits, with a leading "+" kept; none when it has no digits.
pub fn phone_uri(number: &str) -> Option<String> {
    let digits: String = number.chars().filter(char::is_ascii_digit).collect();
    if digits.is_empty() {
        return None;
    }
    let plus = if number.trim_start().starts_with('+') { "+" } else { "" };
    Some(format!("tel:{plus}{digits}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_preview_takes_initials_from_the_name_and_color_from_the_address() {
        assert_eq!(preview("Ayşe", " Kaya ", "ayse@x.com"), ("Ayşe Kaya".to_owned(), "ayse@x.com".to_owned()));
        assert_eq!(preview("Ayşe", "", "ayse at x"), ("Ayşe".to_owned(), "Ayşe".to_owned()));
        assert_eq!(preview("", "", ""), (String::new(), String::new()));
    }

    #[test]
    fn a_phone_link_keeps_the_digits_and_a_leading_plus() {
        assert_eq!(phone_uri("+90 (212) 555 01 02").as_deref(), Some("tel:+902125550102"));
        assert_eq!(phone_uri("0212 555 01 02").as_deref(), Some("tel:02125550102"));
        assert_eq!(phone_uri("dahili"), None);
        assert_eq!(phone_uri(""), None);
    }

    #[test]
    fn the_organization_joins_what_is_known() {
        assert_eq!(organization(Some(" Finans "), Some("Kuzey")), "Finans · Kuzey");
        assert_eq!(organization(None, Some("Kuzey")), "Kuzey");
        assert_eq!(organization(Some(" "), None), "");
    }
}
