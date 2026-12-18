//! The writing area (C# `HtmlEditor`, design 5.4): a `contenteditable` document in a frame of its own. The only
//! script that runs there is the editor's own (`assets/editor-frame.js`), allowed by a nonce: the text's `<script>`,
//! `on*` attributes and `javascript:` links stay dead. The frame's origin is opaque, so even that script cannot reach
//! the page. The page drives it through one long-lived `eval` (the bridge, `assets/editor.js`) and `postMessage`:
//! commands go in as [`EditorCommand`], what happens in the frame comes back as [`EditorEvent`].
//!
//! Why not a frame with no script at all, driven from the page: WebKitGTK runs no event listener in such a document,
//! not even one the page adds, so typing, pasting and shortcuts would go unnoticed (`examples/editor_probe.rs`).

use crate::bind::use_model;
use crate::compose::dialogs::LinkDialog;
use crate::icons::Icon;
use crate::pages::Shared;
use crate::theme::{is_dark, SystemDark};
use base64::Engine;
use dioxus::prelude::*;
use postaci_core::compose::emoji;
use postaci_core::compose::html::{data_uri, font_stack, guess_content_type, link_target, DEFAULT_COMPOSE_FONT, TEXT_COLORS, TEXT_SIZES};
use postaci_core::session::MailSession;
use postaci_core::compose::view_model::{ComposeViewModel, Picture};
use postaci_core::diagnostics;
use postaci_core::strings::{language, text, Lang, S};
use crate::theme::use_message_background;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;
use tokio::sync::mpsc::{unbounded_channel, UnboundedSender};
use tokio::sync::oneshot;

/// How long the frame has to answer for its text; a frame that stopped answering must not hold a send or the window.
const ANSWER_WAIT: Duration = Duration::from_secs(5);

/// The emoji box's columns (C# `EmojiFlyoutStyle`).
const EMOJI_COLUMNS: usize = 8;

/// The pictures the image button offers.
const PICTURE_TYPES: [&str; 6] = ["png", "jpg", "jpeg", "gif", "bmp", "webp"];

/// The writing area as the window drives it: commands wait until the frame is ready and go in order; the text is
/// asked from the frame (C# `HtmlEditor.GetHtmlAsync`). Clones drive the same editor.
#[derive(Clone, Default)]
pub struct EditorHandle(Arc<Mutex<Bridge>>);

#[derive(Default)]
struct Bridge {
    commands: Option<UnboundedSender<EditorCommand>>,
    ready: bool,
    queued: Vec<EditorCommand>,
    waiting: VecDeque<oneshot::Sender<String>>,
    /// The text as last set or read: the answer while there is no frame to ask.
    last: String,
}

impl PartialEq for EditorHandle {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl EditorHandle {
    pub fn new() -> Self {
        Self::default()
    }

    fn bridge(&self) -> MutexGuard<'_, Bridge> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The bridge to a new frame: commands wait until it says it is ready.
    pub fn connect(&self, commands: UnboundedSender<EditorCommand>) {
        let mut b = self.bridge();
        b.commands = Some(commands);
        b.ready = false;
    }

    /// The frame is gone: what it was asked is answered with the last text known.
    pub fn disconnect(&self) {
        let mut b = self.bridge();
        b.commands = None;
        b.ready = false;
        let last = b.last.clone();
        for waiting in std::mem::take(&mut b.waiting) {
            let _ = waiting.send(last.clone());
        }
    }

    /// What the frame reported, as far as the handle is concerned.
    pub fn received(&self, event: &EditorEvent) {
        let mut b = self.bridge();
        match event {
            EditorEvent::Ready => {
                b.ready = true;
                let queued = std::mem::take(&mut b.queued);
                if let Some(commands) = &b.commands {
                    queued.into_iter().for_each(|c| drop(commands.send(c)));
                }
            }
            EditorEvent::Html { html } => {
                b.last = html.clone();
                // Askers that gave up (timed out) are skipped.
                while let Some(waiting) = b.waiting.pop_front() {
                    if waiting.send(html.clone()).is_ok() {
                        break;
                    }
                }
            }
            _ => {}
        }
    }

    fn send(&self, command: EditorCommand) {
        let mut b = self.bridge();
        match (&b.commands, b.ready) {
            (Some(commands), true) => drop(commands.send(command)),
            _ => b.queued.push(command),
        }
    }

