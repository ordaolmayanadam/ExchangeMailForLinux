//! Betiksiz ileti gövdesi: CSP, cid: yeniden yazımı, korumalı iframe.

use dioxus::prelude::*;

/// Gövdeye konan içerik güvenlik politikası (uzak resimler kapalıyken).
pub const BODY_CSP: &str = "default-src 'none'; script-src 'none'; object-src 'none'; frame-src 'none'; form-action 'none'; style-src 'unsafe-inline'; font-src data:; img-src postaci: data:";

/// Gövdeyi iframe'e konacak hâle getirir: `cid:` adreslerini `postaci://cid/` protokolüne çevirir,
/// `<head>`'e CSP meta etiketini ve bağlantıların çerçevenin kendisinde açılması için `<base>` ekler.
pub fn wrap_body(html: &str, allow_remote: bool) -> String {
    let mut csp = BODY_CSP.to_string();
    if allow_remote {
        csp.push_str(" https:");
    }
    let body = html
        .replace("src=\"cid:", "src=\"postaci://cid/")
        .replace("src='cid:", "src='postaci://cid/");
    let head = format!(r#"<meta http-equiv="Content-Security-Policy" content="{csp}"><base target="_self">"#);
    let lower = body.to_ascii_lowercase();
    match lower.find("<head>") {
        Some(i) => format!("{}{}{}", &body[..i + 6], head, &body[i + 6..]),
        None => format!("<head>{head}</head>{body}"),
    }
}

/// Gömülü test resmi (`postaci://cid/<id>` her kimlik için bunu döndürür).
pub const TEST_IMAGE_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="64" height="64" viewBox="0 0 64 64"><rect width="64" height="64" rx="14" fill="#2f6bff"/><path d="M14 22h36v22H14z" fill="none" stroke="#fff" stroke-width="4" stroke-linejoin="round"/><path d="m14 22 18 13 18-13" fill="none" stroke="#fff" stroke-width="4" stroke-linejoin="round"/></svg>"##;

/// Korumalı iframe: betik yok, aynı köken yok; açılır pencereler yalnızca bağlantı denemesi için açık.
#[component]
pub fn MessageBody(html: String) -> Element {
    let doc = wrap_body(&html, false);
    rsx! {
        iframe {
            class: "body-frame",
            "sandbox": "allow-popups allow-popups-to-escape-sandbox",
            srcdoc: "{doc}",
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn csp_blocks_scripts_and_remote_by_default() {
        let h = wrap_body("<p>x</p>", false);
        assert!(h.contains("script-src 'none'"));
        assert!(h.contains("img-src postaci: data:"));
        assert!(!h.contains("img-src postaci: data: https:"));
    }

    #[test]
    fn csp_allows_remote_images_when_asked() {
        assert!(wrap_body("<p>x</p>", true).contains("img-src postaci: data: https:"));
    }

    #[test]
    fn cid_links_rewritten_to_protocol() {
        assert!(wrap_body(r#"<img src="cid:logo">"#, false).contains(r#"src="postaci://cid/logo""#));
    }
}
