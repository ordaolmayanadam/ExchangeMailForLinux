//! "“Kemal Aksoy” silindi · Geri al" (C# `Controls/UndoBar.xaml`): after a delete or a move, for a few seconds, what
//! was done and Undo (Ctrl+Z on the page). The view model takes the offer away when its time is up.

use crate::bind::use_model;
use crate::icons::Icon;
use crate::pages::Shared;
use dioxus::prelude::*;
use postaci_core::mail::main::MainViewModel;
use postaci_core::strings::{text, S};

#[component]
pub fn UndoBar(mail: Shared<MainViewModel>) -> Element {
    let state = use_model(mail.state());
    let Some(offer) = &state.undo else { return rsx! {} };
    rsx! {
        div { class: "undo", role: "status", "aria-live": "polite",
            span { class: "undo-ok", Icon { name: "check", size: 14 } }
            span { class: "grow", "{offer.text}" }
            button { onclick: move |_| { let m = mail.clone(); spawn(async move { m.undo().await }); }, {text(S::Mail_Undo)} }
        }
    }
}
