//! The message list pane (C# `MailPage.xaml` "Message list"): the search box, quick filters, the title row and the
//! search scope; the error bar; the list under day headings (or its empty state, or placeholder rows while it
//! loads); "Daha fazla yükle"; the Undo bar and the count.

use super::row::{MessageRow, Pick, RowLook, HEADING_H};
use super::undo_bar::UndoBar;
use super::vlist::{tops, visible_span, OVERSCAN};
use super::MailUi;
use crate::bind::use_model;
use crate::icons::Icon;
use crate::pages::Shared;
use crate::shortcuts::Focus;
use chrono::Local;
use dioxus::prelude::*;
use postaci_core::format::groups::group_title;
use postaci_core::mail::list::{ListEmptiness, MailFilter, MailState};
use postaci_core::mail::main::MainViewModel;
use postaci_core::mail::search::SearchScope;
use postaci_core::session::DirectoryPhotos;
use postaci_core::strings::{text, S};
use std::cell::RefCell;
use std::rc::Rc;

/// The "Daha fazla yükle" button's place under the rows.
const LOAD_MORE_H: f64 = 64.0;

/// What the list shows, in order: day headings and rows (by their index in `MailState::messages`).
#[derive(Debug, Clone, PartialEq)]
enum Entry {
    Heading(String),
    Row(usize),
}

fn entries(state: &MailState, now: &chrono::DateTime<Local>) -> Vec<Entry> {
    let mut out = Vec::with_capacity(state.messages.len() + 8);
    for (key, range) in state.groups(now) {
        out.push(Entry::Heading(group_title(&key)));
        out.extend(range.map(Entry::Row));
    }
    out
}

/// Where everything in the list goes: its entries, their heights and their tops (one more than the entries: the
/// bottom).
#[derive(Debug, PartialEq)]
struct ListLayout {
    entries: Vec<Entry>,
    heights: Vec<f64>,
    tops: Vec<f64>,
}

/// The layout of the last list drawn, kept while the list, its look and the day stay: scrolling draws the pane again
/// many times a second, and a long list takes a while to lay out.
#[derive(Default)]
struct LayoutCache {
    last: Option<(Rc<MailState>, RowLook, chrono::NaiveDate, Rc<ListLayout>)>,
}

impl LayoutCache {
    fn get(&mut self, state: &Rc<MailState>, look: RowLook, now: &chrono::DateTime<Local>) -> Rc<ListLayout> {
        let day = now.date_naive();
        if let Some((s, l, d, layout)) = &self.last
            && Rc::ptr_eq(s, state)
            && *l == look
            && *d == day
        {
            return layout.clone();
        }
        let entries = entries(state, now);
        let heights: Vec<f64> = entries
            .iter()
            .map(|e| match e {
                Entry::Heading(_) => HEADING_H,
                Entry::Row(i) => look.height(&state.messages[*i]),
            })
            .collect();
        let tops = tops(heights.iter().copied());
        let layout = Rc::new(ListLayout { entries, heights, tops });
        self.last = Some((state.clone(), look, day, layout.clone()));
        layout
    }
}

/// The rows a range pick covers: from `anchor` to `key`, both included, without placeholders.
fn range_keys(state: &MailState, anchor: Option<&str>, key: &str) -> Vec<String> {
    let end = state.row_index(key);
    let start = anchor.and_then(|a| state.row_index(a)).or(end);
    let (Some(a), Some(b)) = (start, end) else { return vec![key.to_owned()] };
    let (from, to) = if a <= b { (a, b) } else { (b, a) };
    state.messages[from..=to].iter().filter(|m| !m.is_placeholder).map(|m| m.key()).collect()
}

fn empty_icon(state: &MailState) -> &'static str {
    match state.empty_kind() {
        ListEmptiness::Offline => "globe",
        ListEmptiness::NoResults => "search",
        ListEmptiness::Filtered if state.filters.only() == Some(MailFilter::Unread) => "mail-open",
        ListEmptiness::Filtered => "list",
        ListEmptiness::Folder => state.selected().map_or("folder", |f| super::folders::folder_icon(f.well_known)),
    }
}

/// How far to scroll so the row from `top` to `bottom` shows; none when it does.
fn scroll_to_show(top: f64, bottom: f64, view_top: f64, view_h: f64) -> Option<f64> {
    if top < view_top {
        Some(top)
    } else if bottom > view_top + view_h {
        Some(bottom - view_h)
    } else {
        None
    }
}

