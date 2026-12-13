//! The app's own protocol, `postaci://`, through which the message frame gets what the message carries:
//! `postaci://cid/<content id>` for a picture in the body (the body's `cid:` links, rewritten by the core's `prepare`)
//! and `postaci://att/<attachment id>` for an attachment. Both come from the open message's attachments, downloaded
//! with the core's `download_attachment` and sent with the attachment's own Content-Type. Nothing else is served, and
//! the frame cannot leave its own document.

use dioxus::desktop::wry::http::{Request, Response};
use dioxus::desktop::wry::RequestAsyncResponder;
use postaci_core::mail::items::AttachmentViewModel;
use postaci_core::mail::main::MainViewModel;
use postaci_ews::model::AttachmentInfo;
use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};

/// What a `postaci://` address names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Resource {
    /// A picture of the body, by its content id (without the angle brackets).
    ContentId(String),
    /// An attachment, by its id.
    Attachment(String),
}

/// The resource an address names, or none for any other address: only `postaci://cid/<id>` and
/// `postaci://att/<id>`, the id one escaped path segment, with no query or fragment.
pub fn parse(uri: &str) -> Option<Resource> {
    const SCHEME: &str = "postaci://";
    let rest = uri.get(..SCHEME.len()).filter(|s| s.eq_ignore_ascii_case(SCHEME)).map(|_| &uri[SCHEME.len()..])?;
    let (host, path) = rest.split_once('/')?;
    if path.is_empty() || path.contains(['/', '?', '#']) {
        return None;
    }
    let id = percent_decode(path).filter(|id| !id.is_empty())?;
    if host.eq_ignore_ascii_case("cid") {
        Some(Resource::ContentId(id))
    } else if host.eq_ignore_ascii_case("att") {
        Some(Resource::Attachment(id))
    } else {
        None
    }
}

/// The address of an attachment, its id escaped.
pub fn attachment_url(id: &str) -> String {
    let mut url = String::from("postaci://att/");
    for b in id.bytes() {
        if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
            url.push(b as char);
        } else {
            url.push_str(&format!("%{b:02X}"));
        }
    }
    url
}

fn percent_decode(s: &str) -> Option<String> {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let hex = s.get(i + 1..i + 3)?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

/// The attachment the address names among the open message's: by id, or by content id whatever its case and
/// angle brackets.
pub fn find<'a>(attachments: &'a [AttachmentInfo], resource: &Resource) -> Option<&'a AttachmentInfo> {
    match resource {
        Resource::Attachment(id) => attachments.iter().find(|a| &a.id == id),
        Resource::ContentId(id) if id.is_empty() => None,
        Resource::ContentId(id) => attachments.iter().find(|a| {
            a.content_id.as_deref().is_some_and(|c| c.trim_matches(['<', '>']).eq_ignore_ascii_case(id))
        }),
    }
}

/// Whether the page or the message frame may go to `uri`: only to the frame's own document. Links to the web and
/// mail addresses never get here (Dioxus opens them in the default browser and stays); anything else is refused.
pub fn allow_navigation(uri: &str) -> bool {
    uri.get(..6).is_some_and(|s| s.eq_ignore_ascii_case("about:"))
}

/// A downloaded attachment, with its own type; the frame does not guess another.
pub fn served(content_type: Option<&str>, content: Vec<u8>) -> Response<Cow<'static, [u8]>> {
    Response::builder()
        .status(200)
        .header("Content-Type", content_type.filter(|t| !t.is_empty()).unwrap_or("application/octet-stream"))
        .header("X-Content-Type-Options", "nosniff")
        .body(Cow::Owned(content))
        .expect("a response of fixed parts")
}

pub fn not_found() -> Response<Cow<'static, [u8]>> {
    Response::builder().status(404).body(Cow::Borrowed(&[][..])).expect("a response of fixed parts")
}

/// The mail page being shown, whose open message the protocol serves.
static SERVING: Mutex<Option<MainViewModel>> = Mutex::new(None);

/// Pictures already sent, by attachment id: drawing the body again (dark, zoom, "Resimleri göster") does not
/// download them again. Kept small: a few messages' worth.
static SENT: Mutex<Option<HashMap<String, Sent>>> = Mutex::new(None);
/// A picture's type and bytes.
type Sent = (Option<String>, Vec<u8>);
const SENT_KEPT: usize = 32;

/// The mail page whose open message is served (none when it is gone).
pub fn serve(mail: Option<MainViewModel>) {
    *SERVING.lock().unwrap_or_else(PoisonError::into_inner) = mail;
    *SENT.lock().unwrap_or_else(PoisonError::into_inner) = None;
}

