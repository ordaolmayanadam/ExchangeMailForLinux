//! "“Kemal Aksoy” silindi · Geri al" (C# `Controls/UndoBar.xaml`): after a delete or a move, for a few seconds, what
//! was done and Undo (Ctrl+Z on the page). The view model takes the offer away when its time is up. The mail list and
//! the Contacts page show the same bar.

use crate::icons::Icon;
use dioxus::prelude::*;
use postaci_core::mail::undo::UndoOffer;
use postaci_core::strings::{text, S};

#[component]
pub fn UndoBar(offer: Option<UndoOffer>, on_undo: EventHandler<()>) -> Element {
    let Some(offer) = offer else { return rsx! {} };
    rsx! {
        div { class: "undo", role: "status", "aria-live": "polite",
            span { class: "undo-ok", Icon { name: "check", size: 14 } }
            span { class: "grow", "{offer.text}" }
            button { onclick: move |_| on_undo.call(()), {text(S::Mail_Undo)} }
        }
    }
}
