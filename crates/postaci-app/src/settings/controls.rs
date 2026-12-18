//! Each card's control, summary and computed description: the simple switches and lists here; the cards with more
//! to them (signature, meeting hosts, auto replies, color set, fonts, account) in their own modules.

use super::cards::{Choice, Toggle};
use super::Ctx;
use dioxus::prelude::*;
use postaci_core::preferences::UserPreferences;
use postaci_core::settings_page::layout::CardId;
use postaci_core::settings_view::{zoom_label, SettingsViewModel, READING_ZOOMS, COMPOSE_FONT_SIZES};
use postaci_core::strings::{text, S};

type Get = fn(&UserPreferences) -> bool;
type Set = fn(&mut UserPreferences, bool);
type Pick = fn(&SettingsViewModel, usize);
type PickFont = fn(&SettingsViewModel, &str);

/// The cards that are a switch on one preference.
fn switch(id: CardId) -> Option<(Get, Set)> {
    Some(match id {
        CardId::RemoteImages => (|p| p.always_show_remote_images, |p, v| p.always_show_remote_images = v),
        CardId::Notifications => (|p| p.show_notifications, |p, v| p.show_notifications = v),
        CardId::QuietWeekends => (|p| p.quiet_weekends, |p, v| p.quiet_weekends = v),
        CardId::QuietInMeetings => (|p| p.quiet_in_meetings, |p, v| p.quiet_in_meetings = v),
        CardId::NotifyHighImportance => (|p| p.notify_high_importance, |p, v| p.notify_high_importance = v),
        CardId::AttachmentReminder => (|p| p.attachment_reminder, |p, v| p.attachment_reminder = v),
        CardId::Reminders => (|p| p.show_reminders, |p, v| p.show_reminders = v),
        CardId::MinimizeToTray => (|p| p.minimize_to_tray, |p, v| p.minimize_to_tray = v),
        CardId::MonochromeTrayIcon => (|p| p.monochrome_tray_icon, |p, v| p.monochrome_tray_icon = v),
        CardId::TransparentPanels => (|p| p.transparent_panels, |p, v| p.transparent_panels = v),
        CardId::DarkBodies => (|p| p.dark_message_bodies, |p, v| p.dark_message_bodies = v),
        CardId::SenderPhotos => (|p| p.show_sender_photos, |p, v| p.show_sender_photos = v),
        CardId::ReadingOverride => (|p| p.reading_font_override, |p, v| p.reading_font_override = v),
        _ => return None,
    })
}

/// The cards that are a list: their choices, the chosen one and what choosing does.
fn list(id: CardId, vm: &SettingsViewModel) -> Option<(Vec<String>, usize, Pick)> {
    let names = |keys: &[S]| keys.iter().map(|k| text(*k).to_owned()).collect::<Vec<_>>();
    Some(match id {
        CardId::MarkRead => (
            names(&[S::Settings_MarkReadWhenSelected, S::Settings_MarkReadAfterDelay, S::Settings_MarkReadNever]),
            vm.mark_as_read_index(),
            SettingsViewModel::set_mark_as_read_index,
        ),
        CardId::RefreshInterval => (
            names(&[S::Settings_Every30Seconds, S::Settings_EveryMinute, S::Settings_Every2Minutes, S::Settings_Every5Minutes, S::Settings_Every15Minutes]),
            vm.refresh_index(),
            SettingsViewModel::set_refresh_index,
        ),
        CardId::Theme => (names(&[S::Settings_UseWindowsSetting, S::Settings_ThemeLight, S::Settings_ThemeDark]), vm.theme_index(), SettingsViewModel::set_theme_index),
        CardId::TitleBar => (names(&[S::Settings_LinuxTitleBarOwn, S::Settings_LinuxTitleBarSystem]), vm.title_bar_index(), SettingsViewModel::set_title_bar_index),
        CardId::MessageDensity => (names(&[S::Settings_DensityCompact, S::Settings_DensityComfortable]), vm.message_density_index(), SettingsViewModel::set_message_density_index),
        CardId::FolderDensity => (names(&[S::Settings_DensityCompact, S::Settings_DensityComfortable]), vm.folder_density_index(), SettingsViewModel::set_folder_density_index),
        // Each language in its own language.
        CardId::Language => (
            vec![text(S::Settings_UseWindowsSetting).to_owned(), "Türkçe".to_owned(), "English".to_owned()],
            vm.language_index(),
            SettingsViewModel::set_language_index,
        ),
        CardId::InterfaceSize => (SettingsViewModel::size_labels().map(str::to_owned).to_vec(), vm.ui_text_scale_index(), SettingsViewModel::set_ui_text_scale_index),
        CardId::ReadingZoom => (READING_ZOOMS.iter().map(|z| zoom_label(*z)).collect(), vm.reading_zoom_index(), SettingsViewModel::set_reading_zoom_index),
        CardId::ComposeSize => (COMPOSE_FONT_SIZES.iter().map(|s| format!("{s} pt")).collect(), vm.compose_font_size_index(), SettingsViewModel::set_compose_font_size_index),
        _ => return None,
    })
}