    /// `document.execCommand(name, false, value)`.
    pub fn exec(&self, name: &str, value: Option<&str>) {
        self.send(EditorCommand::Exec { name: name.to_owned(), value: value.map(str::to_owned) });
    }

    pub fn set_html(&self, html: &str) {
        self.bridge().last = html.to_owned();
        self.send(EditorCommand::SetHtml { html: html.to_owned() });
    }

    pub fn focus_start(&self) {
        self.send(EditorCommand::FocusStart);
    }

    pub fn set_editable(&self, on: bool) {
        self.send(EditorCommand::SetEditable { on });
    }

    pub fn insert_image(&self, data_uri: &str) {
        self.send(EditorCommand::InsertImage { src: data_uri.to_owned() });
    }

    pub fn insert_text(&self, text: &str) {
        self.send(EditorCommand::InsertText { text: text.to_owned() });
    }

    pub fn insert_link(&self, href: &str) {
        self.send(EditorCommand::InsertLink { href: href.to_owned() });
    }

    /// The text as written; while the frame is not there (yet), what it was given.
    pub async fn get_html(&self) -> String {
        let answer = {
            let mut b = self.bridge();
            let Some(commands) = b.commands.clone().filter(|_| b.ready) else { return b.last.clone() };
            let (tx, rx) = oneshot::channel();
            b.waiting.push_back(tx);
            let _ = commands.send(EditorCommand::GetHtml);
            rx
        };
        match tokio::time::timeout(ANSWER_WAIT, answer).await {
            Ok(Ok(html)) => html,
            _ => {
                diagnostics::log("Editor", "no answer");
                self.bridge().last.clone()
            }
        }
    }
}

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
    /// Whether the text takes typing: not while the quoted original is on its way (it would replace what is typed).
    SetEditable { on: bool },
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
pub fn document(lang: &str, dark: bool, dark_background: &str, font_stack: &str, font_size_pt: u32, placeholder: Option<&str>) -> String {
    document_with_nonce(&new_nonce(), lang, dark, dark_background, font_stack, font_size_pt, placeholder)
}

fn document_with_nonce(nonce: &str, lang: &str, dark: bool, dark_background: &str, font_stack: &str, font_size_pt: u32, placeholder: Option<&str>) -> String {
    let lang = attr(lang);
    let csp = csp(nonce);
    let scheme = if dark { format!("color-scheme:dark;background:{}", css_value(dark_background)) } else { "color-scheme:light;background:Canvas".to_owned() };
    format!(
        "<!DOCTYPE html><html lang=\"{lang}\" style=\"{scheme}\"><head><meta charset=\"utf-8\">\
         <meta http-equiv=\"Content-Security-Policy\" content=\"{csp}\">\
         <style>html,body{{height:100%;margin:0}}\
         body{{box-sizing:border-box;padding:12px 14px;outline:none;overflow-wrap:break-word;font-family:{font};font-size:{font_size_pt}pt}}\
         p{{margin:0}}img{{max-width:100%}}a{{color:LinkText}}\
         blockquote{{margin:0 0 0 .8ex;border-left:2px solid GrayText;padding-left:1ex}}\
         body:empty::before{{content:attr(data-placeholder);color:GrayText;pointer-events:none}}</style>\
         <script nonce=\"{nonce}\">{FRAME_JS}</script></head>\
         <body contenteditable=\"true\" spellcheck=\"true\" lang=\"{lang}\"{placeholder}></body></html>",
        font = attr(font_stack),
        placeholder = placeholder.map(|p| format!(" data-placeholder=\"{}\"", attr(p))).unwrap_or_default(),
    )
}

/// What the writing area serves: a message (its pictures attach when too large, a failed read is told in its error
/// bar) or the signature (C# settings page: pictures stay in the text, as the signature has no attachments).
#[derive(Clone)]
pub struct EditorHost {
    session: Arc<MailSession>,
    compose: Option<Shared<ComposeViewModel>>,
    placeholder: Option<String>,
}

impl PartialEq for EditorHost {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.session, &other.session) && self.compose == other.compose && self.placeholder == other.placeholder
    }
}

impl EditorHost {
    pub fn compose(compose: Shared<ComposeViewModel>) -> EditorHost {
        EditorHost { session: compose.0.session().clone(), compose: Some(compose), placeholder: None }
    }

