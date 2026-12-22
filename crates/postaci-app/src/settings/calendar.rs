//! The Calendar section's meeting hosts box (C# `SettingsPage.xaml` CalendarSection): saved when it loses the focus,
//! not on every key, and when the box goes without losing it (the page left by a shortcut or a rail click). And the
//! command that connects a local agent (Linux only).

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


/// How long the button says that the command was copied.
const COPIED_FOR: std::time::Duration = std::time::Duration::from_secs(2);

fn agent_command() -> String {
    #[cfg(target_os = "linux")]
    {
        let demo = crate::shell::Startup::try_get().is_some_and(|s| s.args.demo);
        crate::mcp::connect_command(crate::desktop::appimage::this_program().as_deref(), demo)
    }
    #[cfg(not(target_os = "linux"))]
    String::new()
}

/// The command to run once in a terminal, with a button that copies it.
#[component]
pub fn AgentCommand() -> Element {
    let command = use_hook(agent_command);
    let mut copied = use_signal(|| false);
    let label = text(if copied() { S::Common_LinuxCopied } else { S::Common_LinuxCopy });
    let to_copy = command.clone();
    rsx! {
        span { {text(S::Settings_LinuxAgentsCommand)} }
        div { class: "cmd",
            code { id: "agent-command", "{command}" }
            button { class: "btn", "aria-live": "polite",
                onclick: move |_| {
                    crate::contacts::card::copy_to_clipboard(to_copy.clone());
                    copied.set(true);
                    spawn(async move {
                        tokio::time::sleep(COPIED_FOR).await;
                        copied.set(false);
                    });
                },
                "{label}"
            }
        }
    }
}
