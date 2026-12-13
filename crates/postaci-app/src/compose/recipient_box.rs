//! To, Cc or Bcc as pills (C# `RecipientBox`): an address becomes a pill when picked from the suggestions, ended
//! with ";" or Enter. A pill shows the person's initials on their color, one outside the organization a globe
//! instead; a pill with a MailTips warning (or text that is no address) is filled like the warnings bar. The field's
//! text in the view model stays the truth ("Ad <adres>; adres; still typing").

use crate::bind::use_model;
use crate::icons::Icon;
use crate::pages::Shared;
use dioxus::prelude::*;
use postaci_core::compose::recipients::RecipientField;
use postaci_core::compose::view_model::ComposeViewModel;
use postaci_core::format::avatar::{color_index, initials};
use postaci_core::strings::{text, S};
use postaci_ews::model::MailboxAddress;
use std::collections::HashSet;
use std::time::Duration;

/// How long typing pauses before the directory is asked (C# `RecipientBox.SuggestDelay`).
const SUGGEST_DELAY: Duration = Duration::from_millis(300);

/// Which of the message's recipient fields a box edits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecipientKind {
    To,
    Cc,
    Bcc,
}

impl RecipientKind {
    fn name(self) -> &'static str {
        match self {
            RecipientKind::To => "to",
            RecipientKind::Cc => "cc",
            RecipientKind::Bcc => "bcc",
        }
    }
}

fn write(compose: &ComposeViewModel, kind: RecipientKind, value: &str) {
    match kind {
        RecipientKind::To => compose.set_to(value),
        RecipientKind::Cc => compose.set_cc(value),
        RecipientKind::Bcc => compose.set_bcc(value),
    }
}

/// The box's state, shared by its handlers.
#[derive(Clone, Copy)]
struct Recipients {
    compose: CopyValue<Shared<ComposeViewModel>>,
    kind: RecipientKind,
    field: Signal<RecipientField>,
    /// What this box last wrote: anything else in the view model came from outside (a draft loaded).
    written: Signal<String>,
    /// Addresses whose name was asked from the directory.
    named: Signal<HashSet<String>>,
    suggestions: Signal<Vec<MailboxAddress>>,
    active: Signal<usize>,
    asked_at: Signal<u64>,
}

impl Recipients {
    fn compose(self) -> Shared<ComposeViewModel> {
        self.compose.read().clone()
    }

    fn save(mut self) {
        let value = self.field.peek().value();
        self.written.set(value.clone());
        write(&self.compose().0, self.kind, &value);
    }

    /// Every change goes to the view model; pills typed as bare addresses get the directory's name, once.
    fn changed(mut self) {
        self.save();
        let unnamed: Vec<String> = self
            .field
            .peek()
            .pills
            .iter()
            .filter(|p| p.needs_name())
            .map(|p| p.address.address.to_lowercase())
            .filter(|a| !self.named.peek().contains(a))
            .collect();
        for address in unnamed {
            self.named.write().insert(address.clone());
            let compose = self.compose();
            let mut field = self.field;
            spawn(async move {
                let Some(name) = compose.0.find_name(&address).await else { return };
                // A pill removed meanwhile is not there to name.
                if field.write().set_name(&address, &name) {
                    self.save();
                }
            });
        }
    }

    fn close(mut self) {
        self.asked_at += 1;
        self.suggestions.set(Vec::new());
    }

    fn pick(mut self, address: MailboxAddress) {
        self.field.write().add(address);
        self.close();
        self.changed();
    }

    /// The directory's people for what is typed, once typing pauses; the last asked wins and addresses already in
    /// the box are not offered again.
    fn suggest(mut self) {
        self.asked_at += 1;
        let asked = *self.asked_at.peek();
        let typed = self.field.peek().typing.clone();
        let compose = self.compose();
        spawn(async move {
            tokio::time::sleep(SUGGEST_DELAY).await;
            if *self.asked_at.peek() != asked {
                return;
            }
            let found = compose.0.suggest_recipients(&typed).await;
            if *self.asked_at.peek() != asked {
                return;
            }
            let present: HashSet<String> = self.field.peek().pills.iter().map(|p| p.address.address.to_lowercase()).collect();
            self.suggestions.set(found.into_iter().filter(|s| !present.contains(&s.address.to_lowercase())).collect());
            self.active.set(0);
        });
    }
}

