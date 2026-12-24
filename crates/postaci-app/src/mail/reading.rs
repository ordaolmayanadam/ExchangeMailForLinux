//! The reading pane (C# `MailPage.xaml` "Reading pane"): its toolbar, the empty state with what waits in the
//! folder (or what can be done with several selected messages), the open message's header, attachments and
//! remote-picture bar, and its body in the sandboxed frame. Ctrl+wheel over the pane steps the reading zoom.

use crate::bind::use_model;
use crate::icons::Icon;
use crate::mail::attachments::AttachmentList;
use crate::mail::body::{body_options, step_zoom, MessageFrame};
use crate::mail::header::MessageHeader;
use crate::mail::meeting::MeetingBandView;
use crate::mail::move_picker::MovePicker;
use crate::mail::MailUi;
use crate::pages::Shared;
use crate::theme::{is_dark, SystemDark};
use chrono::Local;
use dioxus::prelude::*;
use postaci_core::mail::main::MainViewModel;
use postaci_core::message_html::prepare;
use postaci_core::session::DirectoryPhotos;
use postaci_core::strings::{text, S};
use crate::theme::use_message_background;
use postaci_ews::model::ItemId;
use std::time::Duration;

/// Where the Move list opened: from the toolbar (and Ctrl+Shift+V) or from the several-selected actions.
#[derive(Debug, Clone, Copy, PartialEq)]
enum MoveFrom {
    Toolbar,
    Selection,
}

