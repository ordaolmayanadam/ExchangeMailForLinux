//! The contact dialog (C# `ContactDialog`): a new contact or one of yours, 460 px, in three groups further apart than
//! the fields within them — the name (after the initials the contact will have), the ways to reach the person, the
//! work. Kaydet waits for a first or last name; while it writes, the dialog stays with Kaydet, İptal and Esc locked,
//! and a failure shows in its own error strip.

use crate::icons::Icon;
use crate::pages::Shared;
use dioxus::prelude::*;
use postaci_core::contacts::form::ContactForm;
use postaci_core::contacts::view_model::{ContactSource, ContactsState, ContactsViewModel};
use postaci_core::format::avatar::{color_index, initials};
use postaci_core::strings::{text, S};
use postaci_ews::model::{ContactInfo, MailboxAddress};

/// Which of the form's fields an input edits.
#[derive(Clone, Copy, PartialEq)]
enum Field {
    GivenName,
    Surname,
    Email,
    BusinessPhone,
    MobilePhone,
    Company,
    JobTitle,
    Department,
}

impl Field {
    fn label(self) -> &'static str {
        text(match self {
            Field::GivenName => S::Contacts_GivenName,
            Field::Surname => S::Contacts_Surname,
            Field::Email => S::Common_Email,
            Field::BusinessPhone => S::Contacts_BusinessPhone,
            Field::MobilePhone => S::Contacts_MobilePhone,
            Field::Company => S::Contacts_Company,
            Field::JobTitle => S::Contacts_JobTitle,
            Field::Department => S::Contacts_Department,
        })
    }

    fn id(self) -> &'static str {
        match self {
            Field::GivenName => "ctd-given",
            Field::Surname => "ctd-surname",
            Field::Email => "ctd-email",
            Field::BusinessPhone => "ctd-business",
            Field::MobilePhone => "ctd-mobile",
            Field::Company => "ctd-company",
            Field::JobTitle => "ctd-title-field",
            Field::Department => "ctd-department",
        }
    }

    fn of(self, f: &mut ContactForm) -> &mut String {
        match self {
            Field::GivenName => &mut f.given_name,
            Field::Surname => &mut f.surname,
            Field::Email => &mut f.email,
            Field::BusinessPhone => &mut f.business_phone,
            Field::MobilePhone => &mut f.mobile_phone,
            Field::Company => &mut f.company,
            Field::JobTitle => &mut f.job_title,
            Field::Department => &mut f.department,
        }
    }
}

#[component]
pub fn ContactDialog(
    contacts: Shared<ContactsViewModel>,
    /// The contact being edited, as it was when the dialog opened; none for a new contact.
    editing: Option<ContactInfo>,
    /// The person a new contact is for ("Kişilerime ekle" on a person card).
    #[props(default)]
    person: Option<MailboxAddress>,
    on_close: EventHandler<()>,
    /// An error to open with, for the preview.
    #[props(default)]
    error: Option<String>,
) -> Element {
    let mut form = use_signal(|| {
        let mut form = match (&editing, &person) {
            (Some(contact), _) => ContactForm::edit(contact),
            (None, Some(person)) => ContactForm::for_person(person),
            (None, None) => ContactForm::new(),
        };
        form.error = error.clone();
        form
    });
    let mut in_flight = use_signal(|| false);
    let f = form.read().clone();
    let (name, key) = f.preview();
    let can_save = f.can_save();

    // Added from a card, the list stays on what it shows.
    let from_card = person.is_some();
    // Saved to the contact the dialog opened on, by its id: the list may reload while the dialog is open.
    let target = editing.as_ref().map(|c| c.item_id.clone());
    let mut save = {
        let contacts = contacts.clone();
        move || {
            if *in_flight.peek() {
                return;
            }
            let Some(built) = form.write().build() else { return };
            let c = contacts.0.as_ref().clone();
            in_flight.set(true);
            let target = target.clone();
            spawn(async move {
                let saved = match target {
                    Some(Some(id)) => c.update(&id, built).await,
                    Some(None) => false,
                    None => {
                        // A new contact is one of yours: the list goes there first (C# `SourceIndex = 0`).
                        if !from_card && c.state().read(ContactsState::is_directory) {
                            c.set_source(ContactSource::Mine).await;
                        }
                        c.create(built).await
                    }
                };
                in_flight.set(false);
                if saved {
                    on_close.call(());
                } else {
                    form.write().error = c.state().read(|s| s.error_message.clone());
                }
            });
        }
    };
    let mut save_key = save.clone();
    let mut input = move |field: Field, value: String| {
        let typed = form.peek().clone();
        let mut next = typed;
        *field.of(&mut next) = value;
        if matches!(field, Field::GivenName | Field::Surname | Field::Email) {
            next.name_typed();
        }
        form.set(next);
    };
    let field = move |field: Field| {
        let value = field.of(&mut form.peek().clone()).clone();
        rsx! {
            label { class: "field",
                span { class: "field-label", {field.label()} }
                input { id: field.id(), r#type: if field == Field::Email { "email" } else { "text" }, value: "{value}", autocomplete: "off",
                    spellcheck: "false", disabled: in_flight(),
                    onmounted: move |e| async move {
                        if field == Field::GivenName {
                            let _ = e.set_focus(true).await;
                        }
                    },
                    oninput: move |e: FormEvent| input(field, e.value()) }
            }
        }
    };
    let n = color_index(&key.to_lowercase());
    rsx! {
        div { class: "scrim",
            div { id: "contact-dialog", class: "dialog ctd", role: "dialog", "aria-modal": "true", "aria-labelledby": "ctd-title",
                // Nothing reaches the page while the dialog is open (Ctrl+N, Ctrl+Z, F6).
                onkeydown: move |e: KeyboardEvent| {
                    e.stop_propagation();
                    match e.key() {
                        Key::Escape if !in_flight() => on_close.call(()),
                        Key::Enter if can_save && !in_flight() => {
                            e.prevent_default();
                            save_key();
                        }
                        _ => {}
                    }
                },
                h2 { id: "ctd-title", {f.title()} }
                div { class: "ctd-body",
                    div { class: "ctd-names",
                        // The initials as the contact will have them in the list.
                        span { class: "av ctd-preview", "aria-hidden": "true", style: "background:var(--avatar-fill-{n});color:var(--avatar-text-{n})",
                            if name.is_empty() { Icon { name: "user", size: 22 } } else { {initials(&name)} }
                        }
                        div { class: "ctd-group", {field(Field::GivenName)} {field(Field::Surname)} }
                    }
                    div { class: "ctd-group",
                        {field(Field::Email)}
                        div { class: "ctd-pair", {field(Field::BusinessPhone)} {field(Field::MobilePhone)} }
                    }
                    div { class: "ctd-group",
                        {field(Field::Company)}
                        div { class: "ctd-pair", {field(Field::JobTitle)} {field(Field::Department)} }
                    }
                    if let Some(error) = &f.error {
                        div { class: "bar error", role: "alert", "{error}" }
                    }
                }
                div { class: "dialog-buttons",
                    button { class: "btn accent", disabled: !can_save || in_flight(), onclick: move |_| save(), {text(S::Common_Save)} }
                    button { class: "btn", disabled: in_flight(), onclick: move |_| on_close.call(()),
                        onkeydown: move |e: KeyboardEvent| if e.key() == Key::Enter { e.stop_propagation() }, {text(S::Common_Cancel)} }
                }
            }
        }
    }
}
