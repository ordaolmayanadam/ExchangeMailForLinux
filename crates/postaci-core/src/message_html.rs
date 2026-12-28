//! Message bodies for the reading pane (C# `MailFormat`'s HTML side, `HtmlViewer.Show`): the document the sandboxed
//! frame shows, with its Content-Security-Policy, the reader's font and zoom, the dark scheme, pictures from the app's
//! own protocol, and the conversation document.

pub mod dark;
mod links;

/// Whether the body shows the inline picture with this content id ("cid:logo@01"), whatever the case.
pub fn references_content_id(html: &str, content_id: Option<&str>) -> bool {
    let id = content_id.unwrap_or("").trim_matches(['<', '>']);
    !id.is_empty() && html.to_lowercase().contains(&format!("cid:{}", id.to_lowercase()))
}

/// How the reader wants bodies shown (C# `HtmlViewer.Show` and `ApplyReadingPreferences`' arguments).
#[derive(Debug, Clone, PartialEq)]
pub struct BodyOptions {
    /// Remote pictures and styles load ("Resimleri göster", or always in Settings).
    pub allow_remote: bool,
    /// Web links open with "noclick_" in their host ("Bağlantıları etkisizleştir").
    pub disarm_links: bool,
    /// Messages are shown dark: the app is dark and "Koyu ileti gövdeleri" is on.
    pub dark: bool,
    /// "Açık arka plan": this message light although messages are dark.
    pub light_background: bool,
    /// The reading font; empty for the default.
    pub font_family: String,
    /// The reading font also over fonts the message sets itself.
    pub override_fonts: bool,
    /// 1.0 is 100%.
    pub zoom: f32,
    /// The dark page, from the color set (`messageBackground` of its dark theme).
    pub dark_background: String,
}

impl Default for BodyOptions {
    fn default() -> BodyOptions {
        BodyOptions {
            allow_remote: false,
            disarm_links: false,
            dark: false,
            light_background: false,
            font_family: String::new(),
            override_fonts: false,
            zoom: 1.0,
            dark_background: crate::theme::default_palette().dark["messageBackground"].clone(),
        }
    }
}

/// The document the sandboxed frame shows (`srcdoc`). Its Content-Security-Policy comes before anything of the
/// message: no scripts, no forms, no `<base>`, no frames or plugins; pictures, styles and fonts only from the message
/// itself (`data:`) and the app (`postaci:`), and from the web only with `allow_remote`. No `<meta>` pragma or
/// `<link>` of the message's counts (links only while the web is not allowed); `cid:` pictures come from
/// `postaci://cid/<id>`.
pub fn prepare(body: &str, opts: &BodyOptions) -> String {
    let scheme_dark = opts.dark && !opts.light_background;
    let body = if scheme_dark { dark::apply(body, &opts.dark_background) } else { body.to_owned() };
    // A message's own dark or light variant goes by how it is shown here; WebKit would ask the desktop.
    let body = SCHEME_QUERY.replace_all(&body, |c: &Captures| if c[1].eq_ignore_ascii_case("dark") == scheme_dark { "(min-width:0)" } else { "(max-width:0)" });
    let body = CID.replace_all(&body, "${prefix}postaci://cid/");
    // No pragma of the message's own counts, whatever it says or however it is written (a refresh would take the frame
    // elsewhere, and the app opens any web address the frame goes to in the browser).
    let body = PRAGMA.replace_all(&body, "data-blocked-pragma${eq}").into_owned();
    // Link hints (preconnect, dns-prefetch, prefetch) reach the web before the policy is asked.
    let body = if opts.allow_remote { body } else { LINK.replace_all(&body, "<x-blocked-link").into_owned() };
    // A link opens through the frame, where the app catches it: a target of its own would ask for a window.
    let body = TARGET.replace_all(&body, "${open}");
    // Last, over all the rest has made of the body.
    let body = if opts.disarm_links { links::disarm(&body).into() } else { body };

    let remote = if opts.allow_remote { " https: http:" } else { "" };
    let mut head = format!(
        "<meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; script-src 'none'; object-src 'none'; frame-src 'none'; \
         form-action 'none'; base-uri 'none'; img-src postaci: data:{remote}; style-src 'unsafe-inline'{remote}; font-src data:{remote}; \
         media-src postaci: data:\"><meta charset=\"utf-8\"><base target=\"_self\">\
         <style>body{{font-family:'Segoe UI',Calibri,sans-serif;font-size:10.5pt;margin:12px;word-wrap:break-word}}img{{max-width:100%;height:auto}}"
    );
    if scheme_dark {
        // :where() keeps the background below any the message gives html itself; a body background of its own still
        // shows over it. Text without a color is as light as black text is made. Not "light dark": WebKit would choose
        // by the desktop, and draw black on the dark page on a light one.
        let page = &opts.dark_background;
        head.push_str(&format!(":root{{color-scheme:dark}}:where(html){{background:{page};color:{}}}", dark::text(page)));
    } else if opts.dark {
        head.push_str(":root{color-scheme:light}:where(html){background:#fff}");
    }
    let font = opts.font_family.trim();
    if !font.is_empty() {
        let stack = format!("'{}',sans-serif", font.replace(['\'', '"', '<', '>', ';', '{', '}', '\\'], ""));
        if opts.override_fonts {
            head.push_str(&format!("body,body *{{font-family:{stack} !important}}"));
        } else {
            head.push_str(&format!("body{{font-family:{stack}}}"));
        }
    }
    if opts.zoom > 0.0 && (opts.zoom - 1.0).abs() > 0.001 {
        let zoom = format!("{:.2}", opts.zoom);
        head.push_str(&format!("html{{zoom:{}}}", zoom.trim_end_matches('0').trim_end_matches('.')));
    }
    // The message's own <html>, <head> and <body> after this merge into these: what its head holds lands in this
    // head, after the policy.
    format!("<!DOCTYPE html><html><head>{head}</style></head>{body}")
}

