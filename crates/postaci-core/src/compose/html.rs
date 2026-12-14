//! The HTML of a message being written (C# `MailFormat`'s compose half, `UserPreferences.GetSignatureHtml`): the
//! font it goes out in, the signature, pictures in the text, links typed in the editor.

use crate::message_html::encode;
use crate::preferences::UserPreferences;
use crate::strings::S;
use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use postaci_ews::model::OutgoingAttachment;
use regex::Regex;
use std::sync::LazyLock;

/// The compose font when Settings names none (what Windows' Postacı writes in; recipients mostly read on Windows).
pub const DEFAULT_COMPOSE_FONT: &str = "Segoe UI";

/// Pictures larger than this go as attachments: in the text they would make the message too big to edit and send.
pub const MAX_INLINE_PICTURE_BYTES: u64 = 10 * 1024 * 1024;

/// How much of a draft's pictures is loaded into the editor; the rest stay `cid:` references (intact when sent).
pub const MAX_LOADED_IMAGE_BYTES: u64 = 15 * 1024 * 1024;

/// The editor's text colors. Message content, not the app's look: these go to the recipients as written, so they
/// are the only color values outside the palette.
pub const TEXT_COLORS: [(S, &str); 6] = [
    (S::Editor_Black, "#000000"),
    (S::Editor_Red, "#C00000"),
    (S::Editor_Blue, "#0563C1"),
    (S::Editor_Green, "#00B050"),
    (S::Editor_Orange, "#ED7D31"),
    (S::Editor_Gray, "#7F7F7F"),
];

/// The editor's text sizes: `execCommand("fontSize")` values.
pub const TEXT_SIZES: [(S, &str); 4] =
    [(S::Editor_SizeSmall, "2"), (S::Editor_SizeNormal, "3"), (S::Editor_SizeLarge, "5"), (S::Editor_SizeHuge, "6")];

/// A picture written into the editor (a data: URI) and the inline attachment it goes out as.
#[derive(Debug, Clone, PartialEq)]
pub struct NewPicture {
    pub data_uri: String,
    pub attachment: OutgoingAttachment,
}

/// What the user typed as HTML (a legacy plain signature), in the compose font of Windows' Postacı.
pub fn plain_text_to_html(text: &str) -> String {
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    let lines: Vec<String> = text.split('\n').map(|l| encode(l).replace("  ", " &nbsp;")).collect();
    format!("<div style=\"font-family:'Segoe UI',Calibri,Arial,sans-serif;font-size:11pt\">{}</div>", lines.join("<br>"))
}

/// A CSS font-family list: the chosen font first, then common fallbacks. Font names come from the user and the
/// system; they cannot break out of the CSS string.
pub fn font_stack(family: &str, fallback: &str) -> String {
    let first = if family.trim().is_empty() { fallback } else { family.trim() };
    let first: String = first.chars().filter(|c| !matches!(c, '\'' | '"' | '\\' | ';' | '{' | '}' | '<' | '>')).collect();
    format!("'{first}','Segoe UI',Calibri,Arial,sans-serif")
}

/// The editor's HTML wrapped so recipients see the sender's font and size.
pub fn wrap_composed_html(inner: &str, family: &str, size_pt: u32) -> String {
    format!("<div style=\"font-family:{};font-size:{size_pt}pt\">{inner}</div>", font_stack(family, DEFAULT_COMPOSE_FONT))
}

/// What is inside `<head>` (the original message's styles), without scripts; none when there is no head.
pub fn extract_head(html: &str) -> Option<String> {
    HEAD_CONTENT.captures(html).map(|c| SCRIPT_BLOCK.replace_all(c.get(1).unwrap().as_str(), "").into_owned())
}

/// `cid:<content_id>` (with or without its angle brackets, any case) replaced by `replacement`, taken literally.
pub fn replace_content_id(html: &str, content_id: &str, replacement: &str) -> String {
    let id = content_id.trim_matches(|c| c == '<' || c == '>');
    let re = Regex::new(&format!("(?i)cid:{}", regex::escape(id))).unwrap();
    re.replace_all(html, regex::NoExpand(replacement)).into_owned()
}

