//! The calendar's own question (C# `Dialogs.AskScopeAsync`), in the look of the page's yes/no question.

use dioxus::prelude::*;
use postaci_core::calendar::view_model::RecurrenceScope;
use postaci_core::strings::{text, S};

/// "Yalnızca bu mu, tüm seri mi?" (C# `Dialogs.AskScopeAsync`): this occurrence (the default), the whole series, or
/// Cancel; Esc and a click outside cancel.
#[component]
pub fn ScopeDialog(title: String, question: String, on_answer: EventHandler<Option<RecurrenceScope>>) -> Element {
    rsx! {
        div { class: "scrim", onclick: move |_| on_answer.call(None),
            div { class: "dialog", role: "dialog", "aria-modal": "true", "aria-labelledby": "scope-title", "aria-describedby": "scope-text",
                onclick: move |e: MouseEvent| e.stop_propagation(),
                onkeydown: move |e: KeyboardEvent| {
                    e.stop_propagation();
                    if e.key() == Key::Escape {
                        on_answer.call(None);
                    }
                },
                h2 { id: "scope-title", "{title}" }
                p { id: "scope-text", "{question}" }
                div { class: "dialog-buttons",
                    button { class: "btn accent", onmounted: move |e| async move { let _ = e.set_focus(true).await; },
                        onclick: move |_| on_answer.call(Some(RecurrenceScope::Occurrence)), {text(S::Calendar_ThisOccurrence)} }
                    button { class: "btn", onclick: move |_| on_answer.call(Some(RecurrenceScope::Series)), {text(S::Calendar_WholeSeries)} }
                    button { class: "btn", onclick: move |_| on_answer.call(None), {text(S::Common_Cancel)} }
                }
            }
        }
    }
}
