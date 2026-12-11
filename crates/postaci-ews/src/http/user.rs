//! User name forms, split as the Windows client does (`AccountSettings`): a domain before a backslash.

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Account {
    pub domain: Option<String>,
    pub user: String,
}

pub fn parse_username(input: &str) -> Account {
    let input = input.trim();
    match input.split_once('\\') {
        Some((domain, user)) if !domain.is_empty() => Account { domain: Some(domain.to_string()), user: user.to_string() },
        Some((_, user)) => Account { domain: None, user: user.to_string() },
        None => Account { domain: None, user: input.to_string() },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_username_forms() {
        assert_eq!(parse_username(r"ŞİRKET\ali"), Account { domain: Some("ŞİRKET".into()), user: "ali".into() });
        assert_eq!(parse_username("ali@sirket.example"), Account { domain: None, user: "ali@sirket.example".into() });
        assert_eq!(parse_username("ali"), Account { domain: None, user: "ali".into() });
    }
}