#[component]
pub fn ReadingPane(mail: Shared<MainViewModel>, photos: Option<Shared<DirectoryPhotos>>) -> Element {
    let state = use_model(mail.state());
    let prefs = use_model(&mail.session().preferences);
    let mut ui = use_context::<MailUi>();
    let system_dark = try_use_context::<SystemDark>().map(|d| (d.0)()).unwrap_or(false);
    let app_dark = is_dark(prefs.theme, system_dark);

    // "Açık arka plan" is for the message it was chosen on; the next one is dark again.
    let mut light_for = use_signal(|| Option::<ItemId>::None);
    let current_id = state.current.as_ref().map(|c| c.detail.item_id.clone());
    let light = current_id.is_some() && *light_for.read() == current_id;

    // The loading ring, only once a message takes longer than a moment.
    let loading = state.is_loading_message;
    let mut ring = use_signal(|| false);
    let mut ring_gen = use_signal(|| 0u64);
    use_effect(use_reactive!(|loading| {
        let generation = *ring_gen.peek() + 1;
        ring_gen.set(generation);
        if !loading {
            ring.set(false);
            return;
        }
        spawn(async move {
            tokio::time::sleep(Duration::from_millis(300)).await;
            if *ring_gen.peek() == generation {
                ring.set(true);
            }
        });
    }));

    let dark_background = use_message_background(&mail.session().color_sets);
    let options = state
        .current
        .as_ref()
        .map(|c| body_options(&prefs, app_dark, c.allow_remote_content, light, &dark_background));
    // The bodies shown dark: "Açık arka plan" shows.
    let body_dark = app_dark && prefs.dark_message_bodies;
    let input = state.current.clone().zip(options);
    let document = use_memo(use_reactive!(|input| input.map(|(c, o)| prepare(&c.body_html(&Local::now()), &o))));

    let more_open = use_signal(|| false);
    let mut move_from = use_signal(|| Option::<MoveFrom>::None);
    // Ctrl+Shift+V opens the toolbar's list.
    if (ui.move_open)() && move_from.peek().is_none() {
        move_from.set(Some(MoveFrom::Toolbar));
    }
    let mut close_move = move || {
        move_from.set(None);
        ui.move_open.set(false);
    };
    let picker = |from: MoveFrom| {
        (move_from() == Some(from)).then(|| rsx! { MovePicker { mail: mail.clone(), on_close: move |_| close_move() } })
    };

    let go = {
        let mail = mail.clone();
        move |f: fn(MainViewModel) -> std::pin::Pin<Box<dyn std::future::Future<Output = ()>>>| {
            spawn(f(mail.0.as_ref().clone()));
        }
    };
    let on_wheel = {
        let mail = mail.clone();
        move |e: WheelEvent| {
            if !e.modifiers().ctrl() {
                return;
            }
            e.prevent_default();
            let up = e.delta().strip_units().y < 0.0;
            mail.session().preferences.update(|p| p.reading_zoom = step_zoom(p.reading_zoom, if up { 1 } else { -1 }));
        }
    };

    let read_icon = if state.toggle_marks_read() { "mail-open" } else { "mail" };
    rsx! {
        section { class: "pane reading", "data-pane": "reading", tabindex: "-1", "aria-label": text(S::Mail_ReadingPane), onwheel: on_wheel,
            div { class: "reading-bar", role: "toolbar", "aria-label": text(S::Mail_ReadingPane),
                if state.is_drafts_folder() {
                    button { class: "btn ghost", disabled: !state.can_edit_draft(), title: text(S::Mail_EditDraft),
                        onclick: { let mail = mail.clone(); move |_| super::open_compose(&mail, super::ComposeKind::EditDraft) },
                        Icon { name: "pen", size: 16 } span { {text(S::Mail_EditDraft)} } }
                }
                if state.has_current() {
                    button { class: "btn ghost", disabled: !state.can_respond(), title: "{text(S::Mail_Reply)} (Ctrl+R)",
                        "aria-keyshortcuts": "Control+R",
                        onclick: { let mail = mail.clone(); move |_| super::open_compose(&mail, super::ComposeKind::Reply) },
                        Icon { name: "reply", size: 16 } span { {text(S::Mail_Reply)} } }
                    button { class: "btn ghost", disabled: !state.can_respond(), title: "{text(S::Mail_ReplyAll)} (Ctrl+Shift+R)",
                        "aria-keyshortcuts": "Control+Shift+R",
                        onclick: { let mail = mail.clone(); move |_| super::open_compose(&mail, super::ComposeKind::ReplyAll) },
                        Icon { name: "reply-all", size: 16 } span { {text(S::Mail_ReplyAll)} } }
                    button { class: "btn ghost", disabled: !state.can_respond(), title: "{text(S::Mail_Forward)} (Ctrl+F)",
                        "aria-keyshortcuts": "Control+F",
                        onclick: { let mail = mail.clone(); move |_| super::open_compose(&mail, super::ComposeKind::Forward) },
                        Icon { name: "forward", size: 16 } span { {text(S::Mail_Forward)} } }
                    span { class: "bar-sep", role: "separator" }
                }
                if state.has_selection() {
                    button { class: "icon-btn", title: "{text(S::Common_Delete)} (Ctrl+D)", "aria-label": text(S::Common_Delete),
                        "aria-keyshortcuts": "Control+D", onclick: { let go = go.clone(); move |_| go(|m| Box::pin(async move { m.delete().await })) },
                        Icon { name: "trash", size: 16 } }
                    span { class: "anchor",
                        button { class: "icon-btn", title: "{text(S::Mail_Move)} (Ctrl+Shift+V)", "aria-label": text(S::Mail_Move),
                            "aria-keyshortcuts": "Control+Shift+V", "aria-haspopup": "dialog",
                            onclick: move |_| move_from.set(Some(MoveFrom::Toolbar)),
                            Icon { name: "move", size: 16 } }
                        {picker(MoveFrom::Toolbar)}
                    }
                    button { class: "icon-btn", title: "{state.toggle_read_tooltip()}", "aria-label": "{state.toggle_read_label()}",
                        onclick: { let go = go.clone(); move |_| go(|m| Box::pin(async move { m.toggle_read().await })) },
                        Icon { name: read_icon, size: 16 } }
                }
                if state.has_current() {
                    MoreMenu { open: more_open, on_print: { let mail = mail.clone(); move |_| super::print_open(&mail) } }
                }
            }
            if state.show_placeholder() {
                div { class: "reading-empty",
                    div { class: "empty-tile", Icon { name: "mail", size: 26 } }
                    p { "{state.placeholder_text()}" }
                    if state.has_placeholder_detail() { small { "{state.placeholder_detail()}" } }
                    if state.can_open_first_unread() {
                        button { class: "link", onclick: { let m = mail.clone(); move |_| m.open_first_unread() }, {text(S::Mail_OpenFirstUnread)} }
                    }
                    if state.is_multi_select() {
                        div { class: "multi-actions",
                            button { class: "btn", onclick: { let go = go.clone(); move |_| go(|m| Box::pin(async move { m.mark_read().await })) },
                                Icon { name: "mail-open", size: 16 } span { {text(S::Mail_MarkRead)} } }
                            button { class: "btn", onclick: { let go = go.clone(); move |_| go(|m| Box::pin(async move { m.mark_unread().await })) },
                                Icon { name: "mail", size: 16 } span { {text(S::Mail_MarkUnread)} } }
                            span { class: "anchor",
                                button { class: "btn", "aria-haspopup": "dialog", onclick: move |_| move_from.set(Some(MoveFrom::Selection)),
                                    Icon { name: "move", size: 16 } span { {text(S::Mail_Move)} } Icon { name: "chevron-down", size: 12 } }
                                {picker(MoveFrom::Selection)}
                            }
                            button { class: "btn", onclick: { let go = go.clone(); move |_| go(|m| Box::pin(async move { m.delete().await })) },
                                Icon { name: "trash", size: 16 } span { {text(S::Common_Delete)} } }
                        }
                    }
                }
            }
            if ring() {
                div { class: "reading-loading", role: "status", "aria-label": text(S::Mail_LoadingMessage), span { class: "spinner" } }
            }
            if let Some(current) = &state.current {
                div { class: "reading-head",
                    MessageHeader { mail: mail.clone(), detail: current.clone(), photos: photos.clone(), body_dark, light,
                        on_light: { let id = current_id.clone(); move |on: bool| light_for.set(if on { id.clone() } else { None }) } }
                    MeetingBandView { mail: mail.clone(), state: state.clone() }
                    if current.has_attachments() {
                        AttachmentList { mail: mail.clone(), attachments: current.attachments.clone(), summary: current.attachment_summary(), size: current.attachments_size() }
                    }
                    if current.show_remote_content_banner() {
                        div { class: "info-bar", role: "status",
                            Icon { name: "image", size: 16 }
                            span { class: "grow", {text(S::Mail_RemoteImagesBlocked)} }
                            button { class: "btn", onclick: { let m = mail.clone(); move |_| m.show_remote_content() }, {text(S::Mail_ShowImages)} }
                        }
                    }
                }
                div { class: "body-wrap",
                    MessageFrame { document: document().unwrap_or_default(), label: text(S::Mail_MessageBody).to_owned() }
                }
            }
        }
    }
}

/// "…": Print.
#[component]
pub fn MoreMenu(open: Signal<bool>, on_print: EventHandler<()>) -> Element {
    rsx! {
        span { class: "anchor",
            button { class: "icon-btn", title: text(S::Common_MoreOptions), "aria-label": text(S::Common_MoreOptions), "aria-haspopup": "menu",
                onclick: move |_| open.set(true), Icon { name: "ellipsis", size: 16 } }
            if open() {
                div { class: "menu-scrim", onclick: move |_| open.set(false) }
                div { class: "menu below", role: "menu", tabindex: "-1",
                    onmounted: move |e| async move { let _ = e.set_focus(true).await; },
                    onkeydown: move |e: KeyboardEvent| if e.key() == Key::Escape { e.stop_propagation(); open.set(false); },
                    button { role: "menuitem", title: "{text(S::Mail_Print)} (Ctrl+P)", "aria-keyshortcuts": "Control+P",
                        onclick: move |_| { open.set(false); on_print.call(()); },
                        Icon { name: "file-text", size: 16 } span { {text(S::Mail_Print)} } }
                }
            }
        }
    }
}
