//! The folder pane (C# `MailPage.xaml` "Folders" and `MailPage.Folders.cs`): New mail and Send/Receive, the
//! account, the folder tree (drop targets for dragged messages, a menu to mark all read or empty the folder), and the
//! quiet "Bağlantı yok" line while the server cannot be reached.

use super::row::Avatar;
use super::{Asker, MailUi};
use crate::bind::use_model;
use crate::icons::Icon;
use crate::pages::Shared;
use dioxus::prelude::*;
use postaci_core::mail::folders::{accessible_name, emptying, has_unread, unread_text};
use postaci_core::mail::main::{Confirmation, MainViewModel};
use postaci_core::session::DirectoryPhotos;
use postaci_core::strings::{fmt, text, S};
use postaci_ews::model::{DeleteMode, WellKnownFolder};

/// A folder's icon (C# `FolderViewModel.Glyph`).
pub fn folder_icon(kind: WellKnownFolder) -> &'static str {
    match kind {
        WellKnownFolder::Inbox => "inbox",
        WellKnownFolder::Drafts => "draft",
        WellKnownFolder::SentItems => "send",
        WellKnownFolder::DeletedItems => "trash",
        WellKnownFolder::JunkEmail => "triangle-alert",
        WellKnownFolder::Outbox => "outbox",
        WellKnownFolder::None => "folder",
    }
}

/// The folder menu: where it opened and for which folder.
#[derive(Debug, Clone, PartialEq)]
struct FolderMenu {
    id: String,
    x: f64,
    y: f64,
}