/// The protocol's handler (registered with `with_asynchronous_custom_protocol("postaci", …)`): Dioxus calls it with
/// the runtime entered, so the download runs as a task and answers when it is done.
pub fn handle(request: Request<Vec<u8>>, responder: RequestAsyncResponder) {
    let Some(resource) = parse(&request.uri().to_string()) else { return responder.respond(not_found()) };
    let Some(mail) = SERVING.lock().unwrap_or_else(PoisonError::into_inner).clone() else {
        return responder.respond(not_found());
    };
    let attachment = mail.state().read(|s| s.current.as_ref().and_then(|c| find(&c.detail.attachments, &resource).cloned()));
    let Some(info) = attachment else { return responder.respond(not_found()) };
    if let Some((kind, bytes)) = SENT.lock().unwrap_or_else(PoisonError::into_inner).as_ref().and_then(|m| m.get(&info.id)) {
        return responder.respond(served(kind.as_deref(), bytes.clone()));
    }
    tokio::spawn(async move {
        match mail.download_attachment(&AttachmentViewModel { info: info.clone() }).await {
            Ok(content) => {
                let kind = info.content_type.clone().or(content.content_type);
                let mut sent = SENT.lock().unwrap_or_else(PoisonError::into_inner);
                let sent = sent.get_or_insert_with(HashMap::new);
                if sent.len() >= SENT_KEPT {
                    sent.clear();
                }
                sent.insert(info.id.clone(), (kind.clone(), content.content.clone()));
                responder.respond(served(kind.as_deref(), content.content));
            }
            Err(_) => responder.respond(not_found()),
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn protocol_parses_cid_and_attachment_urls() {
        assert_eq!(parse("postaci://cid/logo@01"), Some(Resource::ContentId("logo@01".into())));
        assert_eq!(parse("postaci://cid/image001.png%4001D9"), Some(Resource::ContentId("image001.png@01D9".into())));
        assert_eq!(parse("POSTACI://CID/logo@01"), Some(Resource::ContentId("logo@01".into())));
        // Attachment ids are base64: their "/", "+" and "=" travel escaped.
        let id = "AAMkAGI2/x+y=";
        assert_eq!(attachment_url(id), "postaci://att/AAMkAGI2%2Fx%2By%3D");
        assert_eq!(parse(&attachment_url(id)), Some(Resource::Attachment(id.into())));
    }

    #[test]
    fn protocol_rejects_other_hosts_and_paths() {
        for uri in [
            "postaci://evil/x",
            "postaci://cid/",
            "postaci://cid",
            "postaci://att/a/b",
            "postaci://cid/x?y=1",
            "postaci://cid/x#y",
            "postaci://cid/%zz",
            "postaci:cid/x",
            "https://cid/x",
            "file:///etc/passwd",
        ] {
            assert_eq!(parse(uri), None, "{uri}");
        }
    }

    fn info(id: &str, content_id: Option<&str>) -> AttachmentInfo {
        AttachmentInfo {
            id: id.into(),
            name: "logo.png".into(),
            content_type: Some("image/png".into()),
            content_id: content_id.map(str::to_owned),
            size: 10,
            is_inline: content_id.is_some(),
            is_item_attachment: false,
        }
    }

    #[test]
    fn protocol_finds_the_attachment_the_url_names() {
        let all = [info("a1", Some("<Logo@01>")), info("a2", None)];
        assert_eq!(find(&all, &Resource::ContentId("logo@01".into())).map(|a| a.id.as_str()), Some("a1"));
        assert_eq!(find(&all, &Resource::Attachment("a2".into())).map(|a| a.id.as_str()), Some("a2"));
        assert_eq!(find(&all, &Resource::Attachment("a3".into())), None);
        // An attachment without a content id is no picture of the body.
        assert_eq!(find(&all, &Resource::ContentId("".into())), None);
    }

    #[test]
    fn the_frame_navigates_only_to_its_own_document() {
        assert!(allow_navigation("about:srcdoc"));
        assert!(allow_navigation("about:blank"));
        for uri in ["postaci://att/a1", "file:///etc/passwd", "ftp://x/y", "javascript:alert(1)", "dioxus-other://x"] {
            assert!(!allow_navigation(uri), "{uri}");
        }
    }

    #[test]
    fn served_content_keeps_its_type_and_is_not_sniffed() {
        let response = served(Some("image/png"), vec![1, 2, 3]);
        assert_eq!(response.status(), 200);
        assert_eq!(response.headers()["Content-Type"], "image/png");
        assert_eq!(response.headers()["X-Content-Type-Options"], "nosniff");
        assert_eq!(served(None, vec![]).headers()["Content-Type"], "application/octet-stream");
        assert_eq!(not_found().status(), 404);
    }
}
