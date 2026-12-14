//! Recipients as pills (C# `RecipientBox`): To, Cc and Bcc of a new message, and a meeting's attendees. An address
//! becomes a pill when picked from the suggestions, ended with ";" or Enter. A pill shows the person's initials on
//! their color, one outside the organization a globe instead; a pill with a MailTips warning (or text that is no
//! address) is filled like the warnings bar. The field's text stays the truth ("Ad <adres>; adres; still typing"):
//! the box is given it and hands every change back.

use crate::icons::Icon;
use crate::pages::Shared;
use dioxus::prelude::*;
use postaci_core::calendar::view_model::CalendarViewModel;
use postaci_core::compose::recipients::{RecipientField, RecipientMark};
use postaci_core::compose::view_model::ComposeViewModel;
use postaci_core::format::avatar::{color_index, initials};
use postaci_core::strings::{text, S};
use postaci_ews::model::MailboxAddress;
use std::collections::{HashMap, HashSet};
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

/// How long typing pauses before the directory is asked (C# `RecipientBox.SuggestDelay`).
const SUGGEST_DELAY: Duration = Duration::from_millis(300);

/// Where a box's suggestions and names come from: the directory, through the page it is on.
pub trait RecipientSource: 'static {
    /// People for the name being typed last.
    fn suggest(&self, typed: String) -> Pin<Box<dyn Future<Output = Vec<MailboxAddress>>>>;
    /// The directory's name for an address typed bare.
    fn find_name(&self, address: String) -> Pin<Box<dyn Future<Output = Option<String>>>>;
}

impl RecipientSource for Shared<ComposeViewModel> {
    fn suggest(&self, typed: String) -> Pin<Box<dyn Future<Output = Vec<MailboxAddress>>>> {
        let compose = self.0.clone();
        Box::pin(async move { compose.suggest_recipients(&typed).await })
    }

    fn find_name(&self, address: String) -> Pin<Box<dyn Future<Output = Option<String>>>> {
        let compose = self.0.clone();
        Box::pin(async move { compose.find_name(&address).await })
    }
}

impl RecipientSource for CalendarViewModel {
    fn suggest(&self, typed: String) -> Pin<Box<dyn Future<Output = Vec<MailboxAddress>>>> {
        let calendar = self.clone();
        Box::pin(async move { calendar.suggest_attendees(&typed).await })
    }

    fn find_name(&self, address: String) -> Pin<Box<dyn Future<Output = Option<String>>>> {
        let calendar = self.clone();
        Box::pin(async move { calendar.find_name(&address).await })
    }
}

/// A box's source, kept by the page so the box sees the same one each time it is drawn.
pub fn source_of(source: impl RecipientSource) -> Shared<dyn RecipientSource> {
    Shared(Arc::new(source) as Arc<dyn RecipientSource>)
}

/// The box's state, shared by its handlers.
#[derive(Clone, Copy)]
struct Recipients {
    source: CopyValue<Shared<dyn RecipientSource>>,
    on_change: EventHandler<String>,
    field: Signal<RecipientField>,
    /// What this box last handed back: any other value given came from outside (a draft loaded).
    written: Signal<String>,
    /// Addresses whose name was asked from the directory.
    named: Signal<HashSet<String>>,
    suggestions: Signal<Vec<MailboxAddress>>,
    active: Signal<usize>,
    asked_at: Signal<u64>,
}

impl Recipients {
    fn source(self) -> Shared<dyn RecipientSource> {
        self.source.read().clone()
    }

    fn save(mut self) {
        let value = self.field.peek().value();
        self.written.set(value.clone());
        self.on_change.call(value);
    }

    /// Every change is handed back; pills typed as bare addresses get the directory's name, once.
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
            let source = self.source();
            let mut field = self.field;
            spawn(async move {
                let Some(name) = source.0.find_name(address.clone()).await else { return };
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
        let source = self.source();
        spawn(async move {
            tokio::time::sleep(SUGGEST_DELAY).await;
            if *self.asked_at.peek() != asked {
                return;
            }
            let found = source.0.suggest(typed).await;
            if *self.asked_at.peek() != asked {
                return;
            }
            let present: HashSet<String> = self.field.peek().pills.iter().map(|p| p.address.address.to_lowercase()).collect();
            self.suggestions.set(found.into_iter().filter(|s| !present.contains(&s.address.to_lowercase())).collect());
            self.active.set(0);
        });
    }
}

/// `value` is the field's text, `on_change` gets each change; `marks` are the MailTips marks by address (none for
/// attendees); `id` names the input ("to", "attendees").
#[component]
pub fn RecipientBox(
    source: Shared<dyn RecipientSource>,
    value: String,
    on_change: EventHandler<String>,
    marks: HashMap<String, RecipientMark>,
    id: String,
    label: String,
    placeholder: Option<String>,
    trailing: Option<Element>,
    /// A pill's name opens the person's card: the address and the id of the element it opens under.
    on_pill_open: Option<EventHandler<(MailboxAddress, String)>>,
) -> Element {
    let mut field = use_signal(|| RecipientField::from_value(&value));
    let mut written = use_signal(|| value.clone());
    use_effect(use_reactive!(|value| {
        if value != *written.peek() {
            field.set(RecipientField::from_value(&value));
            written.set(value);
        }
    }));

    let source = use_hook(|| CopyValue::new(source.clone()));
    let b = Recipients {
        source,
        on_change,
        field,
        written,
        named: use_signal(HashSet::new),
        suggestions: use_signal(Vec::new),
        active: use_signal(|| 0),
        asked_at: use_signal(|| 0),
    };
    let (suggestions, mut active) = (b.suggestions, b.active);

    let mut shown = field.read().clone();
    shown.apply_marks(&marks);
    let input_id = format!("recipients-{id}");
    let list_id = format!("suggestions-{id}");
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
                        if let Some(open) = on_pill_open {
                            button { class: "rcp-name link", id: "pill-{id}-{i}", r#type: "button",
                                onclick: {
                                    let (address, anchor) = (pill.address.clone(), format!("pill-{id}-{i}"));
                                    move |_| open.call((address.clone(), anchor.clone()))
                                },
                                "{pill.address.display()}"
                            }
                        } else {
                            span { class: "rcp-name", "{pill.address.display()}" }
                        }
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
                            // An Enter that makes a pill goes no further (a dialog's Enter is its primary button).
                            Key::Enter => {
                                if count > 0 {
                                    e.prevent_default();
                                    e.stop_propagation();
                                    let chosen = suggestions.peek()[(*active.peek()).min(count - 1)].clone();
                                    b.pick(chosen);
                                } else if field.write().commit() {
                                    e.prevent_default();
                                    e.stop_propagation();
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