/// Pictures pasted or inserted in the editor are data: URIs, which Outlook and many other mail programs do not
/// show. Each one becomes an inline attachment and its `src` a `cid:` reference to it; the attachments are added to
/// `pictures` with the data: URI they replace. Base64 that does not decode is left as it is.
pub fn extract_inline_images(html: &str, pictures: &mut Vec<NewPicture>) -> String {
    DATA_IMAGE
        .replace_all(html, |c: &regex::Captures| {
            let (quote, uri, kind, data) = match c.name("u1") {
                Some(u) => ('"', u.as_str(), &c["t1"], &c["d1"]),
                None => ('\'', &c["u2"], &c["t2"], &c["d2"]),
            };
            let data: String = data.chars().filter(|ch| !ch.is_whitespace()).collect();
            let Ok(content) = STANDARD.decode(data) else { return c[0].to_owned() };
            let kind = kind.to_lowercase();
            let extension = match kind.as_str() {
                "image/jpeg" => "jpg".to_owned(),
                "image/svg+xml" => "svg".to_owned(),
                other => other["image/".len()..].to_owned(),
            };
            let content_id = format!("{}@postaci", unique_id());
            pictures.push(NewPicture {
                data_uri: uri.to_owned(),
                attachment: OutgoingAttachment {
                    name: format!("image{:03}.{extension}", pictures.len() + 1),
                    content_type: kind,
                    content,
                    content_id: Some(content_id.clone()),
                },
            });
            format!("{}{quote}cid:{content_id}{quote}", &c["prefix"])
        })
        .into_owned()
}

/// 32 hex digits no other picture of this run has (as C#'s `Guid.ToString("N")`): random from the standard
/// library's per-process seeded hasher, with a counter.
fn unique_id() -> String {
    use std::hash::{BuildHasher, Hasher};
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNT: AtomicU64 = AtomicU64::new(0);
    let mut h = std::collections::hash_map::RandomState::new().build_hasher();
    h.write_u64(COUNT.fetch_add(1, Ordering::Relaxed));
    let a = h.finish();
    h.write_u64(a);
    format!("{a:016x}{:016x}", h.finish())
}

/// The content type of a file by its extension (C# `GuessContentType`).
pub fn guess_content_type(file_name: &str) -> &'static str {
    let extension = file_name.rsplit_once('.').map(|(_, e)| e.to_lowercase()).unwrap_or_default();
    match extension.as_str() {
        "pdf" => "application/pdf",
        "txt" | "log" => "text/plain",
        "csv" => "text/csv",
        "htm" | "html" => "text/html",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "bmp" => "image/bmp",
        "webp" => "image/webp",
        "zip" => "application/zip",
        "docx" => "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        "xlsx" => "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        "pptx" => "application/vnd.openxmlformats-officedocument.presentationml.presentation",
        "doc" => "application/msword",
        "xls" => "application/vnd.ms-excel",
        "eml" => "message/rfc822",
        _ => "application/octet-stream",
    }
}

/// A picture as the editor shows it.
pub fn data_uri(content_type: &str, bytes: &[u8]) -> String {
    format!("data:{content_type};base64,{}", STANDARD.encode(bytes))
}

/// The signature for a new message: the HTML one, else an earlier version's plain one as HTML, else none.
pub fn signature_html(p: &UserPreferences) -> String {
    if !p.signature_html.trim().is_empty() {
        p.signature_html.clone()
    } else if !p.signature.trim().is_empty() {
        plain_text_to_html(p.signature.trim_end())
    } else {
        String::new()
    }
}

/// A link typed in the editor's link box: an address without a scheme gets `mailto:` (with `@`) or `https://`; only
/// web and mail links are accepted.
pub fn link_target(typed: &str) -> Option<String> {
    let typed = typed.trim();
    if typed.is_empty() {
        return None;
    }
    let full = if typed.contains("://") || typed.to_lowercase().starts_with("mailto:") {
        typed.to_owned()
    } else if typed.contains('@') {
        format!("mailto:{typed}")
    } else {
        format!("https://{typed}")
    };
    let url = url::Url::parse(&full).ok()?;
    matches!(url.scheme(), "http" | "https" | "mailto").then(|| url.to_string())
}

macro_rules! pattern {
    ($name:ident, $re:expr) => {
        static $name: LazyLock<Regex> = LazyLock::new(|| Regex::new($re).unwrap());
    };
}