/// A plain-text body as HTML, as written.
pub fn text_body(text: &str) -> String {
    format!("<pre style=\"white-space:pre-wrap;font-family:inherit;font-size:inherit\">{}</pre>", encode(text))
}

/// Whether the body has remote pictures or backgrounds (the strip that offers to show them).
pub fn has_remote_content(html: &str) -> bool {
    REMOTE.is_match(html)
}

/// HTML-encodes text (as .NET's `WebUtility.HtmlEncode`).
pub fn encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
    out
}

/// What is inside `<body>` (or the whole fragment), without scripts.
pub fn extract_body_html(html: &str) -> String {
    let inner = BODY_CONTENT.captures(html).map_or(html, |c| c.get(1).unwrap().as_str());
    SCRIPT_BLOCK.replace_all(inner, "").into_owned()
}

/// Rough HTML → text: line breaks and block ends become new lines, tags go, entities are read.
pub fn html_to_plain_text(html: &str) -> String {
    if html.trim().is_empty() {
        return String::new();
    }
    let text = extract_body_html(html);
    let text = STYLE_BLOCK.replace_all(&text, "");
    let text = LINE_BREAK.replace_all(&text, "\n");
    let text = BLOCK_END.replace_all(&text, "\n");
    let text = ANY_TAG.replace_all(&text, "");
    let text = decode(&text).replace('\u{a0}', " ").replace("\r\n", "\n");
    EXTRA_BLANK_LINES.replace_all(&text, "\n\n").trim().to_owned()
}

/// Reads character references: numeric ones and the named ones mail uses.
pub(crate) fn decode(text: &str) -> String {
    ENTITY
        .replace_all(text, |c: &regex::Captures| {
            let name = &c[1];
            let code = if let Some(hex) = name.strip_prefix("#x").or_else(|| name.strip_prefix("#X")) {
                u32::from_str_radix(hex, 16).ok()
            } else if let Some(dec) = name.strip_prefix('#') {
                dec.parse().ok()
            } else {
                NAMED_ENTITIES.iter().find(|(n, _)| *n == name).map(|(_, v)| *v)
            };
            code.and_then(char::from_u32).map_or_else(|| c[0].to_owned(), String::from)
        })
        .into_owned()
}

const NAMED_ENTITIES: [(&str, u32); 26] = [
    ("amp", 38), ("lt", 60), ("gt", 62), ("quot", 34), ("apos", 39), ("nbsp", 160), ("copy", 169), ("reg", 174),
    ("trade", 8482), ("euro", 8364), ("hellip", 8230), ("ndash", 8211), ("mdash", 8212), ("lsquo", 8216),
    ("rsquo", 8217), ("ldquo", 8220), ("rdquo", 8221), ("laquo", 171), ("raquo", 187), ("bull", 8226),
    ("middot", 183), ("deg", 176), ("shy", 173), ("zwnj", 8204), ("zwj", 8205), ("times", 215),
];

