//! The cards with more to them than a switch or a list; filled section by section.

use super::Ctx;
use dioxus::prelude::*;
use postaci_core::settings_page::layout::CardId;

pub fn control(_id: CardId, _label: &str, _ctx: &Ctx) -> Option<Element> {
    None
}

pub fn summary(_id: CardId, _ctx: &Ctx) -> Option<String> {
    None
}

pub fn description(_id: CardId, _ctx: &Ctx) -> Option<String> {
    None
}

/// A card drawn its own way (the account, the version); None: the usual card.
pub fn custom_card(_card: &postaci_core::settings_page::layout::Card, _ctx: &Ctx) -> Option<Element> {
    None
}

/// What an open expander shows under its inner cards (the shortcut list).
pub fn expander_body(_id: CardId, _ctx: &Ctx) -> Option<Element> {
    None
}

/// What a clickable card does.
pub fn click(_id: CardId, _ctx: &Ctx) -> Option<EventHandler<()>> {
    None
}

/// Above the section's cards (the auto replies' bars).
pub fn section_top(_section: postaci_core::settings_page::layout::Section, _ctx: &Ctx) -> Element {
    rsx! {}
}

/// Under the section's cards (the auto replies' save row).
pub fn section_bottom(_section: postaci_core::settings_page::layout::Section, _ctx: &Ctx) -> Element {
    rsx! {}
}
