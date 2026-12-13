//! The writing area (C# `HtmlEditor`, design 5.4): a `contenteditable` document in a frame of its own. The only
//! script that runs there is the editor's own (`assets/editor-frame.js`), allowed by a nonce: the text's `<script>`,
//! `on*` attributes and `javascript:` links stay dead. The frame's origin is opaque, so even that script cannot reach
//! the page. The page drives it through one long-lived `eval` (the bridge, `assets/editor.js`) and `postMessage`:
//! commands go in as [`EditorCommand`], what happens in the frame comes back as [`EditorEvent`].
//!
//! Why not a frame with no script at all, driven from the page: WebKitGTK runs no event listener in such a document,
//! not even one the page adds, so typing, pasting and shortcuts would go unnoticed (`examples/editor_probe.rs`).

use serde::{Deserialize, Serialize};

/// The frame's id in the page.
pub const FRAME_ID: &str = "compose-editor";

/// The frame's `sandbox`: scripts (which its Content-Security-Policy narrows to the editor's own), and an opaque
/// origin: no reaching into the page, no forms, pop-ups or navigating the window.
pub const SANDBOX: &str = "allow-scripts";

/// The page side of the bridge.
pub const BRIDGE_JS: &str = include_str!("../../assets/editor.js");

/// The frame's own script.
pub const FRAME_JS: &str = include_str!("../../assets/editor-frame.js");

/// What the frame's document allows itself: pictures written into it (data:), inline styles and the script carrying
/// `nonce`; nothing remote, no frames, no other script.
pub fn csp(nonce: &str) -> String {
    format!("default-src 'none'; img-src data:; style-src 'unsafe-inline'; script-src 'nonce-{nonce}'")
}

/// A nonce no text written before can know: 128 random bits from the standard library's per-process seeded hasher.
pub fn new_nonce() -> String {
    use std::hash::{BuildHasher, Hasher};
    let half = || std::collections::hash_map::RandomState::new().build_hasher().finish();
    format!("{:016x}{:016x}", half(), half())
}

/// A command for the writing area.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum EditorCommand {
    /// `document.execCommand(name, false, value)`: bold, italic, foreColor…
    Exec { name: String, value: Option<String> },
    SetHtml { html: String },
    /// Answered by [`EditorEvent::Html`].
    GetHtml,
    /// The caret at the start of the text.
    FocusStart,
    /// A picture at the caret, as a data: URI.
    InsertImage { src: String },
    /// Text at the caret (an emoji); at the start when the text was never clicked.
    InsertText { text: String },
    /// A link to `href` (already checked): the selection becomes the link, or the address itself is inserted.
    InsertLink { href: String },
}

/// What the writing area reports.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum EditorEvent {
    /// The bridge reached the document; commands work from now on.
    Ready,
    /// The text changed by typing, pasting or a command.
    Changed,
    /// The answer to [`EditorCommand::GetHtml`].
    Html { html: String },
    /// A picture was pasted; it is not in the text until the page inserts it (or attaches it, when too large).
    PasteImage { data_uri: String, size: u64 },
    /// A window shortcut typed in the text: Ctrl+Enter, Ctrl+S.
    Key { key: String, ctrl: bool, shift: bool },
    /// Files are being dragged over the text: the page shows where to drop them.
    DragFiles,
}

/// The frame's `srcdoc`: an empty, editable body in the compose font. Dark like message bodies when `dark`, on the
/// color set's dark message background; the message's HTML carries none of this, so recipients see it as written.
pub fn document(lang: &str, dark: bool, dark_background: &str, font_stack: &str, font_size_pt: u32) -> String {
    document_with_nonce(&new_nonce(), lang, dark, dark_background, font_stack, font_size_pt)
}

fn document_with_nonce(nonce: &str, lang: &str, dark: bool, dark_background: &str, font_stack: &str, font_size_pt: u32) -> String {
    let lang = attr(lang);
    let csp = csp(nonce);
    let scheme = if dark { format!("color-scheme:dark;background:{}", css_value(dark_background)) } else { "color-scheme:light".to_owned() };
    format!(
        "<!DOCTYPE html><html lang=\"{lang}\" style=\"{scheme}\"><head><meta charset=\"utf-8\">\
         <meta http-equiv=\"Content-Security-Policy\" content=\"{csp}\">\
         <style>html,body{{height:100%;margin:0}}\
         body{{box-sizing:border-box;padding:12px 14px;outline:none;overflow-wrap:break-word;font-family:{font};font-size:{font_size_pt}pt}}\
         p{{margin:0}}img{{max-width:100%}}a{{color:LinkText}}\
         blockquote{{margin:0 0 0 .8ex;border-left:2px solid GrayText;padding-left:1ex}}</style>\
         <script nonce=\"{nonce}\">{FRAME_JS}</script></head>\
         <body contenteditable=\"true\" spellcheck=\"true\" lang=\"{lang}\"></body></html>",
        font = attr(font_stack),
    )
}