/// A header for printing only (hidden on screen): the subject, then label and value rows; empty rows are left out.
pub fn print_header(subject: &str, rows: &[(&str, String)]) -> String {
    let mut html = String::from(
        "<div class=\"pc-print\" style=\"font-family:'Segoe UI',sans-serif;font-size:12px;margin:0 0 14px;padding-bottom:10px;border-bottom:1px solid rgba(128,128,128,.5)\">",
    );
    html.push_str(&format!("<div style=\"font-size:18px;font-weight:600;margin-bottom:6px\">{}</div>", encode(subject)));
    for (label, value) in rows.iter().filter(|(_, v)| !v.is_empty()) {
        html.push_str(&format!("<div><b>{}</b> {}</div>", encode(label), encode(value)));
    }
    html.push_str("</div>");
    html
}

/// Puts `header` (with its screen-hiding style) at the start of the body.
pub fn add_print_header(html: &str, header: &str) -> String {
    let header = format!("<style>@media screen{{.pc-print{{display:none}}}}</style>{header}");
    let at = BODY_TAG.find(html).map(|m| m.end()).or_else(|| html.to_ascii_lowercase().find("</head>").map(|i| i + "</head>".len()));
    match at {
        Some(at) => format!("{}{header}{}", &html[..at], &html[at..]),
        None => format!("{header}{html}"),
    }
}

/// Styles of the conversation document. Its header text takes the text color, dimmed, not a fixed gray, so it reads
/// in the dark scheme too. The class names are prefixed so a message's own styles don't reach them. Printing leaves
/// out the folded messages.
const THREAD_STYLE: &str = concat!(
    "<style>",
    ".pc-msg+.pc-msg{border-top:1px solid rgba(128,128,128,.16)}",
    ".pc-msg>summary{list-style:none;display:flex;align-items:flex-start;gap:10px;margin:4px -6px;padding:6px;border-radius:4px;font-family:'Segoe UI',sans-serif;font-size:12px;cursor:default}",
    ".pc-msg>summary::-webkit-details-marker{display:none}",
    ".pc-msg>summary:hover{background:rgba(128,128,128,.12)}",
    ".pc-msg>summary:focus-visible{outline:2px solid;outline-offset:-2px}",
    ".pc-main{flex:1;min-width:0}",
    ".pc-line{display:flex;align-items:baseline;gap:8px;line-height:24px}",
    ".pc-name{flex:none;max-width:60%;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;font-size:14px;font-weight:600}",
    ".pc-preview{flex:1;min-width:0;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;font-size:13px;opacity:.7}",
    ".pc-date{flex:none;margin-left:auto;opacity:.7}",
    ".pc-to{display:block;opacity:.7}",
    ".pc-msg[open] .pc-preview,.pc-msg:not([open]) .pc-to{display:none}",
    ".pc-body{padding:2px 0 14px}",
    "@media screen{.pc-print{display:none}}",
    "@media print{.pc-msg:not([open]){display:none}.pc-msg+.pc-msg{border-top:none}.pc-msg[open]~.pc-msg[open]{border-top:1px solid rgba(128,128,128,.35)}}",
    "</style>"
);

/// Whether a conversation's message is shown open: the newest, the unread ones, or all when asked.
pub fn is_open_in_thread(message: &ThreadMessage, index: usize, expand_all: bool) -> bool {
    expand_all || index == 0 || !message.is_read
}

