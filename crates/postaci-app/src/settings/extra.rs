//! The cards with more to them than a switch or a list, by section.

use super::Ctx;
use dioxus::prelude::*;
use postaci_core::settings_page::layout::{Card, CardId, Section};

pub fn control(id: CardId, label: &str, ctx: &Ctx) -> Option<Element> {
    Some(match id {
        CardId::MarkRead => super::mail::mark_read(label, ctx),
        CardId::QuietRange => super::mail::quiet_range(label, ctx),
        CardId::Signature => rsx! { super::mail::SignatureEditor { settings: ctx.settings.clone() } },
        CardId::MeetingHosts => super::calendar::meeting_hosts(ctx),
        CardId::AgentCommand => rsx! { super::calendar::AgentCommand {} },
        CardId::Password => return super::account::password(ctx),
        CardId::Server => super::account::server(ctx),
        CardId::SendAutoReplies | CardId::OnlyDuringRange | CardId::ReplyExternal => return super::auto_replies::switch(id, label, ctx),
        CardId::AutoReplyRange => super::auto_replies::range(ctx),
        CardId::ColorSet => rsx! { super::color_set::ColorSetBox { colors: ctx.colors.clone(), dark: ctx.dark } },
        CardId::ColorSetEditor => rsx! { super::color_set::ColorSetPanel { colors: ctx.colors.clone(), dark: ctx.dark } },
        CardId::InterfaceSample => super::fonts::interface(ctx),
        CardId::ReadingSample => super::fonts::reading(ctx),
        CardId::ComposeSample => super::fonts::compose(ctx),
        CardId::InternalReply => super::auto_replies::internal_reply(ctx),
        CardId::ExternalReply => super::auto_replies::external_reply(ctx),
        _ => return None,
    })
}

pub fn summary(_id: CardId, _ctx: &Ctx) -> Option<String> {
    None
}

pub fn description(id: CardId, ctx: &Ctx) -> Option<String> {
    match id {
        CardId::Password => Some(ctx.settings.password_description().to_owned()),
        CardId::SendAutoReplies => Some(super::auto_replies::status(ctx)).filter(|s| !s.is_empty()),
        _ => None,
    }
}

/// A card drawn its own way (the account, the version); None: the usual card.
pub fn custom_card(card: &Card, ctx: &Ctx) -> Option<Element> {
    Some(match card.id {
        CardId::Account => rsx! { super::account::AccountCard { settings: ctx.settings.clone() } },
        CardId::About => super::about::about_card(),
        _ => return None,
    })
}

/// What an open expander shows under its inner cards (the shortcut list).
pub fn expander_body(id: CardId, _ctx: &Ctx) -> Option<Element> {
    match id {
        CardId::Shortcuts => Some(super::application::shortcut_list()),
        _ => None,
    }
}

/// What a clickable card does.
pub fn click(id: CardId, _ctx: &Ctx) -> Option<EventHandler<()>> {
    match id {
        CardId::OpenDiagnostics => Some(EventHandler::new(|_| super::about::open_diagnostics())),
        _ => None,
    }
}

/// Above the section's cards (the auto replies' bars).
pub fn section_top(_section: Section, _ctx: &Ctx) -> Element {
    rsx! {}
}

/// Under the section's cards (the auto replies' save row).
pub fn section_bottom(section: Section, ctx: &Ctx) -> Element {
    match section {
        Section::AutoReplies => rsx! { super::auto_replies::SaveRow { auto_reply: ctx.auto_reply.clone() } },
        _ => rsx! {},
    }
}

/// An expander that opens with its switch; None: opened by a click.
pub fn opened_by_switch(id: CardId, ctx: &Ctx) -> Option<bool> {
    if id == CardId::Agents {
        return Some(ctx.prefs.share_calendar_agents);
    }
    super::auto_replies::opened_by_switch(id, ctx)
}