#[component]
pub fn RecipientBox(
    compose: Shared<ComposeViewModel>,
    kind: RecipientKind,
    label: String,
    placeholder: Option<String>,
    trailing: Option<Element>,
) -> Element {
    let state = use_model(compose.0.state());
    let value = match kind {
        RecipientKind::To => state.to.clone(),
        RecipientKind::Cc => state.cc.clone(),
        RecipientKind::Bcc => state.bcc.clone(),
    };
    let mut field = use_signal(|| RecipientField::from_value(&value));
    let mut written = use_signal(|| value.clone());
    use_effect(use_reactive!(|value| {
        if value != *written.peek() {
            field.set(RecipientField::from_value(&value));
            written.set(value);
        }
    }));

    let compose = use_hook(|| CopyValue::new(compose.clone()));
    let b = Recipients {
        compose,
        kind,
        field,
        written,
        named: use_signal(HashSet::new),
        suggestions: use_signal(Vec::new),
        active: use_signal(|| 0),
        asked_at: use_signal(|| 0),
    };
    let (suggestions, mut active) = (b.suggestions, b.active);

    let mut shown = field.read().clone();
    shown.apply_marks(&state.recipient_marks);
    let input_id = format!("recipients-{}", kind.name());
    let list_id = format!("suggestions-{}", kind.name());
    let open = !suggestions.read().is_empty();
    let hint = placeholder.filter(|_| shown.pills.is_empty()).unwrap_or_default();
    let focus_input = {
        let id = input_id.clone();
        move |_| {
            document::eval(&format!("document.getElementById('{id}')?.focus();"));
        }
    };

    rsx! {
        div { class: "rbox",
            label { class: "rbox-label", r#for: "{input_id}", "{label}" }
            div { class: "rbox-field", onclick: focus_input,
                for (i, pill) in shown.pills.iter().enumerate() {
                    span { key: "{i}-{pill.address.address}",
                        class: if pill.has_warning() { "rcp warn" } else { "rcp" },
                        title: "{pill.address.address}",
                        onclick: move |e| e.stop_propagation(),
                        if pill.shows_initials() {
                            span { class: "av", "aria-hidden": "true",
                                style: {
                                    let n = color_index(&pill.address.address.to_lowercase());
                                    format!("background:var(--avatar-fill-{n});color:var(--avatar-text-{n})")
                                },
                                {initials(pill.address.display())}
                            }
                        } else if pill.is_external() {
                            Icon { name: "globe", size: 12 }
                        }
                        span { class: "rcp-name", "{pill.address.display()}" }
                        button { class: "rcp-x", "aria-label": "{text(S::Common_Remove)} {pill.address.display()}",
                            title: text(S::Common_Remove),
                            onclick: move |_| {
                                field.write().remove(i);
                                b.changed();
                            },
                            Icon { name: "x", size: 12 }
                        }
                    }
                }
                input { id: "{input_id}", class: "rbox-input", r#type: "text", value: "{shown.typing}", placeholder: "{hint}",
                    spellcheck: "false", autocomplete: "off", role: "combobox", "aria-label": "{label}",
                    "aria-autocomplete": "list", "aria-expanded": "{open}", "aria-controls": "{list_id}",
                    oninput: move |e| {
                        let before = field.peek().pills.len();
                        field.write().type_text(&e.value());
                        let made_pill = field.peek().pills.len() != before;
                        b.changed();
                        if made_pill || field.peek().typing.trim().is_empty() {
                            b.close();
                        } else {
                            b.suggest();
                        }
                    },
                    onkeydown: move |e: KeyboardEvent| {
                        let count = suggestions.peek().len();
                        match e.key() {
                            Key::ArrowDown if count > 0 => {
                                e.prevent_default();
                                let next = (*active.peek() + 1).min(count - 1);
                                active.set(next);
                            }
                            Key::ArrowUp if count > 0 => {
                                e.prevent_default();
                                let next = active.peek().saturating_sub(1);
                                active.set(next);
                            }
                            Key::Escape if count > 0 => {
                                e.stop_propagation();
                                b.close();
                            }
                            Key::Enter => {
                                if count > 0 {
                                    e.prevent_default();
                                    let chosen = suggestions.peek()[(*active.peek()).min(count - 1)].clone();
                                    b.pick(chosen);
                                } else if field.write().commit() {
                                    e.prevent_default();
                                    b.changed();
                                }
                            }
                            Key::Backspace if field.write().backspace() => b.changed(),
                            _ => {}
                        }
                    },
                    onblur: move |_| b.close(),
                }
            }
            if let Some(trailing) = trailing {
                div { class: "rbox-trailing", {trailing} }
            }
            if open {
                div { id: "{list_id}", class: "menu rbox-suggest", role: "listbox", "aria-label": "{label}",
                    for (i, s) in suggestions.read().iter().cloned().enumerate() {
                        button { key: "{s.address}", role: "option", "aria-selected": "{i == active()}", tabindex: "-1",
                            // Keeps the focus (and the list) in the box until the click lands.
                            onmousedown: move |e: MouseEvent| e.prevent_default(),
                            onclick: {
                                let s = s.clone();
                                move |_| b.pick(s.clone())
                            },
                            span { "{s.display()}" }
                            small { "{s.address}" }
                        }
                    }
                }
            }
        }
    }
}
