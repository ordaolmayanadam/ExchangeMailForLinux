//! The Contacts page (C# `ContactsPage.xaml`): on the left "Yeni kişi", your contacts or the directory, the search box,
//! the list, Undo and the count; on the right the selected contact. The list column is 400 px (320–900) and keeps
//! the width it is dragged to.

use super::card::CardActions;
use super::detail::ContactDetail;
use super::dialog::ContactDialog;
use super::list::{row_id, shown_order, ContactList};
use crate::bind::use_model;
use crate::icons::Icon;
use crate::mail::columns::{self, Column};
use crate::mail::undo_bar::UndoBar;
use crate::mail::Splitter;
use crate::pages::Shared;
use crate::shortcuts::{self, ContactsCommand, Focus, KeyPress};
use dioxus::prelude::*;
use postaci_core::contacts::view_model::{ContactSource, ContactsViewModel};
use postaci_core::session::DirectoryPhotos;
use postaci_core::strings::{text, S};
use postaci_ews::model::ContactInfo;

pub const LIST: Column = Column { default: 400.0, min: 320.0, max: 900.0 };

/// What the contact dialog opens on: a new contact, or this contact (as it was when Düzenle was pressed).
#[derive(Debug, Clone, PartialEq)]
pub enum ContactDialogFor {
    New,
    Edit(Box<ContactInfo>),
}

/// Asked for from outside the page (the command palette): the page opens its dialog on a new contact.
#[derive(Clone, Copy)]
pub struct NewContactAsked(pub Signal<bool>);

