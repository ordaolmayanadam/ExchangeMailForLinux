//! The Auto replies section (C# `SettingsPage.xaml` AutoRepliesSection): the switch with what the server has, the
//! range and the outside reply opening with their own switches, the texts always editable (a reply can be written
//! first and turned on later). Nothing reaches the server before "Kaydet".

use super::cards::{BarKind, InfoBar, Toggle};
use super::Ctx;
use crate::calendar::fields::{DateBox, TimeSelect};
use crate::pages::Shared;
use chrono::{NaiveTime, Timelike};
use dioxus::prelude::*;
use postaci_core::auto_reply::{AutoReplyForm, AutoReplyViewModel};
use postaci_core::settings_page::layout::CardId;
use postaci_core::strings::{text, S};

fn form(ctx: &Ctx) -> AutoReplyForm {
    ctx.auto_reply.state().read(|s| s.form.clone())
}

/// The expanders that open with their switch (C# `IsExpanded` bound to it).
pub fn opened_by_switch(id: CardId, ctx: &Ctx) -> Option<bool> {
    match id {
        CardId::OnlyDuringRange => Some(form(ctx).is_scheduled),
        CardId::ReplyExternal => Some(form(ctx).reply_to_external),
        _ => None,
    }
}

pub fn status(ctx: &Ctx) -> String {
    ctx.auto_reply.status_text()
}

/// The switches at the cards' right.
pub fn switch(id: CardId, label: &str, ctx: &Ctx) -> Option<Element> {
    let f = form(ctx);
    let vm = ctx.auto_reply.clone();
    let (on, set): (bool, fn(&mut AutoReplyForm, bool)) = match id {
        CardId::SendAutoReplies => (f.is_enabled, |f, v| f.is_enabled = v),
        CardId::OnlyDuringRange => (f.is_scheduled, |f, v| f.is_scheduled = v),
        CardId::ReplyExternal => (f.reply_to_external, |f, v| f.reply_to_external = v),
        _ => return None,
    };
    Some(rsx! { Toggle { label: label.to_owned(), on, on_change: move |v| vm.edit(|f| set(f, v)) } })
}

/// Every half hour, and the form's time when it is not one.
fn half_hours(also: &[NaiveTime]) -> Vec<NaiveTime> {
    let mut times: Vec<NaiveTime> = (0..48).filter_map(|h| NaiveTime::from_hms_opt(h / 2, (h % 2) * 30, 0)).collect();
    for t in also {
        let t = t.with_second(0).unwrap_or(*t);
        if !times.contains(&t) {
            times.push(t);
        }
    }
    times.sort();
    times
}

/// Start and end on two rows: a date and a time each.
pub fn range(ctx: &Ctx) -> Element {
    let f = form(ctx);
    let times = half_hours(&[f.start_time, f.end_time]);
    let vm = ctx.auto_reply.clone();
    let (a, b, c, d) = (vm.clone(), vm.clone(), vm.clone(), vm);
    rsx! {
        div { class: "ar-range",
            span { {text(S::Common_Start)} }
            DateBox { value: f.start_date, label: text(S::Common_Start).to_owned(), disabled: false, on_change: move |day| a.edit(|f| f.start_date = day) }
            TimeSelect { value: f.start_time, options: times.clone(), label: text(S::Common_Time).to_owned(), on_change: move |t| b.edit(|f| f.start_time = t) }
            span { {text(S::Common_End)} }
            DateBox { value: f.end_date, label: text(S::Common_End).to_owned(), disabled: false, on_change: move |day| c.edit(|f| f.end_date = day) }
            TimeSelect { value: f.end_time, options: times, label: text(S::Common_Time).to_owned(), on_change: move |t| d.edit(|f| f.end_time = t) }
        }
    }
}

pub fn internal_reply(ctx: &Ctx) -> Element {
    let vm = ctx.auto_reply.clone();
    let value = form(ctx).internal_message;
    rsx! {
        textarea { class: "set-area", "aria-label": text(S::Settings_InternalReply), placeholder: text(S::Settings_InternalReplyPlaceholder),
            value: "{value}", oninput: move |e| vm.edit(|f| f.internal_message = e.value()) }
    }
}

/// Who outside gets the reply, "İç yanıtı kopyala", and the outside text.
pub fn external_reply(ctx: &Ctx) -> Element {
    let f = form(ctx);
    let vm = ctx.auto_reply.clone();
    let (pick, copy, write) = (vm.clone(), vm.clone(), vm);
    let choices = [S::Settings_ExternalContactsOnly, S::Settings_ExternalEveryone];
    rsx! {
        div { class: "ar-audience",
            div { class: "radios", role: "radiogroup", "aria-label": text(S::Settings_ReplyExternal),
                for (i, choice) in choices.into_iter().enumerate() {
                    label { class: "radio",
                        input { r#type: "radio", name: "ar-audience", checked: f.external_audience_index == i,
                            onchange: { let pick = pick.clone(); move |_| pick.edit(|f| f.external_audience_index = i) } }
                        span { {text(choice)} }
                    }
                }
            }
            button { class: "link-btn", onclick: move |_| copy.copy_internal_reply(), {text(S::Settings_CopyInternalReply)} }
        }
        textarea { class: "set-area", "aria-label": text(S::Settings_ExternalReply), value: "{f.external_message}",
            oninput: move |e| write.edit(|f| f.external_message = e.value()) }
    }
}

/// "Kaydet" waits for a change; while there is one, it says so. Under it the failure or the success.
#[component]
pub fn SaveRow(auto_reply: Shared<AutoReplyViewModel>) -> Element {
    let state = crate::bind::use_model(auto_reply.state());
    let saving = auto_reply.clone();
    rsx! {
        div { class: "ar-save",
            button { class: "btn accent", disabled: !state.can_save(),
                onclick: move |_| {
                    let vm = saving.clone();
                    spawn(async move { vm.save().await });
                },
                {text(S::Settings_SaveAutoReplies)} }
            if state.is_busy { span { class: "spinner", role: "progressbar" } }
            if state.has_changes() { span { class: "muted", {text(S::AutoReply_Unsaved)} } }
        }
        if let Some(error) = state.error_message.clone() {
            InfoBar { kind: BarKind::Error, message: error }
        }
        if let Some(info) = state.info_message.clone() {
            InfoBar { kind: BarKind::Info, message: info }
        }
    }
}