/// Scrolls the row from `top` to `bottom` into view and gives it the keyboard once it is drawn. The page measures the
/// list itself: when the list has just been put on the page, its height is not known here yet. The search behind it
/// may have taken a while: a text box, or whatever is open over the page, keeps the keyboard.
fn reveal_row(key: &str, top: f64, bottom: f64) -> String {
    let row = super::js_string(&format!("row-{key}"));
    format!(
        "const p = document.getElementById('mail-items'); if (!p) return;
         if ({top} < p.scrollTop) p.scrollTop = {top}; else if ({bottom} > p.scrollTop + p.clientHeight) p.scrollTop = {bottom} - p.clientHeight;
         let tries = 40;
         const take = () => {{
           const r = document.getElementById({row});
           if (!r) {{ if (tries-- > 0) setTimeout(take, 25); return; }}
           const a = document.activeElement;
           if (a && a.matches('input, textarea, select, [contenteditable]') || document.querySelector('.scrim, .card-scrim, .menu-scrim, .palette-scrim')) return;
           r.focus({{preventScroll: true}});
         }};
         take();"
    )
}

#[component]
pub fn ListPane(mail: Shared<MainViewModel>, photos: Option<Shared<DirectoryPhotos>>) -> Element {
    let state = use_model(mail.state());
    let prefs = use_model(&mail.session().preferences);
    let mut ui = use_context::<MailUi>();
    let mut words = use_signal(|| state.search_text.clone());
    // The model's words change also without typing (Esc, going to the inbox): the box follows.
    let model_words = state.search_text.clone();
    use_effect(use_reactive!(|model_words| {
        if *words.peek() != model_words {
            words.set(model_words);
        }
    }));
    let mut scroll_top = use_signal(|| 0.0f64);
    let mut viewport_h = use_signal(|| 800.0f64);
    let mut focus_row = use_signal(|| Option::<String>::None);

    let now = Local::now();
    let look = RowLook::new(&prefs);
    let line_style = look.line_style();
    let layout_cache = use_hook(|| Rc::new(RefCell::new(LayoutCache::default())));
    let layout = layout_cache.borrow_mut().get(&state, look, &now);
    let (list, heights, t) = (&layout.entries, &layout.heights, &layout.tops);
    let rows_h = *t.last().unwrap_or(&0.0);
    let total = rows_h + if state.has_more { LOAD_MORE_H } else { 0.0 };
    let span = visible_span(t, scroll_top(), viewport_h(), OVERSCAN);
    let terms = state.highlight_terms.clone();
    let check_boxes = (ui.select_mode)();
    // The row the keyboard is on: the one picked last, else the selected one, else the first.
    let current_key = focus_row()
        .filter(|k| state.row(k).is_some())
        .or_else(|| state.selected_message.clone())
        .or_else(|| state.selection.last().cloned())
        .or_else(|| state.messages.iter().find(|m| !m.is_placeholder).map(|m| m.key()));

    // After a keyboard move the row is scrolled into view and focused, once it is drawn.
    let mut want_focus = use_signal(|| Option::<String>::None);
    use_effect(move || {
        if let Some(key) = want_focus() {
            want_focus.set(None);
            let key = super::js_string(&key);
            document::eval(&format!("const r = document.getElementById('row-' + {key}); if (r) r.focus({{preventScroll: true}});"));
        }
    });

    // A message opened from a person card or a notification may be far down the list, or the page not shown yet: its
    // row comes into view and takes the keyboard, unless something is being typed or a dialog, card or menu is open.
    let reveal = state.reveal.as_ref().and_then(|key| {
        let index = state.row_index(key)?;
        let entry = list.iter().position(|e| *e == Entry::Row(index))?;
        Some((key.clone(), t[entry], t[entry + 1]))
    });
    let reveals = mail.clone();
    use_effect(use_reactive!(|reveal| {
        let Some((key, top, bottom)) = reveal else { return };
        document::eval(&reveal_row(&key, top, bottom));
        focus_row.set(Some(key));
        reveals.revealed();
    }));

    // A row that leaves the list (deleted, moved) takes the keyboard's focus with it, and then no key reaches the page:
    // the focus goes on to the message selected next, as WinUI's list keeps it. Only a lost focus is taken, never the
    // one of a text box, a dialog or another pane.
    let selected = state.selected_message.clone();
    let mut last_selected = use_signal(|| selected.clone());
    use_effect(use_reactive!(|selected| {
        if *last_selected.peek() == selected {
            return;
        }
        last_selected.set(selected.clone());
        let row = super::js_string(&selected.map(|k| format!("row-{k}")).unwrap_or_default());
        document::eval(&format!(
            "const a = document.activeElement; if (!a || a === document.body) {{
               const r = document.getElementById({row}) || document.getElementById('mail-items') || document.querySelector('.list-pane');
               if (r) r.focus({{preventScroll: true}}); }}"
        ));
    }));

    let pick = {
        let mail = mail.clone();
        move |(key, how): (String, Pick)| {
            let state = mail.state().snapshot();
            let selection = match how {
                Pick::One => vec![key.clone()],
                Pick::Toggle => {
                    let mut s = state.selection.clone();
                    if let Some(at) = s.iter().position(|k| *k == key) {
                        s.remove(at);
                    } else {
                        s.push(key.clone());
                    }
                    s
                }
                Pick::Range => range_keys(&state, ui.anchor.peek().as_deref(), &key),
            };
            if how != Pick::Range {
                ui.anchor.set(Some(key.clone()));
            }
            focus_row.set(Some(key));
            mail.set_selection(&selection);
        }
    };
    let pick_row = pick.clone();
    // Double-click: the open draft in the compose window; any other message, nothing.
    let open_draft = {
        let mail = mail.clone();
        move |_: ()| {
            if mail.state().read(|s| s.can_edit_draft()) {
                super::open_compose(&mail, super::ComposeKind::EditDraft);
            }
        }
    };
    let toggle = {
        let mail = mail.clone();
        move |key: String| {
            let mail = mail.clone();
            spawn(async move { mail.toggle_conversation(&key).await });
        }
    };
    let drag = {
        let mail = mail.clone();
        move |key: String| {
            let selection = mail.state().read(|s| s.selection.clone());
            ui.dragging.set(if selection.contains(&key) { selection } else { vec![key] });
        }
    };

    // ↑ ↓ Home End move (Shift extends), Space picks in the check box mode.
    let keys_layout = layout.clone();
    let mut pick_key = pick.clone();
    let on_list_key = {
        let mail = mail.clone();
        let current_key = current_key.clone();
        move |e: KeyboardEvent| {
            let key = e.key().to_string();
            let shift = e.modifiers().shift();
            let state = mail.state().snapshot();
            let rows: Vec<String> = state.messages.iter().filter(|m| !m.is_placeholder).map(|m| m.key()).collect();
            if rows.is_empty() {
                return;
            }
            let at = current_key.as_ref().and_then(|k| rows.iter().position(|r| r == k));
            let target = match key.as_str() {
                "ArrowDown" => Some(at.map_or(0, |i| (i + 1).min(rows.len() - 1))),
                "ArrowUp" => Some(at.map_or(0, |i| i.saturating_sub(1))),
                "Home" => Some(0),
                "End" => Some(rows.len() - 1),
                " " if check_boxes => {
                    e.prevent_default();
                    if let Some(k) = &current_key {
                        pick_key((k.clone(), Pick::Toggle));
                    }
                    None
                }
                _ => None,
            };
            let Some(target) = target else { return };
            e.prevent_default();
            let row_key = rows[target].clone();
            if check_boxes && !shift {
                focus_row.set(Some(row_key.clone()));
            } else {
                pick_key((row_key.clone(), if shift { Pick::Range } else { Pick::One }));
            }
            // Into view: the row's entry, from its top and bottom.
            if let Some(index) = state.row_index(&row_key)
                && let Some(entry) = keys_layout.entries.iter().position(|e| *e == Entry::Row(index))
            {
                let (top, bottom) = (keys_layout.tops[entry], keys_layout.tops[entry + 1]);
                let (view_top, view_h) = (*scroll_top.peek(), *viewport_h.peek());
                if let Some(to) = scroll_to_show(top, bottom, view_top, view_h) {
                    scroll_top.set(to);
                    document::eval(&format!("document.getElementById('mail-items').scrollTop = {to};"));
                }
            }
            want_focus.set(Some(row_key));
        }
    };

    let search_mail = mail.clone();
    let submit = move |_| {
        let mail = search_mail.clone();
        let w = words.peek().clone();
        spawn(async move { mail.search(&w).await });
    };
    let submit_key = {
        let mail = mail.clone();
        move |e: KeyboardEvent| {
            if e.key() == Key::Enter {
                let mail = mail.clone();
                let w = words.peek().clone();
                spawn(async move { mail.search(&w).await });
            }
        }
    };
    let typed = {
        let mail = mail.clone();
        move |e: FormEvent| {
            let v = e.value();
            words.set(v.clone());
            mail.set_search_text(&v);
        }
    };
    let clear_words = {
        let mail = mail.clone();
        move |_| {
            words.set(String::new());
            mail.set_search_text("");
            document::eval("document.getElementById('mail-search')?.focus();");
        }
    };
    let filter = |f: MailFilter| {
        let mail = mail.clone();
        let on = state.filters.contains(f);
        move |_| mail.set_filter(f, !on)
    };
    let (m_conv, m_scope, m_clear, m_more, m_err) = (mail.clone(), mail.clone(), mail.clone(), mail.clone(), mail.clone());
    let conversation_view = state.is_conversation_view;
    let scope_folder = state.selected().map(|f| f.display_name()).unwrap_or_default();
    let all_folders = state.search_scope() == SearchScope::AllFolders;

    rsx! {
        section { class: "pane list-pane", "data-pane": "list", tabindex: "-1", "aria-label": text(S::Mail_ListPane),
            div { class: "lt",
                div { class: "search", title: text(S::Mail_SearchTip),
                    input { id: "mail-search", r#type: "search", placeholder: text(S::Mail_SearchPlaceholder),
                        "aria-label": text(S::Mail_SearchPlaceholder), autocomplete: "off", spellcheck: "false",
                        value: "{words}", oninput: typed, onkeydown: submit_key,
                        onfocusin: move |_| ui.focus.set(Focus::Text), onfocusout: move |_| ui.focus.set(Focus::Other) }
                    if !words().is_empty() {
                        button { class: "search-btn", title: text(S::Search_Clear), "aria-label": text(S::Search_Clear),
                            onclick: clear_words, Icon { name: "x", size: 14 } }
                    }
                    button { class: "search-btn", title: text(S::Search_Go), "aria-label": text(S::Search_Go), onclick: submit,
                        Icon { name: "search", size: 16 } }
                }
                div { class: "chips", role: "group", "aria-label": text(S::Mail_Filters),
                    button { class: "chip", "aria-pressed": "{state.filters.contains(MailFilter::Unread)}",
                        onclick: filter(MailFilter::Unread), {text(S::Mail_FilterUnread)} }
                    button { class: "chip", "aria-pressed": "{state.filters.contains(MailFilter::Attachments)}",
                        onclick: filter(MailFilter::Attachments), {text(S::Mail_FilterAttachments)} }
                    button { class: "chip", "aria-pressed": "{state.filters.contains(MailFilter::Important)}",
                        onclick: filter(MailFilter::Important), {text(S::Mail_FilterImportant)} }
                }
                div { class: "lh",
                    h2 { "{state.list_title()}"
                        if !state.list_title_detail().is_empty() { span { class: "lh-detail", "{state.list_title_detail()}" } }
                    }
                    if state.is_loading_list { span { class: "spinner", role: "progressbar" } }
                    button { class: "tog", title: text(S::Mail_SelectModeTooltip), "aria-label": text(S::Mail_SelectModeTooltip),
                        "aria-pressed": "{check_boxes}", onclick: move |_| ui.select_mode.toggle(),
                        Icon { name: "list-checks", size: 15 } }
                    if state.show_conversation_toggle() {
                        button { class: "tog", title: text(S::Mail_ConversationView), "aria-label": text(S::Mail_ConversationView),
                            "aria-pressed": "{conversation_view}", onclick: move |_| m_conv.set_conversation_view(!conversation_view),
                            Icon { name: "messages-square", size: 15 } }
                    }
                }
                if state.is_search_active() {
                    div { class: "seg", role: "radiogroup", "aria-label": text(S::Mail_SearchScope),
                        button { role: "radio", "aria-checked": "{!all_folders}",
                            onclick: { let m = m_scope.clone(); move |_| m.set_search_scope(SearchScope::CurrentFolder) }, "{scope_folder}" }
                        button { role: "radio", "aria-checked": "{all_folders}",
                            onclick: move |_| m_scope.set_search_scope(SearchScope::AllFolders), {text(S::Mail_AllFolders)} }
                    }
                }
            }
            if let Some(error) = &state.error_message {
                div { class: "bar error list-error", role: "alert",
                    Icon { name: "triangle-alert", size: 16 }
                    span { class: "grow", "{error}" }
                    button { class: "icon-btn", title: text(S::Common_Close), "aria-label": text(S::Common_Close),
                        onclick: move |_| m_err.dismiss_error(), Icon { name: "x", size: 14 } }
                }
            }
            div { class: "list-body",
                if state.is_list_empty() {
                    div { class: "empty",
                        span { class: "empty-tile", Icon { name: empty_icon(&state), size: 26 } }
                        strong { "{state.empty_list_text()}" }
                        if state.has_empty_list_detail() { span { class: "muted", {state.empty_list_detail()} } }
                        if state.can_clear_filters() {
                            button { class: "link", onclick: move |_| m_clear.clear_filters(), {state.clear_filters_text()} }
                        }
                    }
                } else if state.show_list_skeleton() {
                    div { class: "skeleton", "aria-hidden": "true",
                        for i in 0..8 {
                            div { key: "{i}", class: "sk-row",
                                span { class: "av ph-shape" }
                                span { class: "ph-lines", span { class: "ph-bar w140" } span { class: "ph-bar w220" } span { class: "ph-bar w180 thin" } }
                            }
                        }
                    }
                } else {
                    div { id: "mail-items", class: "items", role: "listbox", tabindex: "-1",
                        "aria-label": text(S::Mail_ListPane), "aria-multiselectable": "true",
                        onmounted: move |e| async move {
                            if let Ok(r) = e.get_client_rect().await {
                                viewport_h.set(r.size.height);
                            }
                        },
                        onscroll: move |e| {
                            scroll_top.set(e.scroll_top());
                            viewport_h.set(e.client_height() as f64);
                        },
                        onkeydown: on_list_key,
                        onfocusin: move |_| ui.focus.set(Focus::List),
                        onfocusout: move |_| ui.focus.set(Focus::Other),
                        div { class: "items-inner", style: "height:{total}px;{line_style}",
                            for index in span.clone() {
                                match &list[index] {
                                    Entry::Heading(title) => rsx! {
                                        div { key: "h-{title}", class: "dh", role: "presentation", style: "top:{t[index]}px", "{title}" }
                                    },
                                    Entry::Row(i) => {
                                        let item = state.messages[*i].clone();
                                        let key = item.key();
                                        rsx! {
                                            MessageRow { key: "{key}", item, top: t[index], height: heights[index], look,
                                                selected: state.selection.contains(&key), focused: current_key.as_deref() == Some(key.as_str()),
                                                check_boxes, terms: terms.clone(), now, photos: photos.clone(),
                                                on_pick: pick_row.clone(), on_toggle: toggle.clone(), on_drag: drag.clone(),
                                                on_open: open_draft.clone() }
                                        }
                                    }
                                }
                            }
                            if state.has_more {
                                div { class: "more", style: "top:{rows_h}px",
                                    button { class: "btn", disabled: !state.can_load_more(),
                                        onclick: move |_| { let m = m_more.clone(); spawn(async move { m.load_more().await }); },
                                        {text(S::Common_LoadMore)} }
                                }
                            }
                        }
                    }
                }
            }
            div { class: "list-foot",
                UndoBar { offer: state.undo.clone(), on_undo: { let m = mail.clone(); move |_| { let m = m.clone(); spawn(async move { m.undo().await }); } } }
                if !state.status_text.is_empty() && !state.is_search_active() {
                    div { class: "status", "{state.status_text}" }
                }
            }
        }
    }
}


#[cfg(test)]
mod tests {
    use super::*;
    use std::rc::Rc;

    #[test]
    fn the_list_layout_is_kept_while_the_list_and_its_look_stay() {
        let state = Rc::new(MailState::default());
        let now = Local::now();
        let comfortable = RowLook { compact: false, photos: true, preview_lines: 1, text_scale: 100 };
        let compact = RowLook { compact: true, photos: true, preview_lines: 1, text_scale: 100 };
        let mut cache = LayoutCache::default();
        let a = cache.get(&state, comfortable, &now);
        let b = cache.get(&state, comfortable, &now);
        assert!(Rc::ptr_eq(&a, &b));
        let c = cache.get(&state, compact, &now);
        assert!(!Rc::ptr_eq(&a, &c));
        let d = cache.get(&Rc::new(MailState::default()), compact, &now);
        assert!(!Rc::ptr_eq(&c, &d));
    }
}