/// One document for a conversation, newest first: the newest and unread messages open, each under a header like the
/// single message's (sender, short date at the right, recipients); the older ones folded to a line with sender, first
/// line and date, which opens in place (`<details>`, no script). Header values are encoded; the bodies go through
/// [`prepare`] with the rest.
pub fn thread_html<Tz: TimeZone>(messages: &[ThreadMessage], expand_all: bool, now: &DateTime<Tz>) -> String {
    let mut html = String::from(THREAD_STYLE);
    html.push_str("<div>");
    for (i, m) in messages.iter().enumerate() {
        let name = m.from.as_ref().map_or("", |f| f.display());
        let key = m.from.as_ref().map(|f| f.address.as_str()).filter(|a| !a.is_empty()).unwrap_or(name);
        let (fill, ink) = LIGHT_COLORS[color_index(key)];
        html.push_str(if is_open_in_thread(m, i, expand_all) { "<details class=\"pc-msg\" open><summary>" } else { "<details class=\"pc-msg\"><summary>" });
        // The sender's initials in their color, as in the list and on person cards.
        html.push_str(&format!(
            "<span aria-hidden=\"true\" style=\"flex:none;width:24px;height:24px;border-radius:50%;display:inline-flex;align-items:center;justify-content:center;font-size:10px;font-weight:600;background-color:{fill};color:{ink}\">{}</span>",
            encode(&initials(name))
        ));
        html.push_str(&format!(
            "<span class=\"pc-main\"><span class=\"pc-line\"><span class=\"pc-name\">{}</span><span class=\"pc-preview\">{}</span><span class=\"pc-date\" title=\"{}\">{}</span></span>",
            encode(name),
            encode(&first_line(m)),
            encode(&long_date(m.received.as_ref(), &now.timezone())),
            encode(&header_date(m.received.as_ref(), now)),
        ));
        if !m.to.is_empty() {
            let all = m.to.iter().map(MailboxAddress::display).collect::<Vec<_>>().join("; ");
            html.push_str(&format!("<span class=\"pc-to\" title=\"{}\">{} {}</span>", encode(&all), encode(text(S::Mail_ToLabel)), encode(&recipient_line(&m.to))));
        }
        html.push_str("</span></summary><div class=\"pc-body\">");
        if !m.body.is_empty() {
            html.push_str(&if m.is_html { extract_body_html(&m.body) } else { encode(&m.body).replace("\r\n", "\n").replace('\n', "<br>") });
        } else {
            html.push_str(&format!("<p>{}</p>", encode(&m.preview)));
        }
        html.push_str("</div></details>");
    }
    html.push_str("</div>");
    html
}

/// What a folded message shows after the sender: the start of its text on one line.
fn first_line(m: &ThreadMessage) -> String {
    let text = if !m.preview.is_empty() { m.preview.clone() } else if m.is_html { html_to_plain_text(&m.body) } else { m.body.clone() };
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    text.chars().take(200).collect()
}

use crate::format::avatar::{color_index, initials, LIGHT_COLORS};
use crate::format::mail_format::{header_date, long_date, recipient_line};
use crate::strings::{text, S};
use chrono::{DateTime, TimeZone};
use postaci_ews::model::{MailboxAddress, ThreadMessage};
use regex::{Captures, Regex};
use std::sync::LazyLock;

macro_rules! pattern {
    ($name:ident, $re:expr) => {
        static $name: LazyLock<Regex> = LazyLock::new(|| Regex::new($re).unwrap());
    };
}