    pub fn signature(session: Arc<MailSession>, placeholder: String) -> EditorHost {
        EditorHost { session, compose: None, placeholder: Some(placeholder) }
    }

    pub fn session(&self) -> &Arc<MailSession> {
        &self.session
    }

    /// The grey text in the empty area.
    pub fn placeholder(&self) -> Option<&str> {
        self.placeholder.as_deref()
    }

    /// The picture as a data: URI to put in the text; none when the message attached it instead.
    pub fn picture(&self, file_name: &str, content: Vec<u8>) -> Option<String> {
        match &self.compose {
            Some(compose) => match compose.0.picture(file_name, content) {
                Picture::Inline(uri) => Some(uri),
                Picture::Attached => None,
            },
            None => Some(data_uri(guess_content_type(file_name), &content)),
        }
    }

    /// A picture file from the desktop's picker; one that cannot be read is told in the message's error bar (the
    /// signature's is only logged).
    async fn picture_from_file(&self, path: &std::path::Path) -> Option<String> {
        if let Some(compose) = &self.compose {
            return match compose.0.picture_from_file(path).await? {
                Picture::Inline(uri) => Some(uri),
                Picture::Attached => None,
            };
        }
        let owned = path.to_owned();
        match tokio::task::spawn_blocking(move || std::fs::read(owned)).await {
            Ok(Ok(content)) => self.picture(&path.to_string_lossy(), content),
            Ok(Err(e)) => {
                diagnostics::log("Signature picture", &format!("{:?}", e.kind()));
                None
            }
            Err(_) => None,
        }
    }
}

/// The menus of the toolbar.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Menu {
    Color,
    Size,
    Emoji,
}

