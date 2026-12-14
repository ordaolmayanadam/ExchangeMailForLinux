//! The Contacts page's list (C# `ContactsPage.xaml`'s `ContactList`): your contacts under their first letters, search
//! results and the directory in one group without a heading; each row the picture (32 px), the name and the second
//! line. The letters are headings apart from the rows, so a screen reader hears a row's own name.

use crate::mail::row::Avatar;
use crate::pages::Shared;
use dioxus::prelude::*;
use postaci_core::contacts::view_model::{ContactsState, ContactsViewModel};
use postaci_core::session::DirectoryPhotos;
use postaci_core::strings::{text, S};
use std::rc::Rc;

/// The rows as shown, top to bottom: places in the state's `contacts`.
pub fn shown_order(state: &ContactsState) -> Vec<usize> {
    state.groups().into_iter().flat_map(|g| g.items).collect()
}

/// The row id of a place in the list.
pub fn row_id(index: usize) -> String {
    format!("contact-{index}")
}

#[component]
pub fn ContactList(contacts: Shared<ContactsViewModel>, state: Rc<ContactsState>, photos: Option<Shared<DirectoryPhotos>>) -> Element {
    let groups = state.groups();
    // Left out while nothing is selected (an empty id names no row).
    let active = state.selected.map(row_id);
    rsx! {
        // The scrolling area: the listbox with only its rows and letters, then "Daha fazla yükle" under it.
        div { class: "cl-scroll",
            div { id: "contact-list", class: "cl-list", role: "listbox", tabindex: "0", "aria-label": text(S::Contacts_ListPane),
                "aria-activedescendant": active,
                for group in groups {
                    if group.has_key() {
                        div { key: "letter-{group.key}", class: "cl-letter", role: "presentation", "{group.key}" }
                    }
                    for index in group.items {
                        ContactRow { key: "{index}", contacts: contacts.clone(), state: state.clone(), index, photos: photos.clone() }
                    }
                }
            }
            if state.has_more {
                div { class: "more-row",
                    button { class: "btn", disabled: state.is_loading,
                        onclick: { let c = contacts.clone(); move |_| { let c = c.clone(); spawn(async move { c.load_more().await }); } },
                        {text(S::Common_LoadMore)} }
                }
            }
        }
    }
}

#[component]
fn ContactRow(contacts: Shared<ContactsViewModel>, state: Rc<ContactsState>, index: usize, photos: Option<Shared<DirectoryPhotos>>) -> Element {
    let Some(item) = state.contacts.get(index) else { return rsx! {} };
    let selected = state.selected == Some(index);
    let (name, second) = (item.display_name(), item.second_line());
    rsx! {
        div { id: "{row_id(index)}", class: if selected { "cl-row on" } else { "cl-row" }, role: "option",
            "aria-selected": "{selected}", "aria-label": "{item.accessible_name()}",
            onclick: move |_| contacts.select(Some(index)),
            Avatar { name: name.clone(), color_key: item.avatar_key(), address: item.photo_address(), photos, size: 32 }
            div { class: "cl-text",
                span { class: "cl-name", "{name}" }
                if !second.is_empty() { span { class: "cl-second", "{second}" } }
            }
        }
    }
}