#[component]
pub fn FolderPane(mail: Shared<MainViewModel>, photos: Option<Shared<DirectoryPhotos>>) -> Element {
    let state = use_model(mail.state());
    let prefs = use_model(&mail.session().preferences);
    let asker = use_context::<Asker>();
    let mut syncing = use_signal(|| false);
    let drop_target = use_signal(|| Option::<String>::None);
    let mut menu = use_signal(|| Option::<FolderMenu>::None);
    let visible = state.visible_folders();
    let row_h = if prefs.compact_folder_list { 32 } else { 40 };

    let send_receive = {
        let mail = mail.clone();
        move |_| {
            let mail = mail.clone();
            syncing.set(true);
            spawn(async move {
                mail.send_receive().await;
                syncing.set(false);
            });
        }
    };
    // → opens a folder, ← closes it or goes to the folder holding it, ↑ ↓ move, as in File Explorer.
    let on_tree_key = {
        let mail = mail.clone();
        move |e: KeyboardEvent| {
            let state = mail.state().snapshot();
            let visible = state.visible_folders();
            let Some(at) = visible.iter().position(|i| Some(&state.folders[*i].id) == state.selected_folder.as_ref()) else { return };
            let folder = &state.folders[visible[at]];
            let target = match e.key() {
                Key::ArrowDown => visible.get(at + 1).map(|i| state.folders[*i].id.clone()),
                Key::ArrowUp => at.checked_sub(1).map(|j| state.folders[visible[j]].id.clone()),
                Key::Home => visible.first().map(|i| state.folders[*i].id.clone()),
                Key::End => visible.last().map(|i| state.folders[*i].id.clone()),
                Key::ArrowRight => {
                    e.prevent_default();
                    if folder.has_children && !folder.is_expanded {
                        mail.set_folder_expanded(&folder.id, true);
                    }
                    return;
                }
                Key::ArrowLeft => {
                    e.prevent_default();
                    if folder.has_children && folder.is_expanded {
                        mail.set_folder_expanded(&folder.id, false);
                        return;
                    }
                    folder.parent_id.clone()
                }
                _ => return,
            };
            e.prevent_default();
            if let Some(id) = target {
                mail.select_folder(&id);
                let id = super::js_string(&format!("folder-{id}"));
                document::eval(&format!("document.getElementById({id})?.focus();"));
            }
        }
    };

    let menu_view = menu().and_then(|m| {
        let index = state.folders.iter().position(|f| f.id == m.id)?;
        let empties = emptying(&state.folders, &m.id);
        Some((m, state.folders[index].clone(), empties))
    });

    rsx! {
        nav { class: "folders", "data-pane": "folders", "aria-label": text(S::Mail_FolderPane),
            div { class: "ftop",
                button { class: "btn accent", title: "{text(S::Mail_NewTooltip)} (Ctrl+N)", "aria-keyshortcuts": "Control+N",
                    onclick: { let mail = mail.clone(); move |_| super::open_compose(&mail, super::ComposeKind::New) },
                    Icon { name: "plus", size: 16 } span { {text(S::Mail_New)} } }
                button { class: "btn icon", disabled: syncing(), title: text(S::Mail_SendReceiveTooltip),
                    "aria-label": text(S::Mail_SendReceive), onclick: send_receive,
                    Icon { name: "refresh-cw", size: 16 } }
            }
            div { class: "acct",
                Avatar { name: state.account_title().to_owned(), color_key: state.account_email.clone(),
                    address: Some(state.account_email.clone()), photos: photos.clone(), size: 32 }
                div { class: "acct-text",
                    b { title: "{state.account_email}", "{state.account_title()}" }
                    if state.has_account_name() { small { "{state.account_email}" } }
                }
            }
            div { class: "fl", role: "tree", "aria-label": text(S::Mail_FolderPane), onkeydown: on_tree_key,
                for index in visible.iter().copied() {
                    FolderRow { key: "{state.folders[index].id}", mail: mail.clone(), index, row_h, drop_target, menu }
                }
            }
            if state.is_offline {
                div { class: "offline", role: "status",
                    span { class: "offline-dot" }
                    div { class: "grow",
                        b { {text(S::Mail_Offline)} }
                        if !state.offline_detail().is_empty() { small { "{state.offline_detail()}" } }
                    }
                    button { class: "icon-btn", title: text(S::Mail_Reconnect), "aria-label": text(S::Mail_Reconnect),
                        onclick: { let m = mail.clone(); move |_| { let m = m.clone(); spawn(async move { m.reconnect().await }); } },
                        Icon { name: "refresh-cw", size: 14 } }
                }
            }
            if let Some((at, folder, empties)) = menu_view {
                div { class: "menu-scrim", onclick: move |_| menu.set(None), oncontextmenu: move |e: MouseEvent| { e.prevent_default(); menu.set(None); } }
                div { class: "menu", role: "menu", style: "left:{at.x}px;top:{at.y}px",
                    onmounted: move |e| async move { let _ = e.set_focus(true).await; },
                    onkeydown: move |e: KeyboardEvent| if e.key() == Key::Escape { e.stop_propagation(); menu.set(None); },
                    tabindex: "-1",
                    button { role: "menuitem", disabled: folder.unread_count <= 0,
                        onclick: { let (m, id) = (mail.clone(), folder.id.clone()); move |_| {
                            menu.set(None);
                            let (m, id) = (m.clone(), id.clone());
                            spawn(async move { m.mark_folder_read(&id).await });
                        } },
                        Icon { name: "mail-open", size: 16 } span { {text(S::Folder_MarkAllRead)} } }
                    if let Some(mode) = empties {
                        div { class: "menu-sep", role: "separator" }
                        // Emptied for good, its subfolders go too: there may be some without mail of its own.
                        button { role: "menuitem", disabled: mode == DeleteMode::MoveToDeletedItems && folder.total_count <= 0,
                            onclick: { let (m, id, name) = (mail.clone(), folder.id.clone(), folder.display_name()); move |_| {
                                menu.set(None);
                                let (m, id, asker) = (m.clone(), id.clone(), asker.clone());
                                let question = Confirmation {
                                    title: fmt(S::Folder_EmptyTitle, &[&name]),
                                    question: text(if mode == DeleteMode::MoveToDeletedItems { S::Folder_LinuxEmptyMoves } else { S::Folder_EmptyQuestion }).to_owned(),
                                    confirm: text(S::Folder_EmptyConfirm).to_owned(),
                                };
                                spawn(async move {
                                    if asker.ask(question).await {
                                        m.empty_folder(&id).await;
                                    }
                                });
                            } },
                            Icon { name: "trash", size: 16 } span { {text(S::Folder_Empty)} } }
                    }
                }
            }
        }
    }
}

