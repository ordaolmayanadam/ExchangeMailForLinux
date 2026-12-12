//! The Move list (C# `MoveFolderPicker`): a box to find a folder by name, the recently used folders, then all of
//! them. Typing narrows the list, Enter takes the first folder shown, Down goes into the list, Escape closes it.

use crate::icons::Icon;
use crate::mail::folders::folder_icon;
use crate::pages::Shared;
use dioxus::prelude::*;
use postaci_core::mail::main::MainViewModel;
use postaci_core::strings::{text, S};

#[component]
pub fn MovePicker(mail: Shared<MainViewModel>, on_close: EventHandler<()>) -> Element {
    let mut filter = use_signal(String::new);
    let entries = mail.move_entries(&filter());
    let first = entries.iter().find_map(|e| e.folder.as_ref().map(|f| f.id.clone()));
    let pick = {
        let mail = mail.clone();
        move |id: String| {
            on_close.call(());
            let mail = mail.0.as_ref().clone();
            spawn(async move { mail.move_to(&id).await });
        }
    };
    let pick_first = pick.clone();
    rsx! {
        div { class: "menu-scrim", onclick: move |_| on_close.call(()),
            oncontextmenu: move |e: MouseEvent| { e.prevent_default(); on_close.call(()); } }
        div { class: "move-picker", role: "dialog", "aria-label": text(S::Mail_Move),
            onkeydown: move |e: KeyboardEvent| if e.key() == Key::Escape { e.stop_propagation(); on_close.call(()); },
            input { class: "field", r#type: "text", placeholder: text(S::Mail_MoveSearchPlaceholder),
                "aria-label": text(S::Mail_MoveSearchPlaceholder), value: "{filter}",
                onmounted: move |e| async move { let _ = e.set_focus(true).await; },
                oninput: move |e| filter.set(e.value()),
                onkeydown: move |e: KeyboardEvent| match e.key() {
                    Key::Enter => {
                        e.prevent_default();
                        if let Some(id) = first.clone() { pick_first(id) }
                    }
                    Key::ArrowDown => {
                        e.prevent_default();
                        document::eval("document.querySelector('.move-list [role=option]')?.focus();");
                    }
                    _ => {}
                },
            }
            div { class: "move-list", role: "listbox", "aria-label": text(S::Mail_Move),
                onkeydown: move |e: KeyboardEvent| {
                    let script = match e.key() {
                        Key::ArrowDown => "nextElementSibling",
                        Key::ArrowUp => "previousElementSibling",
                        _ => return,
                    };
                    e.prevent_default();
                    // The next or previous folder line, over headings and separators.
                    document::eval(&format!(
                        "let n = document.activeElement; do {{ n = n?.{script}; }} while (n && n.getAttribute('role') !== 'option'); n?.focus();"
                    ));
                },
                for (i, entry) in entries.iter().enumerate() {
                    if entry.is_separator {
                        div { key: "s{i}", class: "menu-sep", role: "separator" }
                    } else if let Some(folder) = &entry.folder {
                        button { key: "f{i}", role: "option", class: "move-item", style: "padding-left:{10.0 + entry.indent_width()}px",
                            onclick: { let (pick, id) = (pick.clone(), folder.id.clone()); move |_| pick(id.clone()) },
                            Icon { name: folder_icon(folder.well_known), size: 14 }
                            span { "{entry.text()}" }
                        }
                    } else {
                        div { key: "h{i}", class: "move-head", "{entry.text()}" }
                    }
                }
            }
        }
    }
}
