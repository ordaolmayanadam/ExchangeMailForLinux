//! The compose window's dialogs (C# `ContentDialog`s of `HtmlEditor` and `ComposeWindow`): the link box and the
//! questions with two answers and Cancel (a forgotten attachment, closing with changes).

use dioxus::prelude::*;
use postaci_core::strings::{text, S};

/// The answer to a [`ChoiceDialog`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Choice {
    Primary,
    Secondary,
    Cancel,
}

/// A question with a first answer (the default: Enter), maybe a second, and Cancel (Escape).
#[component]
pub fn ChoiceDialog(title: String, question: String, primary: String, secondary: Option<String>, on_answer: EventHandler<Choice>) -> Element {
    rsx! {
        div { class: "scrim",
            div { class: "dialog", role: "alertdialog", "aria-modal": "true", "aria-labelledby": "choice-title",
                "aria-describedby": "choice-text",
                onkeydown: move |e: KeyboardEvent| {
                    e.stop_propagation();
                    if e.key() == Key::Escape {
                        on_answer.call(Choice::Cancel);
                    }
                },
                h2 { id: "choice-title", "{title}" }
                p { id: "choice-text", "{question}" }
                div { class: "dialog-buttons",
                    // Focused first, so Enter gives the first answer, as the default button on Windows.
                    button { class: "btn accent", onmounted: move |e| async move { let _ = e.set_focus(true).await; },
                        onclick: move |_| on_answer.call(Choice::Primary), "{primary}" }
                    if let Some(secondary) = secondary {
                        button { class: "btn", onclick: move |_| on_answer.call(Choice::Secondary), "{secondary}" }
                    }
                    button { class: "btn", onclick: move |_| on_answer.call(Choice::Cancel), {text(S::Common_Cancel)} }
                }
            }
        }
    }
}

/// The link box: an address typed (none when cancelled). Enter inserts, Escape cancels.
#[component]
pub fn LinkDialog(on_answer: EventHandler<Option<String>>) -> Element {
    let mut typed = use_signal(String::new);
    rsx! {
        div { class: "scrim",
            div { class: "dialog", role: "dialog", "aria-modal": "true", "aria-labelledby": "link-title",
                onkeydown: move |e: KeyboardEvent| {
                    e.stop_propagation();
                    match e.key() {
                        Key::Escape => on_answer.call(None),
                        Key::Enter => {
                            e.prevent_default();
                            on_answer.call(Some(typed.peek().clone()));
                        }
                        _ => {}
                    }
                },
                h2 { id: "link-title", {text(S::Editor_InsertLink)} }
                label { class: "field link-field",
                    input { r#type: "url", placeholder: "https://", value: "{typed}", "aria-labelledby": "link-title",
                        spellcheck: "false",
                        onmounted: move |e| async move { let _ = e.set_focus(true).await; },
                        oninput: move |e| typed.set(e.value()) }
                }
                div { class: "dialog-buttons",
                    button { class: "btn accent", onclick: move |_| on_answer.call(Some(typed.peek().clone())), {text(S::Editor_Insert)} }
                    button { class: "btn", onclick: move |_| on_answer.call(None), {text(S::Common_Cancel)} }
                }
            }
        }
    }
}