/// A value for an attribute in double quotes.
fn attr(s: &str) -> String {
    s.replace('&', "&amp;").replace('"', "&quot;").replace('<', "&lt;").replace('>', "&gt;")
}

/// A CSS value that cannot end the declaration or the attribute.
fn css_value(s: &str) -> String {
    s.chars().filter(|c| !matches!(c, ';' | '"' | '<' | '>' | '{' | '}' | '\\')).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_editor_frame_lets_no_foreign_script_run() {
        // An opaque origin: the frame cannot reach the page; nothing else is allowed.
        assert_eq!(SANDBOX, "allow-scripts");
        let doc = document_with_nonce("n0nce", "tr", false, "#3A3A42", "'Segoe UI'", 11);
        let policy = csp("n0nce");
        let script_src = policy.split(';').map(str::trim).find(|d| d.starts_with("script-src")).unwrap();
        assert_eq!(script_src, "script-src 'nonce-n0nce'", "only the editor's own script, no 'unsafe-inline' or hashes");
        assert!(!policy.contains("unsafe-eval"));
        // Exactly one script, the editor's, and it never closes its element early.
        assert_eq!(doc.matches("<script").count(), 1);
        assert!(doc.contains("<script nonce=\"n0nce\">"));
        assert!(!FRAME_JS.contains("</script"));
        // The script sits in the head: the editable body (what is sent) never holds it.
        assert!(doc.find("<script").unwrap() < doc.find("</head>").unwrap());
    }

    #[test]
    fn html_entering_the_text_loses_what_would_act_there() {
        // A <meta> refresh navigates the frame even when set as innerHTML (the probe saw it): every way in is cleaned.
        assert!(FRAME_JS.contains(r#"const INERT = "meta,base,link,script,iframe,frame,frameset,object,embed,portal";"#));
        assert!(FRAME_JS.contains("body.replaceChildren(clean(c.html))"));
        assert_eq!(FRAME_JS.matches("cleanHtml(html)").count(), 2, "pasted and dropped HTML");
        assert!(!FRAME_JS.contains("innerHTML = c."), "nothing from outside goes in raw");
    }

    #[test]
    fn every_document_has_its_own_nonce() {
        let (a, b) = (new_nonce(), new_nonce());
        assert_eq!(a.len(), 32);
        assert_ne!(a, b);
    }

    #[test]
    fn the_editor_document_blocks_remote_content() {
        let doc = document_with_nonce("n", "tr", false, "", "'Segoe UI'", 11);
        let policy = csp("n");
        assert!(doc.contains(&format!("content=\"{policy}\"")));
        assert!(policy.starts_with("default-src 'none';"));
        assert!(policy.contains("img-src data:;"));
        assert!(!policy.contains("http") && !policy.contains('*'));
    }

    #[test]
    fn the_dark_editor_uses_the_palette_background() {
        assert!(document("tr", true, "#3A3A42", "x", 11).contains("color-scheme:dark;background:#3A3A42"));
        let light = document("tr", false, "#3A3A42", "x", 11);
        assert!(!light.contains("#3A3A42") && light.contains("color-scheme:light"));
        // A background from a color set cannot end the attribute.
        assert!(!document("tr", true, "red\"><script>", "x", 11).contains("<script>"));
    }

    #[test]
    fn the_compose_font_reaches_the_body() {
        let doc = document("en", false, "", "'Noto Sans','Segoe UI',sans-serif", 12);
        assert!(doc.contains("font-family:'Noto Sans','Segoe UI',sans-serif;font-size:12pt"));
        assert!(doc.contains("<body contenteditable=\"true\" spellcheck=\"true\" lang=\"en\">"));
    }

    #[test]
    fn commands_and_events_cross_the_bridge_as_tagged_json() {
        let c = serde_json::to_value(EditorCommand::Exec { name: "bold".into(), value: None }).unwrap();
        assert_eq!(c, serde_json::json!({"cmd": "exec", "name": "bold", "value": null}));
        let e: EditorEvent = serde_json::from_value(serde_json::json!({"kind": "paste_image", "data_uri": "data:x", "size": 3})).unwrap();
        assert_eq!(e, EditorEvent::PasteImage { data_uri: "data:x".into(), size: 3 });
        let k: EditorEvent = serde_json::from_value(serde_json::json!({"kind": "key", "key": "Enter", "ctrl": true, "shift": false})).unwrap();
        assert_eq!(k, EditorEvent::Key { key: "Enter".into(), ctrl: true, shift: false });
    }
}