/// The writing area with its toolbar, one framed card (C# `HtmlEditor`): Bold, Italic, Underline, Color ▾, Size ▾ |
/// bulleted and numbered lists, Link, Picture, Emoji | Clear formatting. Pasted pictures go in as the image button's
/// do: into the text, or attached when too large.
#[component]
pub fn Editor(handle: EditorHandle, host: EditorHost, on_event: EventHandler<EditorEvent>) -> Element {
    let session = host.session().clone();
    let prefs = use_model(&session.preferences);
    let system_dark = try_use_context::<SystemDark>().map(|d| (d.0)()).unwrap_or(false);
    let background = use_message_background(&session.color_sets);
    // Made once: a new document would load the frame again, empty.
    let srcdoc = use_hook(|| {
        let dark = is_dark(prefs.theme, system_dark) && prefs.dark_message_bodies;
        let lang = if language() == Lang::Tr { "tr" } else { "en" };
        document(lang, dark, &background, &font_stack(&prefs.compose_font_family, DEFAULT_COMPOSE_FONT), prefs.compose_font_size, host.placeholder())
    });

    let (h, c) = (handle.clone(), host.clone());
    use_hook(move || {
        let bridge = dioxus::document::eval(BRIDGE_JS);
        let (commands, mut outgoing) = unbounded_channel::<EditorCommand>();
        h.connect(commands);
        spawn(async move {
            while let Some(command) = outgoing.recv().await {
                if bridge.send(command).is_err() {
                    break;
                }
            }
        });
        let mut incoming = bridge;
        spawn(async move {
            while let Ok(event) = incoming.recv::<EditorEvent>().await {
                h.received(&event);
                if let EditorEvent::PasteImage { data_uri, .. } = &event {
                    paste_picture(&c, &h, data_uri);
                }
                on_event.call(event);
            }
            h.disconnect();
        });
    });
    let gone = handle.clone();
    use_drop(move || gone.disconnect());

    let mut menu = use_signal(|| Option::<Menu>::None);
    let mut link_open = use_signal(|| false);
    let mut toggle = move |m: Menu| {
        let open = *menu.peek() == Some(m);
        menu.set(if open { None } else { Some(m) });
    };
    let exec = {
        let handle = handle.clone();
        move |name: &'static str| {
            let handle = handle.clone();
            move |_| handle.exec(name, None)
        }
    };
    let (h_color, h_size, h_link, h_emoji) = (handle.clone(), handle.clone(), handle.clone(), handle.clone());
    let (h_image, c_image) = (handle.clone(), host.clone());
    let recent = prefs.recent_emojis.clone();

    rsx! {
        div { class: "editor",
            div { class: "editor-bar", role: "toolbar",
                Tool { icon: "bold", label: text(S::Editor_Bold), onclick: exec("bold") }
                Tool { icon: "italic", label: text(S::Editor_Italic), onclick: exec("italic") }
                Tool { icon: "underline", label: text(S::Editor_Underline), onclick: exec("underline") }
                div { class: "anchor",
                    Tool { icon: "palette", label: text(S::Editor_TextColor), caret: true, expanded: menu() == Some(Menu::Color),
                        onclick: move |_| toggle(Menu::Color) }
                    if menu() == Some(Menu::Color) {
                        div { class: "menu-scrim", onclick: move |_| menu.set(None) }
                        div { class: "menu below", role: "menu",
                            for (name, color) in TEXT_COLORS {
                                button { role: "menuitem", key: "{color}",
                                    onclick: {
                                        let handle = h_color.clone();
                                        move |_| { menu.set(None); handle.exec("foreColor", Some(color)); }
                                    },
                                    span { class: "swatch", style: "background:{color}" }
                                    {text(name)}
                                }
                            }
                        }
                    }
                }
                div { class: "anchor",
                    Tool { icon: "a-large-small", label: text(S::Editor_TextSize), caret: true, expanded: menu() == Some(Menu::Size),
                        onclick: move |_| toggle(Menu::Size) }
                    if menu() == Some(Menu::Size) {
                        div { class: "menu-scrim", onclick: move |_| menu.set(None) }
                        div { class: "menu below", role: "menu",
                            for (name, size) in TEXT_SIZES {
                                button { role: "menuitem", key: "{size}",
                                    onclick: {
                                        let handle = h_size.clone();
                                        move |_| { menu.set(None); handle.exec("fontSize", Some(size)); }
                                    },
                                    {text(name)}
                                }
                            }
                        }
                    }
                }
                div { class: "bar-sep" }
                Tool { icon: "list", label: text(S::Editor_BulletList), onclick: exec("insertUnorderedList") }
                button { class: "tool tool-text", title: text(S::Editor_NumberedList), "aria-label": text(S::Editor_NumberedList),
                    onmousedown: move |e: MouseEvent| e.prevent_default(),
                    onclick: exec("insertOrderedList"), "1." }
                Tool { icon: "link", label: text(S::Editor_InsertLink), onclick: move |_| link_open.set(true) }
                Tool { icon: "image", label: text(S::Editor_InsertImage),
                    onclick: move |_| {
                        let (handle, compose) = (h_image.clone(), c_image.clone());
                        spawn(async move {
                            let picked = rfd::AsyncFileDialog::new().add_filter(text(S::Editor_InsertImage), &PICTURE_TYPES).pick_file().await;
                            let Some(file) = picked else { return };
                            // rfd's FileHandle::read panics on an I/O error; this says it in the error bar instead.
                            if let Some(data_uri) = compose.picture_from_file(file.path()).await {
                                handle.insert_image(&data_uri);
                            }
                        });
                    }
                }
                div { class: "anchor",
                    Tool { icon: "smile", label: text(S::Editor_Emoji), expanded: menu() == Some(Menu::Emoji), onclick: move |_| toggle(Menu::Emoji) }
                    if menu() == Some(Menu::Emoji) {
                        div { class: "menu-scrim", onclick: move |_| menu.set(None) }
                        EmojiBox { choices: emoji::ordered(&recent),
                            on_pick: {
                                let (handle, session) = (h_emoji.clone(), session.clone());
                                move |picked: Option<String>| {
                                    menu.set(None);
                                    let Some(picked) = picked else { return };
                                    handle.insert_text(&picked);
                                    session.preferences.update(|p| p.recent_emojis = emoji::picked(&p.recent_emojis, &picked));
                                }
                            }
                        }
                    }
                }
                div { class: "bar-sep" }
                Tool { icon: "remove-formatting", label: text(S::Editor_ClearFormatting), onclick: exec("removeFormat") }
            }
            iframe { id: FRAME_ID, class: "editor-frame", "sandbox": SANDBOX, "referrerpolicy": "no-referrer", "srcdoc": "{srcdoc}" }
        }
        if link_open() {
            LinkDialog {
                on_answer: move |typed: Option<String>| {
                    link_open.set(false);
                    if let Some(href) = typed.as_deref().and_then(link_target) {
                        h_link.insert_link(&href);
                    }
                }
            }
        }
    }
}

