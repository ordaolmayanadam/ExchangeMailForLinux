//! Links that open nothing by a click alone ("Bağlantıları etkisizleştir"): "noclick_" goes before the last part of
//! the host, so the browser opens with an address that leads nowhere until it is taken out by hand.

//!
//! The body is a stranger's: an address is read as the browser reads it (character references, tabs and line ends
//! inside it, `https:\\`), wherever `href` could start an attribute. Tags are not taken apart: where one ends is what
//! a body written to get around this would hide. What cannot be read opens nothing.

use super::encode;
use regex::Regex;
use std::sync::LazyLock;
use url::{Host, Url};

const MARK: &str = "noclick_";
/// A longer host (with a user name before it) is not taken apart.
const LONGEST: usize = 2048;

static HREF: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)href\s*=\s*").unwrap());
/// An SVG animation sets a link's address without a script; `xml:base` gives a relative one its host; `srcdoc` holds a
/// document of its own.
static OTHER_WAYS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\b(?:attributeName|xml:base|srcdoc)(?P<eq>\s*=)").unwrap());

/// The body with every web link disarmed; other links (`mailto:`) stay.
pub(super) fn disarm(html: &str) -> String {
    let html = OTHER_WAYS.replace_all(html, "data-blocked-name${eq}");
    let mut out = String::with_capacity(html.len() + 256);
    let mut copied = 0;
    for name in HREF.find_iter(&html) {
        // An attribute's name: at the start, or after a space, a slash, another's closing quote or "xlink:".
        let starts = html[..name.start()].chars().next_back().is_none_or(|c| c.is_whitespace() || matches!(c, '/' | '"' | '\'' | ':'));
        if !starts {
            continue;
        }
        let Some(web) = web_address(&html, name.end()) else { continue };
        out.push_str(&html[copied..web.start]);
        // Another "href=" inside the host: which of the two the browser sees is not known here, so this one leads
        // nowhere and the other is looked at in its turn.
        let disarmed = web.disarmed.filter(|_| !HREF.is_match(&html[web.start..web.end]));
        copied = match disarmed {
            Some(address) => {
                out.push_str(&encode(&address));
                web.end
            }
            None => {
                out.push_str(MARK);
                web.start
            }
        };
    }
    out.push_str(&html[copied..]);
    out
}

/// A web address in an attribute's value: where its scheme starts and its host ends in the body, and that part
/// disarmed; none when it cannot be read.
struct WebAddress {
    start: usize,
    end: usize,
    disarmed: Option<String>,
}

fn web_address(html: &str, value: usize) -> Option<WebAddress> {
    let mut chars = Value::at(html, value);
    let mut at = chars.next()?;
    while at.c <= ' ' {
        at = chars.next()?;
    }
    let start = at.start;
    // The browser leaves tabs and line ends out of an address.
    let mut chars = std::iter::once(at).chain(chars).filter(|c| !matches!(c.c, '\t' | '\n' | '\r')).peekable();
    for expected in "http".chars() {
        chars.next().filter(|c| c.c.eq_ignore_ascii_case(&expected))?;
    }
    let mut colon = chars.next()?;
    let secure = colon.c.eq_ignore_ascii_case(&'s');
    if secure {
        colon = chars.next()?;
    }
    if colon.c != ':' {
        return None;
    }
    let mut end = colon.end;
    while let Some(slash) = chars.next_if(|c| matches!(c.c, '/' | '\\')) {
        end = slash.end;
    }
    let mut host = String::new();
    let mut readable = true;
    while let Some(c) = chars.next_if(|c| !matches!(c.c, '/' | '\\' | '?' | '#')) {
        end = c.end;
        // A space is in no host, and "href=" starts another link, looked at in its turn.
        let next_link = c.c == '=' && host.len() >= 4 && host.as_bytes()[host.len() - 4..].eq_ignore_ascii_case(b"href");
        readable = !c.unknown && c.c > ' ' && !next_link && host.len() < LONGEST;
        if !readable {
            break;
        }
        host.push(c.c);
    }
    let disarmed = if readable { disarmed(if secure { "https" } else { "http" }, &host) } else { None };
    Some(WebAddress { start, end, disarmed })
}

/// "https://ornek.com.tr" as "https://ornek.com.noclick_tr". An address without parts (IPv6) or one no browser would
/// take gives none.
fn disarmed(scheme: &str, authority: &str) -> Option<String> {
    let url = Url::parse(&format!("{scheme}://{authority}/")).ok()?;
    let host = match url.host()? {
        Host::Ipv6(_) => return None,
        host => host.to_string(),
    };
    let (name, dot) = host.strip_suffix('.').map_or((host.as_str(), ""), |name| (name, "."));
    let (before, last) = name.rfind('.').map_or(("", name), |i| name.split_at(i + 1));
    let mark = if last.starts_with(MARK) { "" } else { MARK };
    let user = match (url.username(), url.password()) {
        ("", None) => String::new(),
        (user, None) => format!("{user}@"),
        (user, Some(password)) => format!("{user}:{password}@"),
    };
    let port = url.port().map(|p| format!(":{p}")).unwrap_or_default();
    Some(format!("{scheme}://{user}{before}{mark}{last}{dot}{port}"))
}

