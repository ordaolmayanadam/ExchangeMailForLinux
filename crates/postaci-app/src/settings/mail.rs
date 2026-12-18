//! The Mail section's own controls (C# `SettingsPage.xaml` MailSection, `SettingsPage.xaml.cs` signature): the delay
//! box beside "Okundu olarak işaretle", the quiet range, and the signature editor.

use super::cards::{Choice, Toggle};
use super::Ctx;
use crate::calendar::fields::TimeSelect;
use crate::compose::editor::{Editor, EditorEvent, EditorHandle, EditorHost};
use crate::icons::Icon;
use crate::pages::Shared;
use chrono::{NaiveTime, Timelike};
use dioxus::prelude::*;
use postaci_core::settings_view::SettingsViewModel;
use postaci_core::strings::{text, S};
use std::time::Duration;

/// How long "Kaydedildi" shows after a save.
const SAVED_FOR: Duration = Duration::from_secs(3);

/// The choice, and for "Belirli bir süre sonra" the seconds (1–120) beside it.
pub fn mark_read(label: &str, ctx: &Ctx) -> Element {
    let vm = ctx.settings.clone();
    let delay_vm = vm.clone();
    let options = vec![
        text(S::Settings_MarkReadWhenSelected).to_owned(),
        text(S::Settings_MarkReadAfterDelay).to_owned(),
        text(S::Settings_MarkReadNever).to_owned(),
    ];
    let seconds = ctx.prefs.mark_as_read_delay_seconds;
    rsx! {
        Choice { label: label.to_owned(), options, index: vm.mark_as_read_index(), on_change: move |i| vm.set_mark_as_read_index(i) }
        if delay_vm.is_delay_enabled() {
            input { id: "mark-read-delay", class: "set-number", r#type: "number", min: "1", max: "120", step: "1",
                value: "{seconds}", title: text(S::Settings_Seconds), "aria-label": text(S::Settings_Seconds),
                placeholder: text(S::Settings_SecondsShort),
                onclick: move |e| e.stop_propagation(),
                onchange: move |e| delay_vm.set_mark_as_read_delay(e.value().trim().parse::<u32>().ok()) }
        }
    }
}

/// Every quarter hour, and the stored time when it is not one.
fn quarter_hours(also: &[NaiveTime]) -> Vec<NaiveTime> {
    let mut times: Vec<NaiveTime> = (0..96).filter_map(|q| NaiveTime::from_hms_opt(q / 4, (q % 4) * 15, 0)).collect();
    for t in also {
        let t = t.with_second(0).unwrap_or(*t);
        if !times.contains(&t) {
            times.push(t);
        }
    }
    times.sort();
    times
}

/// From and to, then the switch that turns the range on.
pub fn quiet_range(label: &str, ctx: &Ctx) -> Element {
    let vm = ctx.settings.clone();
    let (start, end) = (vm.quiet_start(), vm.quiet_end());
    let on = ctx.prefs.quiet_hours_enabled;
    let options = quarter_hours(&[start, end]);
    let (from, to, switch) = (vm.clone(), vm.clone(), vm);
    rsx! {
        TimeSelect { value: start, options: options.clone(), label: text(S::Settings_QuietFrom).to_owned(), disabled: !on,
            on_change: move |t| from.set_quiet_start(t) }
        TimeSelect { value: end, options, label: text(S::Settings_QuietTo).to_owned(), disabled: !on,
            on_change: move |t| to.set_quiet_end(t) }
        Toggle { label: label.to_owned(), on, on_change: move |v| switch.preferences().update(|p| p.quiet_hours_enabled = v) }
    }
}

/// The signature in the writing area; saved as it is typed. "Kaydedildi" shows for a few seconds after each save.
#[component]
pub fn SignatureEditor(settings: Shared<SettingsViewModel>) -> Element {
    let handle = use_hook(EditorHandle::new);
    let host = use_hook(|| EditorHost::signature(settings.session().clone(), text(S::Settings_SignaturePlaceholder).to_owned()));
    // The editor's text as last loaded or saved: only a real edit saves (the editor may write the same text a little
    // differently).
    let baseline = use_signal(|| Option::<String>::None);
    let mut saves = use_signal(|| 0u32);
    let mut shown = use_signal(|| false);
    let (h, vm) = (handle.clone(), settings.clone());
    let on_event = move |event: EditorEvent| {
        let (h, vm, mut baseline) = (h.clone(), vm.clone(), baseline);
        match event {
            EditorEvent::Ready => {
                let signature = vm.preferences().read(|p| p.signature_html.clone());
                spawn(async move {
                    h.set_html(&signature);
                    baseline.set(Some(h.get_html().await));
                });
            }
            EditorEvent::Changed => {
                spawn(async move {
                    let Some(before) = baseline() else { return };
                    let html = h.get_html().await;
                    if html == before {
                        return;
                    }
                    baseline.set(Some(html.clone()));
                    if !vm.save_signature(&html) {
                        return;
                    }
                    let n = saves() + 1;
                    saves.set(n);
                    shown.set(true);
                    tokio::time::sleep(SAVED_FOR).await;
                    if saves() == n {
                        shown.set(false);
                    }
                });
            }
            _ => {}
        }
    };
    rsx! {
        div { class: "signature",
            Editor { handle: handle.clone(), host: host.clone(), on_event }
        }
        div { class: "saved", role: "status", "aria-live": "polite",
            if shown() {
                Icon { name: "check", size: 12 }
                span { {text(S::Settings_Saved)} }
            }
        }
    }
}