/// A toolbar button: an icon, its name as tooltip and for screen readers. Pressing it leaves the caret in the text.
#[component]
fn Tool(icon: &'static str, label: String, onclick: EventHandler<MouseEvent>, #[props(default)] caret: bool, expanded: Option<bool>) -> Element {
    rsx! {
        button { class: "tool", title: "{label}", "aria-label": "{label}",
            "aria-haspopup": if expanded.is_some() { "true" },
            "aria-expanded": expanded.map(|e| e.to_string()),
            onmousedown: move |e: MouseEvent| e.prevent_default(),
            onclick: move |e| onclick.call(e),
            Icon { name: icon, size: 16 }
            if caret { Icon { name: "chevron-down", size: 12 } }
        }
    }
}

/// The emoji box: the ones most used in work mail, the last picked first; arrows move, Enter picks, Escape closes.
#[component]
fn EmojiBox(choices: Vec<String>, on_pick: EventHandler<Option<String>>) -> Element {
    let mut active = use_signal(|| 0usize);
    let count = choices.len();
    rsx! {
        div { class: "menu below emoji-box", role: "dialog", "aria-label": text(S::Editor_Emoji),
            onkeydown: move |e: KeyboardEvent| {
                let at = *active.peek();
                let next = match e.key() {
                    Key::ArrowRight => (at + 1).min(count - 1),
                    Key::ArrowLeft => at.saturating_sub(1),
                    Key::ArrowDown => if at + EMOJI_COLUMNS < count { at + EMOJI_COLUMNS } else { at },
                    Key::ArrowUp => at.checked_sub(EMOJI_COLUMNS).unwrap_or(at),
                    Key::Escape => {
                        e.stop_propagation();
                        on_pick.call(None);
                        return;
                    }
                    _ => return,
                };
                e.prevent_default();
                active.set(next);
                dioxus::document::eval(&format!("document.getElementById('emoji-{next}')?.focus();"));
            },
            div { class: "emoji-head", {text(S::Editor_EmojiHeader)} }
            div { class: "emoji-grid", role: "grid",
                for (i, choice) in choices.into_iter().enumerate() {
                    button { id: "emoji-{i}", key: "{choice}", role: "gridcell", "aria-label": "{choice}",
                        tabindex: if i == active() { "0" } else { "-1" },
                        onmounted: move |e| async move {
                            if i == 0 {
                                let _ = e.set_focus(true).await;
                            }
                        },
                        onclick: {
                            let choice = choice.clone();
                            move |_| on_pick.call(Some(choice.clone()))
                        },
                        "{choice}"
                    }
                }
            }
        }
    }
}

/// A picture from a file: into the text, or attached when too large to edit (C# `ComposeViewModel.AddPicture`).
fn insert_picture(host: &EditorHost, handle: &EditorHandle, file_name: &str, content: Vec<u8>) {
    if let Some(data_uri) = host.picture(file_name, content) {
        handle.insert_image(&data_uri);
    }
}