#[component]
pub fn ContactsPage(contacts: Shared<ContactsViewModel>, photos: Option<Shared<DirectoryPhotos>>, actions: CardActions) -> Element {
    let state = use_model(contacts.state());
    let prefs = use_model(&contacts.session().preferences);
    let mut focus = use_signal(|| Focus::Other);
    let mut dialog = use_signal(|| Option::<ContactDialogFor>::None);
    let asked = try_use_context::<NewContactAsked>();
    use_effect(move || {
        if let Some(NewContactAsked(mut asked)) = asked
            && asked()
        {
            asked.set(false);
            dialog.set(Some(ContactDialogFor::New));
        }
    });
    use_hook(|| {
        let opened = contacts.clone();
        spawn(async move { opened.initialize().await });
    });

    let mut list_w = use_signal(|| LIST.restored(prefs.contacts_list_pane_width));
    let mut drag = use_signal(|| Option::<(f64, f64)>::None);
    let save_width = {
        let contacts = contacts.clone();
        move |w: f64| contacts.session().preferences.update(|p| p.contacts_list_pane_width = LIST.to_saved(w))
    };
    let save_drag = save_width.clone();

    let on_key = {
        let contacts = contacts.clone();
        let state = state.clone();
        move |e: KeyboardEvent| {
            let key = e.key().to_string();
            let mods = e.modifiers();
            let press = KeyPress { key: &key, ctrl: mods.ctrl(), shift: mods.shift(), alt: mods.alt() };
            let Some(command) = shortcuts::contacts(press, focus()) else { return };
            match command {
                ContactsCommand::NewContact => dialog.set(Some(ContactDialogFor::New)),
                ContactsCommand::Undo if state.undo.is_some() => {
                    let c = contacts.clone();
                    spawn(async move { c.undo().await });
                }
                ContactsCommand::Previous | ContactsCommand::Next => {
                    let order = shown_order(&state);
                    let at = state.selected.and_then(|s| order.iter().position(|&i| i == s));
                    let next = match (command, at) {
                        (ContactsCommand::Next, Some(at)) => order.get(at + 1).copied(),
                        (ContactsCommand::Next, None) => order.first().copied(),
                        (_, Some(at)) => at.checked_sub(1).and_then(|p| order.get(p).copied()),
                        (_, None) => order.last().copied(),
                    };
                    let Some(next) = next else { return };
                    contacts.select(Some(next));
                    document::eval(&format!("document.getElementById('{}')?.scrollIntoView({{block:'nearest'}});", row_id(next)));
                }
                _ => return,
            }
            e.prevent_default();
            e.stop_propagation();
        }
    };

    let source = state.source;
    let pick = |to: ContactSource| {
        let contacts = contacts.clone();
        move |_| {
            let c = contacts.clone();
            spawn(async move { c.set_source(to).await });
        }
    };
    let search = {
        let contacts = contacts.clone();
        move || {
            let c = contacts.clone();
            spawn(async move { c.search().await });
        }
    };
    let search_on_enter = search.clone();
    let columns_style = format!("grid-template-columns:{}px var(--gap) minmax(360px,1fr)", list_w());
    let selected = state.selected_item().map(|c| c.contact.clone());
    let open_dialog = dialog().map(|open| match open {
        ContactDialogFor::New => ("new".to_owned(), None),
        ContactDialogFor::Edit(c) => (format!("edit-{}", c.item_id.as_ref().map_or("", |i| i.id.as_str())), Some(*c)),
    });
    rsx! {
        div { class: "contacts-page", style: "{columns_style}", onkeydown: on_key,
            onfocusin: move |_| {
                spawn(async move {
                    let mut eval = document::eval(
                        "const a = document.activeElement;
                         dioxus.send(!a ? 'other' : a.id === 'contact-list' ? 'list'
                           : (a.tagName === 'INPUT' || a.tagName === 'TEXTAREA' || a.isContentEditable) ? 'text' : 'other');",
                    );
                    if let Ok(at) = eval.recv::<String>().await {
                        focus.set(match at.as_str() { "list" => Focus::List, "text" => Focus::Text, _ => Focus::Other });
                    }
                });
            },
            section { class: "pane contacts-list", "data-pane": "list", "aria-label": text(S::Contacts_ListPane),
                div { class: "cl-top",
                    div { class: "cl-new-line",
                        button { class: "btn accent", title: text(S::Contacts_NewTooltip), "aria-label": text(S::Contacts_New),
                            onclick: move |_| dialog.set(Some(ContactDialogFor::New)),
                            Icon { name: "plus", size: 14 } span { {text(S::Contacts_New)} } }
                        if state.is_loading { span { class: "spinner", role: "progressbar" } }
                    }
                    div { class: "seg cl-source", role: "radiogroup", "aria-label": text(S::Contacts_Source),
                        button { role: "radio", "aria-checked": "{source == ContactSource::Mine}", onclick: pick(ContactSource::Mine),
                            {text(S::Contacts_Mine)} }
                        button { role: "radio", "aria-checked": "{source == ContactSource::Directory}", onclick: pick(ContactSource::Directory),
                            {text(S::Contacts_Directory)} }
                    }
                    div { class: "search",
                        input { id: "contacts-search", r#type: "search", placeholder: state.search_placeholder(),
                            "aria-label": state.search_placeholder(), autocomplete: "off", spellcheck: "false",
                            value: "{state.search_text}",
                            oninput: { let c = contacts.clone(); move |e: FormEvent| c.set_search_text(&e.value()) },
                            onkeydown: move |e: KeyboardEvent| {
                                if e.key() == Key::Enter {
                                    e.prevent_default();
                                    search_on_enter();
                                }
                            } }
                        button { class: "search-btn", title: text(S::Search_Go), "aria-label": text(S::Search_Go), onclick: move |_| search(),
                            Icon { name: "search", size: 16 } }
                    }
                    if state.is_directory() {
                        p { class: "cl-hint", {text(S::Contacts_DirectorySearchHint)} }
                    }
                }
                if let Some(error) = &state.error_message {
                    div { class: "bar error list-error", role: "alert",
                        Icon { name: "triangle-alert", size: 16 }
                        span { class: "grow", "{error}" }
                        button { class: "icon-btn", title: text(S::Common_Close), "aria-label": text(S::Common_Close),
                            onclick: { let c = contacts.clone(); move |_| c.dismiss_error() }, Icon { name: "x", size: 14 } }
                    }
                }
                div { class: "list-body",
                    if state.is_empty() {
                        div { class: "empty",
                            span { class: "empty-tile", Icon { name: "users", size: 26 } }
                            span { class: "muted", "{state.empty_text()}" }
                        }
                    } else {
                        ContactList { contacts: contacts.clone(), state: state.clone(), photos: photos.clone() }
                    }
                }
                div { class: "list-foot",
                    UndoBar { offer: state.undo.clone(),
                        on_undo: { let c = contacts.clone(); move |_| { let c = c.clone(); spawn(async move { c.undo().await }); } } }
                    if !state.status_text.is_empty() {
                        div { class: "status", "{state.status_text}" }
                    }
                }
            }
            Splitter { column: LIST, width: list_w, label: text(S::Common_ResizeColumn),
                on_start: move |x| drag.set(Some((x, *list_w.peek()))),
                on_saved: save_width }
            section { class: "pane contacts-detail", "data-pane": "detail", "aria-label": text(S::Contacts_DetailPane),
                ContactDetail { contacts: contacts.clone(), state: state.clone(), photos: photos.clone(), actions,
                    on_edit: move |_| {
                        if let Some(contact) = selected.clone() {
                            dialog.set(Some(ContactDialogFor::Edit(Box::new(contact))));
                        }
                    } }
            }
            if let Some((key, editing)) = open_dialog {
                ContactDialog { key: "{key}", contacts: contacts.clone(), editing,
                    on_close: move |_| {
                        dialog.set(None);
                        // Back to the list (as a ContentDialog gives the focus back), so its keys work without a click.
                        document::eval("(document.getElementById('contact-list') || document.querySelector('.contacts-list .btn.accent'))?.focus();");
                    } }
            }
            if let Some((start_x, start_w)) = drag() {
                div { class: "drag-cover",
                    onmousemove: move |e: MouseEvent| {
                        list_w.set(columns::clamp_width(start_w + e.client_coordinates().x - start_x, LIST.min, LIST.max));
                    },
                    onmouseup: move |_| {
                        drag.set(None);
                        save_drag(*list_w.peek());
                    },
                }
            }
        }
    }
}