/// A character of an attribute's value, with where it is written.
struct Written {
    c: char,
    start: usize,
    end: usize,
    /// A character reference this does not know.
    unknown: bool,
}

/// An attribute's value, character by character with its references read, to its closing quote (without quotes, to a
/// space or the tag's end).
struct Value<'a> {
    html: &'a str,
    at: usize,
    quote: Option<char>,
}

impl<'a> Value<'a> {
    fn at(html: &'a str, at: usize) -> Value<'a> {
        let quote = html[at..].chars().next().filter(|c| matches!(c, '"' | '\''));
        Value { html, at: at + quote.map_or(0, char::len_utf8), quote }
    }
}

impl Iterator for Value<'_> {
    type Item = Written;

    fn next(&mut self) -> Option<Written> {
        let rest = &self.html[self.at..];
        let c = rest.chars().next()?;
        let ends = match self.quote {
            Some(quote) => c == quote,
            None => c == '>' || c.is_ascii_whitespace(),
        };
        if ends {
            return None;
        }
        let (c, length, unknown) = if c == '&' { reference(rest) } else { (c, c.len_utf8(), false) };
        let start = self.at;
        self.at += length;
        Some(Written { c, start, end: self.at, unknown })
    }
}

/// The character reference at the start of `text`, and its length. Numeric ones need no ";", as in the browser; of the
/// named ones, those an address is made of.
fn reference(text: &str) -> (char, usize, bool) {
    let bytes = text.as_bytes();
    if bytes.get(1) == Some(&b'#') {
        let hex = matches!(bytes.get(2), Some(b'x' | b'X'));
        let (from, radix) = if hex { (3, 16) } else { (2, 10) };
        let digits = text[from.min(text.len())..].chars().take_while(|c| c.is_digit(radix)).count();
        if digits > 0 {
            let end = from + digits;
            let code = text[from..end].chars().fold(0u32, |n, d| n.saturating_mul(radix).saturating_add(d.to_digit(radix).unwrap_or(0)));
            let end = end + usize::from(bytes.get(end) == Some(&b';'));
            return (char::from_u32(code).unwrap_or('\u{fffd}'), end, false);
        }
    }
    const NAMED: [(&str, char); 14] = [
        ("&amp;", '&'), ("&colon;", ':'), ("&sol;", '/'), ("&bsol;", '\\'), ("&period;", '.'), ("&Tab;", '\t'), ("&NewLine;", '\n'),
        ("&commat;", '@'), ("&quest;", '?'), ("&num;", '#'), ("&lowbar;", '_'), ("&percnt;", '%'), ("&equals;", '='), ("&quot;", '"'),
    ];
    NAMED.iter().find(|(name, _)| text.starts_with(name)).map_or(('&', 1, true), |(name, c)| (*c, name.len(), false))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn link(address: &str) -> String {
        let html = disarm(&format!("<a href=\"{address}\">x</a>"));
        html.strip_prefix("<a href=\"").and_then(|h| h.strip_suffix("\">x</a>")).unwrap_or(&html).to_owned()
    }

    #[test]
    fn the_mark_goes_before_the_last_part_of_the_host() {
        assert_eq!(link("https://portal.ornek.com.tr/sayfa?id=1&amp;x=2#y"), "https://portal.ornek.com.noclick_tr/sayfa?id=1&amp;x=2#y");
        assert_eq!(link("https://example.com"), "https://example.noclick_com");
        assert_eq!(link("https://example.com?q=1"), "https://example.noclick_com?q=1");
        assert_eq!(link("http://10.0.0.5/giris"), "http://10.0.0.noclick_5/giris");
        assert_eq!(link("http://intranet:8080/a"), "http://noclick_intranet:8080/a");
        assert_eq!(link("https://ada:pw@example.com:8443/"), "https://ada:pw@example.noclick_com:8443/");
        assert_eq!(link("https://example.com./a"), "https://example.noclick_com./a");
    }

    #[test]
    fn only_web_links_change() {
        for other in ["mailto:a@example.com?subject=https://example.com", "tel:+902125551405", "#top", "cid:logo", "httpsx://example.com", "", "ara&unknown;"] {
            assert_eq!(link(other), other);
        }
        // An address in the text stays, also one in another address. (Shown HTML code, `<a href="https:…`, is marked too.)
        for html in ["<p>https://example.com</p>", "<img src=\"https://example.com/a.png\">", "<p>data-href=\"https://example.com\"</p>"] {
            assert_eq!(disarm(html), html);
        }
        assert_eq!(link("https://a.example/go?href=https://b.example/"), "https://a.noclick_example/go?href=https://b.example/");
        // One that carries the mark already gets no second.
        assert_eq!(link("https://example.noclick_com/a"), "https://example.noclick_com/a");
    }

    /// What a browser goes to for these is https://evil.example/a, however it is written.
    #[test]
    fn a_link_is_read_as_the_browser_reads_it() {
        for html in [
            "<a href=https://evil.example/a>x</a>",
            "<a href='https://evil.example/a'>x</a>",
            "<A CLASS=x HREF = \"HTTPS://EVIL.example/a\">x</A>",
            "<a/href=\"https://evil.example/a\">x</a>",
            "<a class=\"x\"href=\"https://evil.example/a\">x</a>",
            "<a title=\">\" href=\"https://evil.example/a\">x</a>",
            "<a title='href=\"' href=\"https://evil.example/a\">x</a>",
            "<a title='href=\"https:' href=\"https://evil.example/a\">x</a>",
            "<a title='href=\"https://b' href=\"https://evil.example/a\">x</a>",
            "<style><a x=\"</style><a href=\"https://evil.example/a\">x</a>",
            "<area href=\"https://evil.example/a\">",
            "<svg><a xlink:href=\"https://evil.example/a\"><text>x</text></a></svg>",
            "<a href=\" \n https://evil.example/a\">x</a>",
            "<a href=\"ht\ttps:/\n/evil.exa\tmple/a\">x</a>",
            "<a href=\"https:\\\\evil.example/a\">x</a>",
            "<a href=\"https:evil.example/a\">x</a>",
            "<a href=\"https:////evil.example/a\">x</a>",
            "<a href=\"&#104;ttps&colon;&sol;&#x2F;evil&period;example/a\">x</a>",
            "<a href=\"&#0000104ttps://evil.example/a\">x</a>",
            "<a href=\"&Tab;&#1;https://evil.example&sol;a\">x</a>",
            "<a href=\"https://%65vil.example/a\">x</a>",
        ] {
            let shown = disarm(html);
            assert!(shown.contains("://evil.noclick_example"), "{html} -> {shown}");
            assert!(!shown.to_lowercase().contains("evil.example"), "{html} -> {shown}");
        }
    }

    /// Not an address this can take apart: the link leads nowhere.
    #[test]
    fn what_cannot_be_read_opens_nothing() {
        for address in ["https://[::1]/a", "https://a b.example/", "https://evil&dot;example/a", "https://"] {
            assert_eq!(link(address), format!("noclick_{address}"));
        }
        let long = format!("https://{}@evil.example/", "a".repeat(5000));
        assert!(link(&long).starts_with("noclick_https://"));
    }

    /// An animation can set a link's address without a script, and `xml:base` can give a relative one its host.
    #[test]
    fn no_address_comes_in_another_way() {
        let html = disarm("<svg><a><set attributeName=\"href\" to=\"https://evil.example\"/></a><a XML:base = 'https://evil.example/' href=\"/a\">x</a></svg>");
        assert!(!html.to_lowercase().contains("attributename") && !html.to_lowercase().contains("xml:base"), "{html}");
        // A document inside the message, whose links are not seen here.
        let html = disarm("<iframe SrcDoc = \"&lt;a hre&#102;=&quot;https://evil.example/a&quot;&gt;x&lt;/a&gt;\"></iframe>");
        assert!(!html.to_lowercase().contains("srcdoc"), "{html}");
    }

    /// Every "href=" in a host starts another address: each is read up to the next one, not to the end of them all.
    #[test]
    fn a_host_is_read_no_further_than_the_next_link() {
        let html = "\"href=https:".repeat(3);
        let first = web_address(&html, "\"href=".len()).expect("a web address");
        assert!(first.disarmed.is_none());
        assert!(first.end <= "\"href=https:\"href=".len(), "read to {}", first.end);
        assert_eq!(disarm(&html).matches("noclick_https:").count(), 3);
    }

    #[test]
    fn a_disarmed_address_is_still_one_the_browser_takes() {
        for address in ["https://portal.ornek.com.tr/a", "http://10.0.0.5/", "https://şirket.example/", "http://intranet/"] {
            let shown = link(address);
            assert!(url::Url::parse(&shown).is_ok_and(|u| u.host_str().is_some_and(|h| h.contains("noclick_"))), "{shown}");
        }
    }
}
