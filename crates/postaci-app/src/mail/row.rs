//! One row of the message list (C# `MailPage.xaml` message template and `ShowMessageRowAsync`): the unread dot, the
//! conversation's chevron, the photo or initials, then sender, count and time; subject and icons; the preview. Each
//! row's height is known before it is drawn (it sets it), so the virtual list can place rows it has not drawn.

use crate::icons::Icon;
use crate::pages::Shared;
use base64::Engine;
use chrono::{DateTime, Local};
use dioxus::prelude::*;
use postaci_core::format::avatar::{color_index, initials};
use postaci_core::mail::items::MessageItemViewModel;
use postaci_core::mail::search::highlight_ranges;
use postaci_core::preferences::UserPreferences;
use postaci_core::session::DirectoryPhotos;
use postaci_core::strings::{text, S};
use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};

/// A day heading's height: 12 px above the 16 px line, 4 below.
pub const HEADING_H: f64 = 32.0;
/// The lines' heights at the normal text size; the second and third stand 1 px under the one above.
const SENDER_H: f64 = 20.0;
const SUBJECT_H: f64 = 19.0;
const PREVIEW_H: f64 = 18.0;
const LINE_GAP: f64 = 1.0;
const AVATAR_H: f64 = 34.0;
const PLACEHOLDER_H: f64 = 32.0;

/// How a row is drawn, from the preferences (C# `ShowMessageRowAsync`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RowLook {
    pub compact: bool,
    pub photos: bool,
    /// 1 or 2.
    pub preview_lines: u32,
    /// The interface's text size in percent.
    pub text_scale: u32,
}

impl RowLook {
    pub fn new(p: &UserPreferences) -> RowLook {
        RowLook {
            compact: p.compact_message_list,
            photos: p.show_sender_photos,
            preview_lines: p.message_preview_lines.clamp(1, 2),
            text_scale: p.ui_text_scale,
        }
    }

    /// A line's height at the text size in use: larger text needs more room, or its letters are cut; smaller keeps the
    /// normal spacing. Whole pixels, so nothing of a line left out shows under the last one.
    fn line(self, height: f64) -> f64 {
        (height * f64::from(self.text_scale.max(100)) / 100.0).round()
    }

    /// The lines' heights for the style sheet, set on the list.
    pub fn line_style(self) -> String {
        format!("--sender-line:{}px;--subject-line:{}px;--preview-line:{}px", self.line(SENDER_H), self.line(SUBJECT_H), self.line(PREVIEW_H))
    }

    fn padding(self) -> f64 {
        if self.compact { 4.0 } else { 8.0 }
    }

    /// The preview shows in the comfortable list, for a row that has one.
    pub fn shows_preview(self, item: &MessageItemViewModel) -> bool {
        !self.compact && item.has_preview()
    }

    /// A row's height with the 1 px gap under it.
    pub fn height(self, item: &MessageItemViewModel) -> f64 {
        let content = if item.is_placeholder {
            PLACEHOLDER_H
        } else {
            let preview = if self.shows_preview(item) {
                LINE_GAP + self.line(PREVIEW_H) * f64::from(self.preview_lines)
            } else if item.has_result_folder() {
                LINE_GAP + self.line(PREVIEW_H)
            } else {
                0.0
            };
            self.line(SENDER_H) + if item.show_subject() { LINE_GAP + self.line(SUBJECT_H) } else { 0.0 } + preview
        };
        let avatar = if self.photos { AVATAR_H } else { 0.0 };
        2.0 * self.padding() + content.max(avatar) + 1.0
    }
}

/// `value` with the words searched for marked (C# `SearchMarks`).
#[component]
pub fn Marked(value: String, terms: Vec<String>) -> Element {
    let ranges = highlight_ranges(&value, &terms);
    if ranges.is_empty() {
        return rsx! { "{value}" };
    }
    let mut parts: Vec<(bool, String)> = Vec::new();
    let mut at = 0;
    for (start, len) in ranges {
        if start > at {
            parts.push((false, value[at..start].to_owned()));
        }
        parts.push((true, value[start..start + len].to_owned()));
        at = start + len;
    }
    if at < value.len() {
        parts.push((false, value[at..].to_owned()));
    }
    rsx! {
        for (marked, part) in parts {
            if marked { mark { "{part}" } } else { "{part}" }
        }
    }
}

/// Photos as `data:` URLs, made once per address and session: rows come and go as the list scrolls.
static PHOTO_URLS: LazyLock<Mutex<HashMap<String, Option<String>>>> = LazyLock::new(Mutex::default);

