//! The Calendar section's meeting hosts box (C# `SettingsPage.xaml` CalendarSection): saved when it loses the focus,
//! not on every key, and when the box goes without losing it (the page left by a shortcut or a rail click).

use super::Ctx;
use crate::pages::Shared;
use postaci_core::settings_view::SettingsViewModel;
use dioxus::prelude::*;
use postaci_core::strings::{text, S};

pub fn meeting_hosts(ctx: &Ctx) -> Element {
    rsx! { MeetingHosts { settings: ctx.settings.clone(), saved: ctx.prefs.meeting_hosts.clone() } }
}

#[component]
fn MeetingHosts(settings: Shared<SettingsViewModel>, saved: String) -> Element {
    // What is typed; the saved value until then.
    let mut typed = use_signal(|| Option::<String>::None);
    let shown = typed().unwrap_or_else(|| saved.clone());
    // WebKitGTK sends no blur when the focused box is taken away with its page.
    let keep = settings.clone();
    use_drop(move || {
        if let Some(value) = typed.try_write().ok().and_then(|mut t| t.take()) {
            keep.set_meeting_hosts(&value);
        }
    });
    rsx! {
        input { id: "meeting-hosts", class: "set-text", r#type: "text", value: "{shown}", "aria-label": text(S::Settings_MeetingHosts),
            placeholder: text(S::Settings_MeetingHostsPlaceholder), spellcheck: "false",
            oninput: move |e| typed.set(Some(e.value())),
            onblur: move |_| {
                if let Some(value) = typed.take() {
                    settings.set_meeting_hosts(&value);
                }
            } }
    }
}