/// A font list: "Varsayılan", then the installed families.
fn font(id: CardId, vm: &SettingsViewModel) -> Option<(String, PickFont)> {
    Some(match id {
        CardId::InterfaceFont => (vm.ui_font_choice(), SettingsViewModel::set_ui_font_choice),
        CardId::ReadingFont => (vm.reading_font_choice(), SettingsViewModel::set_reading_font_choice),
        CardId::ComposeFont => (vm.compose_font_choice(), SettingsViewModel::set_compose_font_choice),
        _ => return None,
    })
}

/// The control at the card's right (or under it, for a vertical card); none for a card without one yet.
pub fn control(id: CardId, label: &str, ctx: &Ctx) -> Option<Element> {
    let vm = ctx.settings.clone();
    if let Some((get, set)) = switch(id) {
        let on = get(&ctx.prefs);
        // Quiet hours mean nothing without notifications.
        let disabled = matches!(id, CardId::QuietWeekends | CardId::QuietInMeetings | CardId::NotifyHighImportance) && !ctx.prefs.show_notifications;
        return Some(rsx! {
            Toggle { label: label.to_owned(), on, disabled, on_change: move |v| vm.preferences().update(|p| set(p, v)) }
        });
    }
    if let Some((options, index, pick)) = list(id, &vm) {
        return Some(rsx! {
            Choice { label: label.to_owned(), options, index, on_change: move |i| pick(&vm, i) }
        });
    }
    if let Some((chosen, pick)) = font(id, &vm) {
        let options = vm.font_choices();
        let index = options.iter().position(|f| *f == chosen).unwrap_or(0);
        let choices = options.clone();
        return Some(rsx! {
            Choice { label: label.to_owned(), options, index, on_change: move |i: usize| pick(&vm, &choices[i.min(choices.len() - 1)]) }
        });
    }
    super::extra::control(id, label, ctx)
}

/// What a closed expander shows at its right ("Varsayılan · Normal").
pub fn summary(id: CardId, ctx: &Ctx) -> Option<String> {
    let vm = &ctx.settings;
    match id {
        CardId::QuietHours => Some(vm.quiet_hours_summary()),
        CardId::Interface => Some(vm.interface_summary()),
        CardId::Reading => Some(vm.reading_summary()),
        CardId::Compose => Some(vm.compose_summary()),
        _ => super::extra::summary(id, ctx),
    }
}

/// A description the page computes (the auto reply status, the password row); None: the card's own text.
pub fn description(id: CardId, ctx: &Ctx) -> Option<String> {
    super::extra::description(id, ctx)
}

/// The card is greyed out (quiet hours without notifications).
pub fn disabled(id: CardId, ctx: &Ctx) -> bool {
    id == CardId::QuietHours && !ctx.prefs.show_notifications
}