#[component]
fn FolderRow(mail: Shared<MainViewModel>, index: usize, row_h: u32, drop_target: Signal<Option<String>>, menu: Signal<Option<FolderMenu>>) -> Element {
    let state = use_model(mail.state());
    let mut ui = use_context::<MailUi>();
    let Some(folder) = state.folders.get(index).cloned() else { return rsx! {} };
    let selected = state.selected_folder.as_deref() == Some(folder.id.as_str());
    let unread = has_unread(&state.folders, index);
    let mut class = String::from("fi");
    if selected {
        class.push_str(" on");
    }
    if unread {
        class.push_str(" ur");
    }
    if drop_target().as_deref() == Some(folder.id.as_str()) {
        class.push_str(" drop");
    }
    let pad = 10 + folder.depth * 16;
    let (id_click, id_toggle, id_over, id_drop, id_menu) =
        (folder.id.clone(), folder.id.clone(), folder.id.clone(), folder.id.clone(), folder.id.clone());
    let (m_click, m_toggle, m_drop) = (mail.clone(), mail.clone(), mail.clone());
    let expanded = folder.is_expanded;
    let aria_expanded: Option<&str> = folder.has_children.then_some(if expanded { "true" } else { "false" });
    let label = accessible_name(&state.folders, index);
    let count = unread_text(&state.folders, index);
    let name = folder.display_name();
    let toggle = folder.toggle_label();
    let chevron = if expanded { "chevron-up" } else { "chevron-down" };
    rsx! {
        div { id: "folder-{folder.id}", class: "{class}", role: "treeitem",
            style: "padding-left:{pad}px;height:{row_h}px",
            tabindex: if selected { "0" } else { "-1" },
            "aria-selected": "{selected}", "aria-level": "{folder.depth + 1}",
            "aria-expanded": aria_expanded,
            "aria-label": "{label}",
            onclick: move |_| m_click.select_folder(&id_click),
            oncontextmenu: move |e: MouseEvent| {
                e.prevent_default();
                let p = e.client_coordinates();
                menu.set(Some(FolderMenu { id: id_menu.clone(), x: p.x, y: p.y }));
            },
            ondragover: move |e: DragEvent| {
                e.prevent_default();
                if !ui.dragging.peek().is_empty() && drop_target.peek().as_deref() != Some(id_over.as_str()) {
                    drop_target.set(Some(id_over.clone()));
                }
            },
            ondragleave: move |_| drop_target.set(None),
            ondrop: move |e: DragEvent| {
                e.prevent_default();
                drop_target.set(None);
                let keys = std::mem::take(&mut *ui.dragging.write());
                if keys.is_empty() {
                    return;
                }
                let (mail, id) = (m_drop.clone(), id_drop.clone());
                spawn(async move { mail.drop_on_folder(&keys, &id).await });
            },
            Icon { name: folder_icon(folder.well_known), size: 17 }
            span { class: "nm", "{name}" }
            if unread { span { class: "pill", "{count}" } }
            if folder.has_children {
                button { class: "chev", tabindex: "-1", title: toggle, "aria-label": toggle,
                    onclick: move |e: MouseEvent| { e.stop_propagation(); m_toggle.set_folder_expanded(&id_toggle, !expanded); },
                    Icon { name: chevron, size: 12 } }
            }
        }
    }
}