pattern!(CID, r#"(?i)(?P<prefix>(?:\bsrc|\bbackground)\s*=\s*["']?\s*|url\(\s*["']?\s*)cid:"#);
pattern!(SCHEME_QUERY, r"(?i)\(\s*prefers-color-scheme\s*:\s*(dark|light)\s*\)");
pattern!(PRAGMA, r"(?i)\bhttp-equiv(?P<eq>\s*=)");
pattern!(LINK, r"(?i)<link\b");
pattern!(TARGET, r#"(?i)(?P<open><(?:a|area|form)\b[^>]*?)\s+target\s*=\s*(?:"[^"]*"|'[^']*'|[^\s>]+)"#);
pattern!(REMOTE, r#"(?i)(?:src|background)\s*=\s*["']?\s*https?://|url\(\s*["']?\s*https?://"#);
pattern!(BODY_CONTENT, r"(?is)<body[^>]*>(.*)</body>");
pattern!(BODY_TAG, r"(?i)<body\b[^>]*>");
pattern!(SCRIPT_BLOCK, r"(?is)<script\b.*?</script\s*>");
pattern!(STYLE_BLOCK, r"(?is)<style\b.*?</style\s*>");
pattern!(LINE_BREAK, r"(?i)<br\s*/?>");
pattern!(BLOCK_END, r"(?i)</(?:p|div|li|tr|h[1-6])\s*>");
pattern!(ANY_TAG, r"<[^>]+>");
pattern!(EXTRA_BLANK_LINES, r"\n[ \t]*\n(?:\s*\n)+");
pattern!(ENTITY, r"&(#[0-9]{1,7}|#[xX][0-9a-fA-F]{1,6}|[a-zA-Z]{2,8});");

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{DateTime, Duration, FixedOffset, TimeZone};
    use postaci_ews::model::{ItemId, MailboxAddress, ThreadMessage};
    use regex::Regex;

    fn options() -> BodyOptions {
        BodyOptions { dark_background: "#3A3A42".into(), ..BodyOptions::default() }
    }

    fn csp(document: &str) -> String {
        let m = Regex::new(r#"<meta http-equiv="Content-Security-Policy" content="([^"]*)">"#).unwrap();
        m.captures(document).expect("a policy")[1].to_owned()
    }

    fn directive<'a>(policy: &'a str, name: &str) -> &'a str {
        policy.split(';').map(str::trim).find(|d| d.starts_with(&format!("{name} "))).unwrap_or_else(|| panic!("{name} in {policy}"))
    }

    /// The lines between a conversation's messages only hint at the change of message, like the app's own dividers; on
    /// paper, with no pictures' colors beside them, they stay as they were.
    #[test]
    fn a_conversations_dividers_are_faint_on_screen() {
        assert!(THREAD_STYLE.contains(".pc-msg+.pc-msg{border-top:1px solid rgba(128,128,128,.16)}"));
        assert!(THREAD_STYLE.contains(".pc-msg[open]~.pc-msg[open]{border-top:1px solid rgba(128,128,128,.35)}"));
    }

    #[test]
    fn a_body_references_a_picture_by_its_content_id() {
        assert!(references_content_id("<img src=\"CID:logo@01\">", Some("<logo@01>")));
        assert!(!references_content_id("<img src=\"cid:logo@02\">", Some("logo@01")));
        assert!(!references_content_id("<img src=\"cid:logo@01\">", None));
        assert!(!references_content_id("<img>", Some("")));
    }

    #[test]
    fn a_hostile_body_runs_nothing_and_loads_nothing_remote() {
        let body = r#"<html><head><meta http-equiv="refresh" content="0;url=https://x"><META HTTP-EQUIV=Refresh CONTENT="1; URL=https://y"><base href=https://x/></head>
            <body onload="alert(1)"><script>alert(2)</script><form action=https://x><input name=p></form>
            <img src=https://x/a.png><div style="background:url(https://x/b.png)">x</div></body></html>"#;
        let document = prepare(body, &options());

        // The policy comes first, before anything of the message's own.
        assert!(document.starts_with("<!DOCTYPE html><html><head><meta http-equiv=\"Content-Security-Policy\""));
        let policy = csp(&document);
        assert_eq!(directive(&policy, "default-src"), "default-src 'none'");
        assert_eq!(directive(&policy, "script-src"), "script-src 'none'");
        assert_eq!(directive(&policy, "form-action"), "form-action 'none'");
        assert_eq!(directive(&policy, "base-uri"), "base-uri 'none'");
        assert_eq!(directive(&policy, "object-src"), "object-src 'none'");
        assert_eq!(directive(&policy, "frame-src"), "frame-src 'none'");
        for name in ["img-src", "style-src", "font-src"] {
            let d = directive(&policy, name);
            assert!(!d.contains("http") && !d.contains('*'), "{d}");
        }
        // A refresh would take the frame elsewhere: it no longer is one.
        assert!(!Regex::new(r"(?i)http-equiv\s*=\s*.?refresh").unwrap().is_match(&document), "{document}");
        assert!(has_remote_content(body));
    }

    /// The message's own pragmas, whatever they say: what is left of them in the document.
    fn pragmas(document: &str) -> usize {
        // The first is the app's own Content-Security-Policy.
        Regex::new(r"(?i)\bhttp-equiv\s*=").unwrap().find_iter(document).count() - 1
    }

    #[test]
    fn a_refresh_written_to_slip_past_a_simple_reading_is_disarmed_too() {
        for body in [
            r#"<meta http-equiv="&#114;efresh" content="0;url=https://x">"#,
            r#"<meta http-equiv="&#x72;efresh" content="0;url=https://x">"#,
            r#"<meta content="0;url=https://x/>" http-equiv=refresh>"#,
            r#"<meta content='>' HTTP-EQUIV = 'Refresh' >"#,
        ] {
            let document = prepare(body, &options());
            assert_eq!(pragmas(&document), 0, "{document}");
            assert!(document.starts_with("<!DOCTYPE html><html><head><meta http-equiv=\"Content-Security-Policy\""));
        }
    }

    #[test]
    fn link_hints_reach_nothing_until_remote_content_is_allowed() {
        let body = r#"<head><link rel=preconnect href=https://t.example><LINK rel="dns-prefetch" href="//t.example"></head><p>x"#;
        let blocked = prepare(body, &options());
        assert!(!Regex::new(r"(?i)<link\b").unwrap().is_match(&blocked), "{blocked}");
        let allowed = prepare(body, &BodyOptions { allow_remote: true, ..options() });
        assert!(allowed.contains("<link rel=preconnect"), "{allowed}");
    }

    #[test]
    fn remote_pictures_load_once_allowed() {
        let policy = csp(&prepare("<img src=https://x/a.png>", &BodyOptions { allow_remote: true, ..options() }));
        assert_eq!(directive(&policy, "img-src"), "img-src postaci: data: https: http:");
        assert!(directive(&policy, "style-src").ends_with(" https: http:"));
        assert_eq!(directive(&policy, "script-src"), "script-src 'none'");
    }

    #[test]
    fn cid_images_are_served_from_the_app_protocol() {
        let document = prepare(
            r#"<img src="cid:logo@01"><img src='CID:image001.png@01DA'><td background=cid:bg><div style="background:url( 'cid:x' )">cid:text</div>"#,
            &options(),
        );
        assert!(document.contains(r#"<img src="postaci://cid/logo@01">"#), "{document}");
        assert!(document.contains("<img src='postaci://cid/image001.png@01DA'>"));
        assert!(document.contains("background=postaci://cid/bg"));
        assert!(document.contains("url( 'postaci://cid/x' )"));
        assert!(document.contains(">cid:text<")); // the text stays as written
        assert_eq!(directive(&csp(&document), "img-src"), "img-src postaci: data:");
    }

    #[test]
    fn remote_content_is_what_the_banner_offers() {
        assert!(has_remote_content(r#"<img src="https://x/a.png">"#));
        assert!(has_remote_content("<td background='http://x/b.png'>"));
        assert!(has_remote_content(r#"<div style="background:URL( "https://x")">"#));
        assert!(!has_remote_content(r#"<img src="cid:a"><a href="https://x">bağlantı</a>"#));
    }

    #[test]
    fn dark_scheme_is_offered_only_when_asked() {
        let body = "<p>Merhaba</p>";
        let dark = prepare(body, &BodyOptions { dark: true, ..options() });
        assert!(dark.contains(":root{color-scheme:dark}:where(html){background:#3A3A42;"), "{dark}");
        let light = prepare(body, &BodyOptions { dark: true, light_background: true, ..options() });
        assert!(light.contains(":root{color-scheme:light}:where(html){background:#fff}"));
        let plain = prepare(body, &options());
        assert!(!plain.contains("color-scheme"));
    }

    #[test]
    fn text_without_a_color_is_light_on_the_dark_page_whatever_the_system_says() {
        // "light dark" let WebKit choose by the desktop: black text on the dark page of a dark app on a light desktop.
        let dark = BodyOptions { dark: true, dark_background: "#3A3A42".into(), ..options() };
        let document = prepare("<p>düz</p><p style='color:black'>siyah</p>", &dark);
        assert!(document.contains(":root{color-scheme:dark}"), "{document}");
        let black = document.split("style='color:").nth(1).unwrap().split('\'').next().unwrap().to_owned();
        assert!(document.contains(&format!(":where(html){{background:#3A3A42;color:{black}}}")), "as black text is shown: {document}");
    }

    #[test]
    fn a_messages_own_variant_follows_how_it_is_shown_not_the_desktop() {
        let body = "<style>@media (prefers-color-scheme: dark){p{color:#eee}}@media screen and (Prefers-Color-Scheme:light){p{color:#111}}</style><p>x</p>";
        let (on, off) = ("(min-width:0)", "(max-width:0)");
        let dark = BodyOptions { dark: true, ..options() };
        let document = prepare(body, &dark);
        assert!(document.contains(&format!("@media {on}{{p{{color:#eee}}")) && document.contains(&format!("and {off}{{p{{color:#111}}")), "{document}");
        for light in [options(), BodyOptions { light_background: true, ..dark }] {
            let document = prepare(body, &light);
            assert!(document.contains(&format!("@media {off}{{p{{color:#eee}}")) && document.contains(&format!("and {on}{{p{{color:#111}}")), "{document}");
        }
    }

    #[test]
    fn only_the_dark_scheme_adapts_colors() {
        let body = r#"<p style="color:black">x</p>"#;
        assert!(!prepare(body, &BodyOptions { dark: true, ..options() }).contains("color:black"));
        assert!(prepare(body, &BodyOptions { dark: true, light_background: true, ..options() }).contains("color:black"));
        assert!(prepare(body, &options()).contains("color:black"));
    }

    #[test]
    fn the_reading_font_and_zoom_apply() {
        let document = prepare("<p>x</p>", &BodyOptions { font_family: "Noto Serif".into(), zoom: 1.25, ..options() });
        assert!(document.contains("body{font-family:'Noto Serif',sans-serif}"), "{document}");
        assert!(document.contains("html{zoom:1.25}"));
        let forced = prepare("<p>x</p>", &BodyOptions { font_family: "Noto Serif".into(), override_fonts: true, ..options() });
        assert!(forced.contains("body,body *{font-family:'Noto Serif',sans-serif !important}"));
        assert!(!prepare("<p>x</p>", &options()).contains("zoom"));
    }

    #[test]
    fn reading_override_forces_font_on_all_elements_and_defaults_change_nothing() {
        let body = r#"<p style="font-family:Arial">x</p>"#;
        let forced = prepare(body, &BodyOptions { font_family: "Verdana".into(), override_fonts: true, ..options() });
        assert!(forced.contains("body,body *{font-family:'Verdana',sans-serif !important}"), "{forced}");
        // No font chosen: forcing has nothing to force.
        assert_eq!(prepare(body, &BodyOptions { override_fonts: true, ..options() }), prepare(body, &options()));
    }

    #[test]
    fn a_plain_text_body_is_shown_as_written() {
        assert_eq!(text_body("Merhaba,\n<b>yarın</b> & sonra"), "<pre style=\"white-space:pre-wrap;font-family:inherit;font-size:inherit\">Merhaba,\n&lt;b&gt;yarın&lt;/b&gt; &amp; sonra</pre>");
    }

    #[test]
    fn html_to_plain_text_keeps_line_structure() {
        assert_eq!(
            html_to_plain_text("<html><head><style>p{}</style></head><body><p>Merhaba,<br>Yarın izindeyim.</p><p></p><div>Ali &amp; Co</div></body></html>"),
            "Merhaba,\nYarın izindeyim.\n\nAli & Co"
        );
        assert_eq!(html_to_plain_text("a&nbsp;b &#252; &#x15F; &lt;c&gt;"), "a b ü ş <c>");
    }

    #[test]
    fn extract_body_html_drops_document_wrapper_and_scripts() {
        assert_eq!(extract_body_html(r#"<html><head><title>t</title></head><body class="x"><p>a</p><script>alert(1)</script></body></html>"#), "<p>a</p>");
        assert_eq!(extract_body_html("<b>frag</b>"), "<b>frag</b>");
    }

    #[test]
    fn a_printout_starts_with_the_header() {
        let header = print_header("Gündem", &[("Kimden:", "Elif".into()), ("Bilgi:", String::new())]);
        assert!(header.starts_with("<div class=\"pc-print\""));
        assert!(header.contains("<div><b>Kimden:</b> Elif</div>"));
        assert!(!header.contains("Bilgi:")); // empty rows are left out
        let with = add_print_header("<html><body class=x><p>a</p></body></html>", &header);
        assert!(with.starts_with("<html><body class=x><style>@media screen{.pc-print{display:none}}</style><div class=\"pc-print\""));
        assert!(add_print_header("<p>a</p>", "H").ends_with("H<p>a</p>"));
    }

    // ---- the conversation document (C# ReadingPaneTests, DarkMessageTests) ----

    fn now() -> DateTime<FixedOffset> {
        FixedOffset::east_opt(3 * 3600).unwrap().with_ymd_and_hms(2026, 12, 2, 12, 0, 0).unwrap()
    }

    fn message(id: &str, from: &str, body: &str, is_read: bool, days_ago: i64, to: &[&str]) -> ThreadMessage {
        let person = |n: &str| MailboxAddress { name: Some(n.into()), address: format!("{}@sirket.example", n.to_lowercase()) };
        ThreadMessage {
            item_id: ItemId::new(id, None),
            subject: "Gündem".into(),
            from: Some(person(from)),
            to: to.iter().map(|t| person(t)).collect(),
            received: Some(now() - Duration::days(days_ago)),
            body: format!("<p>{body}</p>"),
            is_html: true,
            preview: body.into(),
            item_class: "IPM.Note".into(),
            is_read,
        }
    }

    fn open_states(html: &str) -> Vec<bool> {
        Regex::new(r#"<details class="pc-msg"( open)?>"#).unwrap().captures_iter(html).map(|c| c.get(1).is_some()).collect()
    }

    #[test]
    fn the_newest_and_unread_messages_are_open_the_older_folded() {
        let html = thread_html(
            &[message("3", "Elif", "En yeni", true, 0, &[]), message("2", "Deniz", "Okunmamış", false, 1, &[]), message("1", "Elif", "En eski", true, 2, &[])],
            false,
            &now(),
        );
        assert_eq!(open_states(&html), [true, true, false]);
        assert!(html.contains("<span class=\"pc-preview\">En eski</span>"));
        assert!(!html.contains("<script"));

        let all = thread_html(&[message("3", "Elif", "a", true, 0, &[]), message("2", "Deniz", "b", true, 0, &[]), message("1", "Elif", "c", true, 0, &[])], true, &now());
        assert_eq!(open_states(&all), [true, true, true]);
    }

    #[test]
    fn a_header_has_the_short_date_with_the_full_one_on_hover_and_the_recipients_joined() {
        let m = message("1", "Elif", "Merhaba", true, 1, &["Deniz", "Burak", "Mert", "Can", "Ayşe", "Emre"]);
        let html = thread_html(std::slice::from_ref(&m), false, &now());
        let received = m.received.unwrap();
        let expected = format!(
            "title=\"{}\">{}</span>",
            encode(&crate::format::mail_format::long_date(Some(&received), &now().timezone())),
            crate::format::mail_format::header_date(Some(&received), &now())
        );
        assert!(html.contains(&expected), "{html}");
        assert!(html.contains("Kime: Deniz, Burak, Mert ve 3 kişi daha"));
    }

    #[test]
    fn conversation_headers_have_no_fixed_text_colors() {
        let html = thread_html(&[message("1", "Elif", "Selam", true, 0, &[])], false, &now());
        // Fixed dark grays disappeared on a dark background; only the sender's initials have colors of their own.
        let initials = Regex::new(r#"<span aria-hidden="true"[^>]*>E</span>"#).unwrap().find(&html).expect("initials");
        let rest = format!("{}{}", &html[..initials.start()], &html[initials.end()..]);
        assert!(!rest.contains("color:#"));
    }

    #[test]
    fn header_values_are_encoded() {
        let mut m = message("1", "<b>Elif</b>", "x", true, 0, &[]);
        m.preview = "<i>önizleme</i>".into();
        let html = thread_html(&[m.clone(), m], false, &now());
        assert!(html.contains("&lt;b&gt;Elif&lt;/b&gt;"));
        assert!(html.contains("&lt;i&gt;önizleme&lt;/i&gt;"));
        assert!(!html.contains("<b>Elif"));
    }

    #[test]
    fn links_open_through_the_frame_whatever_their_target() {
        let html = prepare(
            r#"<a href="https://a.example" target="_blank">a</a><A HREF='https://b.example' TARGET='_top' class=x>b</A><area target=x href="https://c.example"><p>target="_blank"</p>"#,
            &options(),
        );
        assert!(!Regex::new(r"(?i)<(a|area)\b[^>]*\btarget").unwrap().is_match(&html), "{html}");
        assert!(html.contains(r#"<a href="https://a.example">a</a>"#), "{html}");
        assert!(html.contains("class=x"), "{html}");
        // Text that only looks like the attribute stays.
        assert!(html.contains(r#"<p>target="_blank"</p>"#), "{html}");
    }
}