pub(crate) fn photo_url(bytes: &[u8]) -> String {
    let kind = if bytes.starts_with(b"\x89PNG") { "png" } else { "jpeg" };
    format!("data:image/{kind};base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes))
}

/// A person's round picture: the directory photo when there is one, else the initials in their color.
#[component]
pub fn Avatar(name: String, color_key: String, address: Option<String>, photos: Option<Shared<DirectoryPhotos>>, size: u32) -> Element {
    let known = address.as_ref().and_then(|a| PHOTO_URLS.lock().unwrap_or_else(|e| e.into_inner()).get(a).cloned());
    let mut photo = use_signal(|| known.clone().flatten());
    let wanted = (address.clone(), photos.clone());
    use_effect(use_reactive!(|wanted| {
        let (Some(address), Some(photos)) = wanted else {
            photo.set(None);
            return;
        };
        if let Some(url) = PHOTO_URLS.lock().unwrap_or_else(|e| e.into_inner()).get(&address).cloned() {
            photo.set(url);
            return;
        }
        spawn(async move {
            let url = photos.get(&address).await.map(|bytes| photo_url(&bytes));
            PHOTO_URLS.lock().unwrap_or_else(|e| e.into_inner()).insert(address, url.clone());
            photo.set(url);
        });
    }));
    let color = color_index(&color_key);
    let font = size * 3 / 8;
    let style = format!(
        "width:{size}px;height:{size}px;font-size:{font}px;background:var(--avatar-fill-{color});color:var(--avatar-text-{color})"
    );
    rsx! {
        span { class: "av", style, "aria-hidden": "true",
            if let Some(url) = photo() {
                img { src: "{url}", alt: "" }
            } else {
                {initials(&name)}
            }
        }
    }
}

/// What a click on a row means for the selection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pick {
    /// This row alone.
    One,
    /// Add or take away this row (Ctrl, or the check box mode).
    Toggle,
    /// From the last row picked to this one (Shift).
    Range,
}

#[derive(Props, Clone, PartialEq)]
pub struct RowProps {
    pub item: MessageItemViewModel,
    pub top: f64,
    pub height: f64,
    pub look: RowLook,
    pub selected: bool,
    pub focused: bool,
    pub check_boxes: bool,
    pub terms: Vec<String>,
    pub now: DateTime<Local>,
    pub photos: Option<Shared<DirectoryPhotos>>,
    pub on_pick: EventHandler<(String, Pick)>,
    pub on_toggle: EventHandler<String>,
    pub on_drag: EventHandler<String>,
    /// Double-click: "Taslağı düzenle" when the open message is a draft (C# `OnMessageDoubleTapped`).
    pub on_open: EventHandler<()>,
}