pattern!(HEAD_CONTENT, r"(?is)<head[^>]*>(.*?)</head>");
pattern!(SCRIPT_BLOCK, r"(?is)<script\b.*?</script\s*>");
pattern!(
    DATA_IMAGE,
    r#"(?i)(?P<prefix>\bsrc\s*=\s*)(?:"(?P<u1>data:(?P<t1>image/[a-z0-9.+-]+);base64,(?P<d1>[a-z0-9+/=\s]+))"|'(?P<u2>data:(?P<t2>image/[a-z0-9.+-]+);base64,(?P<d2>[a-z0-9+/=\s]+))')"#
);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::message_html::extract_body_html;

    #[test]
    fn pasted_pictures_become_inline_attachments() {
        let mut pictures = Vec::new();
        let html = extract_inline_images(
            r#"<p>Bak</p><img src="data:image/png;base64,AAEC" alt=""><img src='https://example.com/a.png'><img src="data:image/jpeg;base64,AwQ=">"#,
            &mut pictures,
        );
        assert_eq!(pictures.len(), 2);
        let png = &pictures[0];
        assert_eq!(png.data_uri, "data:image/png;base64,AAEC");
        assert_eq!((png.attachment.name.as_str(), png.attachment.content_type.as_str()), ("image001.png", "image/png"));
        assert_eq!(png.attachment.content, [0, 1, 2]);
        assert_eq!(pictures[1].attachment.name, "image002.jpg");
        let (a, b) = (png.attachment.content_id.clone().unwrap(), pictures[1].attachment.content_id.clone().unwrap());
        assert!(a.ends_with("@postaci") && a != b);
        assert_eq!(
            html,
            format!(r#"<p>Bak</p><img src="cid:{a}" alt=""><img src='https://example.com/a.png'><img src="cid:{b}">"#)
        );
    }

    #[test]
    fn invalid_base64_stays_as_it_is() {
        let mut pictures = Vec::new();
        let html = r#"<img src="data:image/png;base64,@@@">"#;
        assert_eq!(extract_inline_images(html, &mut pictures), html);
        assert!(pictures.is_empty());
    }

    #[test]
    fn a_legacy_plain_signature_becomes_html() {
        let p = UserPreferences { signature: "Ali <Satış>\nKuzey  Lojistik\n".into(), ..UserPreferences::default() };
        let html = signature_html(&p);
        assert!(html.contains("Ali &lt;Satış&gt;<br>Kuzey &nbsp;Lojistik"), "{html}");
        assert!(!html.ends_with("<br></div>"), "trailing new lines go");
    }

    #[test]
    fn the_html_signature_wins() {
        let p = UserPreferences { signature: "eski".into(), signature_html: "<p>Yeni</p>".into(), ..UserPreferences::default() };
        assert_eq!(signature_html(&p), "<p>Yeni</p>");
        assert_eq!(signature_html(&UserPreferences { signature: "  ".into(), ..UserPreferences::default() }), "");
    }

    #[test]
    fn font_names_cannot_break_out_of_css() {
        let stack = font_stack("a';}<x>\"\\", "Segoe UI");
        assert_eq!(stack, "'ax','Segoe UI',Calibri,Arial,sans-serif");
        assert_eq!(font_stack("  ", "Segoe UI"), "'Segoe UI','Segoe UI',Calibri,Arial,sans-serif");
        assert_eq!(
            wrap_composed_html("<p>x</p>", "", 11),
            "<div style=\"font-family:'Segoe UI','Segoe UI',Calibri,Arial,sans-serif;font-size:11pt\"><p>x</p></div>"
        );
    }

    #[test]
    fn extract_head_keeps_styles_and_drops_scripts() {
        let html = "<html><head><style>p{margin:0}</style><script>x()</script></head><body>b</body></html>";
        assert_eq!(extract_head(html).as_deref(), Some("<style>p{margin:0}</style>"));
        assert_eq!(extract_head("<p>no head</p>"), None);
    }

    #[test]
    fn editor_html_never_carries_scripts() {
        let original = "<html><head><script>a()</script><style>s</style></head><body><p>x</p><SCRIPT type=x>b()</SCRIPT ></body></html>";
        assert!(!extract_body_html(original).to_lowercase().contains("<script"));
        assert!(!extract_head(original).unwrap().to_lowercase().contains("<script"));
    }

    #[test]
    fn content_ids_are_replaced_whatever_their_brackets_and_case() {
        let html = r#"<img src="cid:Logo@1"><img src="CID:logo@1">"#;
        assert_eq!(replace_content_id(html, "<logo@1>", "data:x$1"), r#"<img src="data:x$1"><img src="data:x$1">"#);
    }

    #[test]
    fn typed_links_get_a_scheme() {
        assert_eq!(link_target("ornek.com").as_deref(), Some("https://ornek.com/"));
        assert_eq!(link_target(" https://ornek.com/a?b=1 ").as_deref(), Some("https://ornek.com/a?b=1"));
        assert_eq!(link_target("ali@x.com").as_deref(), Some("mailto:ali@x.com"));
        assert_eq!(link_target("javascript:alert(1)"), None);
        assert_eq!(link_target("ftp://x"), None);
        assert_eq!(link_target(""), None);
    }

    #[test]
    fn content_types_by_extension() {
        assert_eq!(guess_content_type("a.pdf"), "application/pdf");
        assert_eq!(guess_content_type("rapor.docx"), "application/vnd.openxmlformats-officedocument.wordprocessingml.document");
        assert_eq!(guess_content_type("FOTO.JPG"), "image/jpeg");
        assert_eq!(guess_content_type("x.bin"), "application/octet-stream");
        assert_eq!(guess_content_type("noext"), "application/octet-stream");
        assert_eq!(data_uri("image/png", &[0, 1, 2]), "data:image/png;base64,AAEC");
    }
}
