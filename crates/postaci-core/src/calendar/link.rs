//! The online meeting an event links to (C# `MeetingLink`): the join address Exchange keeps for Teams/Skype
//! meetings, otherwise the first address of a known meeting service in the location or the description. Only those
//! services count, so another link in an invitation is never offered as "Toplantıya katıl".

use crate::message_html::decode;
use regex::Regex;
use std::sync::LazyLock;
use url::Url;

/// Hosts of meeting services, with their subdomains (company.zoom.us, company.webex.com, ...).
const KNOWN_HOSTS: [&str; 8] =
    ["teams.microsoft.com", "teams.live.com", "zoom.us", "meet.google.com", "webex.com", "meet.jit.si", "whereby.com", "gotomeeting.com"];

/// A host with a path, after http(s):// or on its own. C# also refuses a match right after a word character, `@`,
/// `.`, `-` or `/` (inside an e-mail address or another address); the regex crate has no look-behind, so
/// [`find_meeting_link`] checks that character itself.
static ADDRESS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?i)(?P<scheme>https?://)?(?P<host>(?:[a-z0-9](?:[a-z0-9-]*[a-z0-9])?\.)+[a-z]{2,})(?P<path>/[^\s"'<>]*)?"#).unwrap()
});

/// The first meeting address in the join address, the location or the body (HTML or text). Addresses may come with
/// http(s):// or without a scheme ("meet.company.example/room", opened over https). In the body a server without a
/// meeting path (a bare host in a signature) does not count; in the join address and the location, written as the
/// meeting's place, a meeting server alone does.
pub fn find_meeting_link(join_url: Option<&str>, location: Option<&str>, body: Option<&str>, extra_hosts: &[String]) -> Option<String> {
    let hosts: Vec<&str> = KNOWN_HOSTS.iter().copied().chain(extra_hosts.iter().map(String::as_str)).collect();
    for (text, place) in [(join_url, true), (location, true), (body, false)] {
        let Some(text) = text.filter(|t| !t.is_empty()) else { continue };
        let text = decode(text);
        let mut at = 0;
        while let Some(m) = ADDRESS.captures_at(&text, at) {
            let whole = m.get(0).unwrap();
            // Where the match starts right after a word or inside another address, look again one character later
            // (as a look-behind would).
            let before = text[..whole.start()].chars().next_back();
            if before.is_some_and(|c| c.is_alphanumeric() || matches!(c, '_' | '@' | '.' | '-' | '/')) {
                at = whole.start() + text[whole.start()..].chars().next().map_or(1, char::len_utf8);
                continue;
            }
            at = whole.end().max(whole.start() + 1);
            let path = m.name("path").map_or("", |p| p.as_str()).trim_end_matches(['.', ',', ';', ':', ')', '!', '?']);
            if path.len() <= 1 && !place {
                continue;
            }
            let scheme = m.name("scheme").map_or("https://".to_owned(), |s| s.as_str().to_ascii_lowercase());
            if let Ok(url) = Url::parse(&format!("{scheme}{}{path}", &m["host"]))
                && is_meeting(&url, &hosts)
            {
                return Some(url.to_string());
            }
        }
    }
    None
}

fn is_meeting(url: &Url, hosts: &[&str]) -> bool {
    let Some(host) = url.host_str() else { return false };
    // A self-hosted Jitsi is usually named after it (jitsi.company.example, meet-jitsi.company.example).
    host.split('.').any(|label| label.to_ascii_lowercase().contains("jitsi"))
        || hosts.iter().any(|h| host.eq_ignore_ascii_case(h) || host.to_ascii_lowercase().ends_with(&format!(".{}", h.to_ascii_lowercase())))
}

/// The meeting addresses added in Settings ("jitsi.company.example, meet.company.example"), as hosts.
pub fn parse_hosts(setting: &str) -> Vec<String> {
    let mut hosts: Vec<String> = Vec::new();
    for part in setting.split([',', ';', ' ', '\n', '\r', '\t']).filter(|p| !p.is_empty()) {
        let address = if part.contains("://") { part.to_owned() } else { format!("https://{part}") };
        if let Some(host) = Url::parse(&address).ok().and_then(|u| u.host_str().map(str::to_owned))
            && !hosts.iter().any(|h| h.eq_ignore_ascii_case(&host))
        {
            hosts.push(host);
        }
    }
    hosts
}

#[cfg(test)]
mod tests {
    use super::*;

    fn encode(s: &str) -> String {
        crate::message_html::encode(s)
    }

