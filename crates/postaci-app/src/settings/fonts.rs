//! The Fonts section's samples (C# `SettingsPage.xaml` FontsSection, `Ui.UiPreviewSize`…): each in the chosen font
//! and size, written into the element's style. Font names pass the same filters the window and the messages use.

use super::Ctx;
use crate::font::ui_font_stack;
use crate::mail::row::Avatar;
use dioxus::prelude::*;
use postaci_core::compose::html::{font_stack, DEFAULT_COMPOSE_FONT};
use postaci_core::settings_view::{COMPOSE_FONT_SIZES, READING_ZOOMS, UI_TEXT_SCALES};
use postaci_core::strings::{text, S};

/// A size in CSS pixels, one decimal at most ("14px", "18.7px").
fn px(value: f64) -> String {
    let rounded = (value * 10.0).round() / 10.0;
    format!("{rounded}px")
}

fn pick<T: Copy>(values: &[T], index: usize) -> T {
    values[index.min(values.len() - 1)]
}

/// As a message list row: initials, sender, subject and time, at the chosen scale (14 px and 12 px at 100%).
pub fn interface(ctx: &Ctx) -> Element {
    let scale = f64::from(pick(&UI_TEXT_SCALES, ctx.settings.ui_text_scale_index())) / 100.0;
    let family = ui_font_stack(&ctx.prefs.ui_font_family);
    let big = format!("font-family:{family};font-size:{}", px(14.0 * scale));
    let small = format!("font-family:{family};font-size:{}", px(12.0 * scale));
    let sender = text(S::Settings_SampleSender).to_owned();
    rsx! {
        div { class: "font-sample row-sample",
            Avatar { name: sender.clone(), color_key: sender.clone(), address: None, photos: None, size: 32 }
            div { class: "row-sample-text",
                span { style: "{big}", "{sender}" }
                span { class: "muted", style: "{small}", {text(S::Settings_SampleSubject)} }
            }
            span { class: "muted", style: "{small}", "14:30" }
        }
    }
}

/// As a message on its own page: 10.5 pt at the chosen zoom.
pub fn reading(ctx: &Ctx) -> Element {
    let zoom = f64::from(pick(&READING_ZOOMS, ctx.settings.reading_zoom_index())) / 100.0;
    let style = format!("font-family:{};font-size:{}", font_stack(&ctx.prefs.reading_font_family, "Segoe UI"), px(10.5 * 96.0 / 72.0 * zoom));
    rsx! { div { class: "font-sample page-sample", style: "{style}", {text(S::Settings_ReadingSample)} } }
}

/// As the writing area: the chosen size in points.
pub fn compose(ctx: &Ctx) -> Element {
    let size = f64::from(pick(&COMPOSE_FONT_SIZES, ctx.settings.compose_font_size_index()));
    let style = format!("font-family:{};font-size:{}", font_stack(&ctx.prefs.compose_font_family, DEFAULT_COMPOSE_FONT), px(size * 96.0 / 72.0));
    rsx! { div { class: "font-sample page-sample", style: "{style}", {text(S::Settings_ComposeSample)} } }
}