/// A pasted picture (a data: URI from the frame) goes the image button's way.
fn paste_picture(compose: &EditorHost, handle: &EditorHandle, data_uri: &str) {
    let Some((head, data)) = data_uri.split_once(',') else { return };
    let Some(kind) = head.strip_prefix("data:image/").and_then(|h| h.strip_suffix(";base64")) else { return };
    let Ok(content) = base64::engine::general_purpose::STANDARD.decode(data) else { return };
    let extension: String = kind.chars().take_while(char::is_ascii_alphanumeric).collect();
    insert_picture(compose, handle, &format!("image.{extension}"), content);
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
    fn a_signature_picture_stays_in_the_text() {
        use postaci_core::compose::view_model::ComposeViewModel;
        let session = std::sync::Arc::new(crate::session::demo::session(&crate::args::Args { demo: true, ..Default::default() },
            &postaci_core::settings::SettingsStore::new(std::env::temp_dir().join("postaci-editor-host"))));
        let large = vec![0u8; postaci_core::compose::html::MAX_INLINE_PICTURE_BYTES as usize + 1];
        let signature = EditorHost::signature(session.clone(), "İmzanızı yazın".into());
        let uri = signature.picture("logo.png", large.clone()).expect("in the text, however large");
        assert!(uri.starts_with("data:image/png;base64,"));
        assert_eq!(signature.placeholder(), Some("İmzanızı yazın"));
        let compose = Shared(std::sync::Arc::new(ComposeViewModel::new(session.clone(), postaci_core::compose::view_model::ComposeTarget::New)));
        let host = EditorHost::compose(compose.clone());
        assert_eq!(host.picture("logo.png", large), None, "a message attaches it");
        assert_eq!(compose.0.state().read(|s| s.attachments.len()), 1);
        assert!(host.picture("small.png", vec![1, 2, 3]).is_some());
    }

    #[test]
    fn the_editor_frame_lets_no_foreign_script_run() {
        // An opaque origin: the frame cannot reach the page; nothing else is allowed.
        assert_eq!(SANDBOX, "allow-scripts");
        let doc = document_with_nonce("n0nce", "tr", false, "#3A3A42", "'Segoe UI'", 11, None);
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
        let doc = document_with_nonce("n", "tr", false, "", "'Segoe UI'", 11, None);
        let policy = csp("n");
        assert!(doc.contains(&format!("content=\"{policy}\"")));
        assert!(policy.starts_with("default-src 'none';"));
        assert!(policy.contains("img-src data:;"));
        assert!(!policy.contains("http") && !policy.contains('*'));
    }

    #[test]
    fn the_dark_editor_uses_the_palette_background() {
        assert!(document("tr", true, "#3A3A42", "x", 11, None).contains("color-scheme:dark;background:#3A3A42"));
        let light = document("tr", false, "#3A3A42", "x", 11, None);
        assert!(!light.contains("#3A3A42") && light.contains("color-scheme:light;background:Canvas"), "a light page of its own in the dark app");
        // A background from a color set cannot end the attribute.
        assert!(!document("tr", true, "red\"><script>", "x", 11, None).contains("<script>"));
    }

    #[test]
    fn the_compose_font_reaches_the_body() {
        let doc = document("en", false, "", "'Noto Sans','Segoe UI',sans-serif", 12, None);
        assert!(!doc.contains("data-placeholder=\""));
        let signature = document("tr", false, "", "x", 11, Some("İmza \"<b>\""));
        assert!(signature.contains(r#"data-placeholder="İmza &quot;&lt;b&gt;&quot;""#), "escaped, shown while empty");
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

    #[tokio::test]
    async fn commands_wait_for_the_editor_and_go_in_order() {
        let handle = EditorHandle::new();
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        handle.connect(tx);
        handle.set_html("<p>a</p>");
        handle.focus_start();
        assert!(rx.try_recv().is_err(), "nothing before the frame is ready");

        handle.received(&EditorEvent::Ready);
        assert_eq!(rx.try_recv().unwrap(), EditorCommand::SetHtml { html: "<p>a</p>".into() });
        assert_eq!(rx.try_recv().unwrap(), EditorCommand::FocusStart);
        handle.insert_text("🙂");
        assert_eq!(rx.try_recv().unwrap(), EditorCommand::InsertText { text: "🙂".into() });
    }

    #[tokio::test]
    async fn the_html_is_asked_from_the_frame_once_it_is_ready() {
        let handle = EditorHandle::new();
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        handle.connect(tx);
        handle.set_html("<p>ilk</p>");
        // A frame that never loaded holds what it was given.
        assert_eq!(handle.get_html().await, "<p>ilk</p>");

        handle.received(&EditorEvent::Ready);
        while rx.try_recv().is_ok() {}
        let asking = handle.clone();
        let answer = tokio::spawn(async move { asking.get_html().await });
        tokio::task::yield_now().await;
        assert_eq!(rx.try_recv().unwrap(), EditorCommand::GetHtml);
        handle.received(&EditorEvent::Html { html: "<p>yazılan</p>".into() });
        assert_eq!(answer.await.unwrap(), "<p>yazılan</p>");
    }

    #[tokio::test(start_paused = true)]
    async fn a_frame_that_stops_answering_does_not_hold_the_window() {
        let handle = EditorHandle::new();
        let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
        handle.connect(tx);
        handle.set_html("<p>son</p>");
        handle.received(&EditorEvent::Ready);
        assert_eq!(handle.get_html().await, "<p>son</p>");
    }
}