#[component]
pub fn MessageRow(props: RowProps) -> Element {
    let item = &props.item;
    let key = item.key();
    let mut class = String::from("it");
    if item.is_unread() {
        class.push_str(" u");
    }
    if props.selected {
        class.push_str(" on");
    }
    if item.is_child() {
        class.push_str(" child");
    }
    if item.is_placeholder {
        class.push_str(" ph");
    }
    let pad = if props.look.compact { 4.0 } else { 8.0 };
    let style = format!(
        "top:{}px;height:{}px;padding-top:{pad}px;padding-bottom:{pad}px;padding-left:{}px",
        props.top,
        props.height - 1.0,
        12.0 + item.indent_width()
    );
    let show_preview = props.look.shows_preview(item);
    let preview_area = show_preview || item.has_result_folder();
    let preview_class = if show_preview && props.look.preview_lines > 1 { "r3 two" } else { "r3" };
    // The icons go on the second line, or by the time when the row has none (C# `PlaceRowIcons`).
    let icons_on_second = item.show_subject() || preview_area;
    let icons = rsx! {
        span { class: "ics",
            if item.is_meeting() { span { class: "mt", title: text(S::Mail_Meeting), Icon { name: "calendar-days", size: 13 } } }
            if item.is_high_importance() { span { class: "hi", title: text(S::Mail_HighImportance), Icon { name: "important", size: 13 } } }
            if item.has_attachments() { span { title: text(S::Mail_HasAttachment), Icon { name: "paperclip", size: 13 } } }
        }
    };
    let count_class = if item.unread_items() > 0 { "pill" } else { "pill q" };
    let (pick_key, toggle_key, drag_key) = (key.clone(), key.clone(), key.clone());
    let on_pick = props.on_pick;
    let on_toggle = props.on_toggle;
    let on_drag = props.on_drag;
    let on_open = props.on_open;
    let check_boxes = props.check_boxes;
    let mut ui = use_context::<super::MailUi>();
    let drag_subject = item.subject();
    if item.is_placeholder {
        return rsx! {
            div { class: "{class}", style, "aria-hidden": "true",
                span {}
                if item.has_expander_column() { span { class: "ex" } }
                if props.look.photos { span { class: "av ph-shape" } }
                span { class: "ph-lines", span { class: "ph-bar w120" } span { class: "ph-bar w200 thin" } }
            }
        };
    }
    rsx! {
        div { class: "{class}", style, role: "option", id: "row-{key}", "data-key": "{key}",
            "aria-selected": "{props.selected}", "aria-label": item.accessible_name(&props.now),
            tabindex: if props.focused { "0" } else { "-1" },
            draggable: "true",
            ondragstart: move |e: DragEvent| {
                // As on Windows, the subjects travel as text; the rows themselves go by the page's own record.
                let _ = e.data_transfer().set_data("text/plain", &drag_subject);
                on_drag.call(drag_key.clone());
            },
            ondragend: move |_| ui.dragging.write().clear(),
            onclick: move |e: MouseEvent| {
                let m = e.modifiers();
                let pick = if m.shift() { Pick::Range } else if m.ctrl() || check_boxes { Pick::Toggle } else { Pick::One };
                on_pick.call((pick_key.clone(), pick));
            },
            ondoubleclick: move |_| on_open.call(()),
            if check_boxes {
                input { r#type: "checkbox", class: "row-check", checked: props.selected, tabindex: "-1", "aria-hidden": "true" }
            } else {
                span { class: "dot-col", if item.is_unread() { span { class: "dot" } } }
            }
            if item.has_expander_column() {
                span { class: "ex",
                    if item.can_expand() {
                        button { class: if item.is_expanded { "chev open" } else { "chev" }, tabindex: "-1",
                            title: text(S::Mail_ShowConversation), "aria-label": text(S::Mail_ShowConversation),
                            "aria-expanded": "{item.is_expanded}",
                            onclick: move |e: MouseEvent| { e.stop_propagation(); on_toggle.call(toggle_key.clone()); },
                            Icon { name: "chevron-right", size: 13 }
                        }
                    }
                }
            }
            if props.look.photos {
                Avatar { name: item.avatar_name(), color_key: item.avatar_key(), address: item.photo_address().map(str::to_owned),
                    photos: props.photos.clone(), size: 32 }
            }
            span { class: "txt",
                span { class: "r1",
                    span { class: "who", Marked { value: item.sender(), terms: props.terms.clone() } }
                    if !icons_on_second { {icons.clone()} }
                    if item.has_count() { span { class: "{count_class}", {item.count_text()} } }
                    if !item.is_expanded { span { class: "tm", {item.date_text(&props.now)} } }
                }
                if item.show_subject() {
                    span { class: "r2",
                        span { class: "su", Marked { value: item.subject(), terms: props.terms.clone() } }
                        {icons.clone()}
                    }
                }
                if preview_area {
                    span { class: "{preview_class}",
                        if let Some(folder) = &item.result_folder {
                            span { class: "rf", "{folder.display_name}" }
                        }
                        if show_preview {
                            span { class: "pv", Marked { value: item.preview(), terms: props.terms.clone() } }
                        }
                        if !item.show_subject() { {icons} }
                    }
                }
            }
        }
    }
}


#[cfg(test)]
mod tests {
    use super::*;
    use postaci_core::mail::items::ResultFolder;
    use postaci_ews::model::{Importance, ItemId, MailSummary};

    fn item(preview: &str) -> MessageItemViewModel {
        let summary = MailSummary {
            item_id: ItemId { id: "m".into(), change_key: None },
            subject: "Ekim raporu".into(),
            from: None,
            display_to: String::new(),
            received: Local::now().fixed_offset(),
            is_read: true,
            has_attachments: false,
            importance: Importance::Normal,
            preview: preview.into(),
            item_class: "IPM.Note".into(),
        };
        MessageItemViewModel::for_message(summary, false)
    }

    fn look(compact: bool, lines: u32) -> RowLook {
        RowLook::new(&UserPreferences { compact_message_list: compact, message_preview_lines: lines, ..UserPreferences::default() })
    }

    #[test]
    fn a_row_is_as_high_as_its_preview_lines() {
        let with = item("Merhaba, rapor ekte.");
        assert_eq!(look(false, 1).height(&with), 76.0);
        assert_eq!(look(false, 2).height(&with), 94.0);
        // Without a preview, and in the compact list, the second line takes no room.
        assert_eq!(look(false, 1).height(&item("")), look(false, 2).height(&item("")));
        assert_eq!(look(true, 1).height(&with), look(true, 2).height(&with));
        // The folder a search found it in is one line.
        let mut found = item("");
        found.result_folder = Some(ResultFolder { id: "f".into(), display_name: "Projeler".into() });
        assert_eq!(look(false, 2).height(&found), 76.0);
    }

    #[test]
    fn lines_grow_with_the_text_and_never_shrink() {
        let at = |scale: u32, lines: u32| {
            RowLook::new(&UserPreferences { ui_text_scale: scale, message_preview_lines: lines, ..UserPreferences::default() })
        };
        let with = item("Merhaba, rapor ekte.");
        assert_eq!(at(90, 1).height(&with), 76.0);
        assert_eq!(at(130, 1).height(&with), 93.0);
        assert_eq!(at(130, 2).height(&with), 116.0);
        // What the style sheet draws with.
        assert_eq!(at(100, 1).line_style(), "--sender-line:20px;--subject-line:19px;--preview-line:18px");
        assert_eq!(at(130, 1).line_style(), "--sender-line:26px;--subject-line:25px;--preview-line:23px");
    }

    #[test]
    fn preview_lines_stay_between_one_and_two() {
        assert_eq!((look(false, 0).preview_lines, look(false, 9).preview_lines), (1, 2));
    }
}