    #[test]
    fn known_meeting_services_and_jitsi_are_recognized() {
        for address in [
            "https://teams.microsoft.com/l/meetup-join/19%3ameeting_abc%40thread.v2/0?context=x",
            "https://company.zoom.us/j/123456789?pwd=abc",
            "https://meet.google.com/abc-defg-hij",
            "https://company.webex.com/meet/someone",
            "https://meet.jit.si/PlanningRoom",
            "https://jitsi.company.example/planning",
            "https://meet-jitsi.company.example/planning",
        ] {
            let body = format!(
                r#"<p>Agenda</p><p><a href="https://intranet.company.example/agenda">Agenda</a></p><p><a href="{}">Join</a></p>"#,
                encode(address)
            );
            assert_eq!(find_meeting_link(None, Some(""), Some(&body), &[]).as_deref(), Some(address), "{address}");
        }
    }

    #[test]
    fn only_meeting_services_count_and_the_organizations_own_hosts_can_be_added() {
        let body = "<p>Slides: https://intranet.company.example/slides. Room: https://toplanti.company.example/r/42.</p>";
        assert_eq!(find_meeting_link(None, Some("Room 3"), Some(body), &[]), None);
        let hosts = parse_hosts("toplanti.company.example; https://video.company.example/ ");
        assert_eq!(hosts, ["toplanti.company.example", "video.company.example"]);
        assert_eq!(find_meeting_link(None, Some(""), Some(body), &hosts).as_deref(), Some("https://toplanti.company.example/r/42"));
    }

    #[test]
    fn a_meeting_server_alone_counts_where_the_meeting_place_is_written() {
        // The location (and the join address) is written as the meeting's place: the server alone is enough there.
        let hosts = ["toplanti.company.example".to_owned()];
        assert_eq!(
            find_meeting_link(None, Some("toplanti.company.example"), None, &hosts).as_deref(),
            Some("https://toplanti.company.example/")
        );
        assert_eq!(find_meeting_link(Some("https://meet.jit.si"), None, None, &[]).as_deref(), Some("https://meet.jit.si/"));
        // A server that is not a meeting service still does not count, nor a meeting server alone in the body (a
        // signature's address).
        assert_eq!(find_meeting_link(None, Some("intranet.company.example"), None, &hosts), None);
        assert_eq!(find_meeting_link(None, None, Some("<p>toplanti.company.example</p>"), &hosts), None);
    }

    #[test]
    fn meeting_addresses_without_a_scheme_are_recognized() {
        let hosts = ["tvk.company.example".to_owned()];
        let cases: [(Option<&str>, Option<&str>, Option<&str>); 6] = [
            (Some("tvk.company.example/weekly-meeting"), None, Some("https://tvk.company.example/weekly-meeting")),
            (None, Some("<p>Bağlantı: tvk.company.example/weekly-meeting.</p>"), Some("https://tvk.company.example/weekly-meeting")),
            (
                None,
                Some(r#"<p><a href="http://tvk.company.example/weekly-meeting">tvk.company.example/weekly-meeting</a></p>"#),
                Some("http://tvk.company.example/weekly-meeting"),
            ),
            (Some("meet.jit.si/Planning"), None, Some("https://meet.jit.si/Planning")),
            // The server alone in the location is the meeting's place; inside an address in the body it is not.
            (Some("tvk.company.example"), Some("<p>Destek: destek@tvk.company.example</p>"), Some("https://tvk.company.example/")),
            (None, Some("<p>Destek: destek@tvk.company.example</p>"), None),
        ];
        for (location, body, expected) in cases {
            assert_eq!(find_meeting_link(None, location, body, &hosts).as_deref(), expected, "{location:?} {body:?}");
        }
    }

    #[test]
    fn exchanges_join_address_comes_first_then_the_location() {
        assert_eq!(
            find_meeting_link(Some("https://teams.microsoft.com/l/meetup-join/1"), Some("https://meet.jit.si/a"), Some("https://zoom.us/j/2"), &[])
                .as_deref(),
            Some("https://teams.microsoft.com/l/meetup-join/1")
        );
        assert_eq!(find_meeting_link(None, Some("https://meet.jit.si/a"), Some("https://zoom.us/j/2"), &[]).as_deref(), Some("https://meet.jit.si/a"));
    }

    #[test]
    fn an_address_inside_an_email_is_no_link() {
        assert_eq!(find_meeting_link(None, Some("ali@zoom.us/j/1"), None, &[]), None);
        assert_eq!(find_meeting_link(None, Some("https://intranet.example/go/zoom.us/j/1"), None, &[]), None);
    }

    #[test]
    fn html_entities_in_the_body_are_decoded() {
        let body = r#"<a href="https://teams.microsoft.com/l/meetup-join/1?context=a&amp;tenant=b">Katıl</a>"#;
        assert_eq!(find_meeting_link(None, None, Some(body), &[]).as_deref(), Some("https://teams.microsoft.com/l/meetup-join/1?context=a&tenant=b"));
    }
}
