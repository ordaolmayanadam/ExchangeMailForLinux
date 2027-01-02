//! Settings (C# `SettingsViewModel`, `AccountText`): the page's choices over the live preferences, which the app's
//! [`PreferenceSaver`](crate::settings::PreferenceSaver) writes; the account, the password and signing out.

use crate::format::mail_format::time_of_day;
use crate::message_html::html_to_plain_text;
use crate::model::Model;
use crate::preferences::{AppTheme, MarkAsReadMode, UserPreferences};
use crate::session::MailSession;
use crate::settings::CredentialStore;
use crate::startup::{StartupService, StartupState};
use crate::strings::{fmt, language, text, Lang, S};
use chrono::{NaiveDate, NaiveTime};
use std::sync::Arc;
use tokio::sync::broadcast;

/// Background refresh choices, in seconds.
pub const REFRESH_INTERVALS: [u32; 5] = [30, 60, 120, 300, 900];
pub const UI_TEXT_SCALES: [u32; 4] = [90, 100, 115, 130];
pub const READING_ZOOMS: [u32; 8] = [80, 90, 100, 110, 125, 150, 175, 200];
pub const COMPOSE_FONT_SIZES: [u32; 7] = [9, 10, 11, 12, 14, 16, 18];
/// Stored values of the language choices, in the order shown: the system's, Türkçe, English.
pub const LANGUAGES: [&str; 3] = ["", "tr", "en"];

/// What the page asks of the app.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SettingsNotice {
    /// The password is forgotten; back to the sign-in page.
    SignedOut,
    /// "Şimdi yeniden başlat".
    RestartRequested,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct SettingsState {
    /// The success bar ("Parola silindi").
    pub info_message: Option<String>,
    /// A failure of the page's own (a restart that could not start); the save error is the saver's.
    pub error_message: Option<String>,
    pub has_saved_password: bool,
    /// "Oturum açılışında başlat" is on.
    pub start_at_login: bool,
}

struct Inner {
    session: Arc<MailSession>,
    credentials: Arc<dyn CredentialStore>,
    font_choices: std::sync::Mutex<Vec<String>>,
    saver_error: Model<Option<String>>,
    start: UserPreferences,
    startup: Option<Arc<dyn StartupService>>,
    /// The desktop shows tray icons (a panel with a StatusNotifierHost).
    tray: bool,
    state: Model<SettingsState>,
    notices: broadcast::Sender<SettingsNotice>,
}

#[derive(Clone)]
pub struct SettingsViewModel(Arc<Inner>);

/// "%100" in Turkish, "100%" in English: the interface language's form.
pub fn zoom_label(percent: u32) -> String {
    zoom_label_in(language(), percent)
}

pub fn zoom_label_in(lang: Lang, percent: u32) -> String {
    match lang {
        Lang::Tr => format!("%{percent}"),
        Lang::En => format!("{percent}%"),
    }
}

fn choices(fonts: Vec<String>) -> Vec<String> {
    let default = text(S::Settings_DefaultFont).to_owned();
    let mut families: Vec<String> = fonts.into_iter().filter(|f| *f != default && !f.trim().is_empty()).collect();
    families.sort_by(|a, b| crate::format::compare_text(a, b));
    families.dedup();
    let mut all = vec![default];
    all.extend(families);
    all
}

fn index_of(options: &[u32], value: u32, fallback: usize) -> usize {
    options.iter().position(|&o| o == value).unwrap_or(fallback)
}

fn pick(options: &[u32], index: usize) -> u32 {
    options[index.min(options.len() - 1)]
}

fn time_label(t: NaiveTime) -> String {
    time_of_day(NaiveDate::default().and_time(t))
}

fn parse_time(value: &str, fallback_hour: u32) -> NaiveTime {
    NaiveTime::parse_from_str(value.trim(), "%H:%M").unwrap_or_else(|_| NaiveTime::from_hms_opt(fallback_hour, 0, 0).unwrap_or_default())
}

/// Empty of text and pictures: no signature.
fn is_blank_html(html: &str) -> bool {
    html_to_plain_text(html).trim().is_empty() && !html.to_ascii_lowercase().contains("<img")
}

impl SettingsViewModel {
    /// `fonts`: the installed families (fc-list); `saver_error`: the preference saver's last failure.
    pub fn new(session: Arc<MailSession>, credentials: Arc<dyn CredentialStore>, fonts: Vec<String>, saver_error: Model<Option<String>>) -> SettingsViewModel {
        let start = session.preferences.snapshot();
        let has_saved_password = credentials.get_password(&session.account.effective_user_name()).is_some();
        SettingsViewModel(Arc::new(Inner {
            session,
            credentials,
            font_choices: std::sync::Mutex::new(choices(fonts)),
            saver_error,
            start,
            startup: None,
            tray: true,
            state: Model::new(SettingsState { info_message: None, error_message: None, has_saved_password, start_at_login: false }),
            notices: broadcast::channel(4).0,
        }))
    }

    pub fn session(&self) -> &Arc<MailSession> {
        &self.0.session
    }

    /// The live preferences: the page reads and changes these, and redraws when they change.
    pub fn preferences(&self) -> &Model<UserPreferences> {
        &self.0.session.preferences
    }

    pub fn state(&self) -> &Model<SettingsState> {
        &self.0.state
    }

    pub fn notices(&self) -> broadcast::Receiver<SettingsNotice> {
        self.0.notices.subscribe()
    }

    /// The preference saver's last failure, shown in the error bar at the top.
    pub fn error_message(&self) -> Option<String> {
        self.0.saver_error.snapshot()
    }

    pub fn saver_error(&self) -> &Model<Option<String>> {
        &self.0.saver_error
    }

    fn read<R>(&self, f: impl FnOnce(&UserPreferences) -> R) -> R {
        self.preferences().read(f)
    }

    fn set(&self, f: impl FnOnce(&mut UserPreferences)) {
        self.preferences().update(f);
    }

    // Mail.

    pub fn mark_as_read_index(&self) -> usize {
        self.read(|p| p.mark_as_read as usize)
    }

    pub fn set_mark_as_read_index(&self, index: usize) {
        let mode = match index {
            0 => MarkAsReadMode::WhenSelected,
            1 => MarkAsReadMode::AfterDelay,
            _ => MarkAsReadMode::Never,
        };
        self.set(|p| p.mark_as_read = mode);
    }

    pub fn is_delay_enabled(&self) -> bool {
        self.read(|p| p.mark_as_read == MarkAsReadMode::AfterDelay)
    }

    /// The seconds box: 1–120; empty or unreadable is 5.
    pub fn set_mark_as_read_delay(&self, seconds: Option<u32>) {
        let value = seconds.map_or(5, |s| s.clamp(1, 120));
        self.set(|p| p.mark_as_read_delay_seconds = value);
    }

    /// An unknown stored interval is the first choice.
    pub fn refresh_index(&self) -> usize {
        self.read(|p| index_of(&REFRESH_INTERVALS, p.refresh_interval_seconds, 0))
    }

    pub fn set_refresh_index(&self, index: usize) {
        self.set(|p| p.refresh_interval_seconds = pick(&REFRESH_INTERVALS, index));
    }

    pub fn quiet_start(&self) -> NaiveTime {
        self.read(|p| parse_time(&p.quiet_start, 18))
    }

    pub fn quiet_end(&self) -> NaiveTime {
        self.read(|p| parse_time(&p.quiet_end, 9))
    }

    /// Stored as "HH:mm".
    pub fn set_quiet_start(&self, t: NaiveTime) {
        let value = t.format("%H:%M").to_string();
        self.set(|p| p.quiet_start = value);
    }

    pub fn set_quiet_end(&self, t: NaiveTime) {
        let value = t.format("%H:%M").to_string();
        self.set(|p| p.quiet_end = value);
    }

    /// "Kapalı", or "18:00 – 09:00" (with the weekends' text when they are quiet too).
    pub fn quiet_hours_summary(&self) -> String {
        if !self.read(|p| p.quiet_hours_enabled) {
            return text(S::Common_Off).to_owned();
        }
        let range = format!("{} – {}", time_label(self.quiet_start()), time_label(self.quiet_end()));
        if self.read(|p| p.quiet_weekends) { fmt(S::Settings_QuietSummaryWeekends, &[&range]) } else { range }
    }

    /// The preferences the app started with: the restart bars compare with them, not with the values at sign-in (a
    /// change stays pending after signing out and in again). Before the model is shared.
    pub fn started_with(mut self, start: UserPreferences) -> SettingsViewModel {
        Arc::get_mut(&mut self.0).expect("not shared yet").start = start;
        self
    }

    /// Starting at login, where the desktop keeps it (none in the demo: the card is not shown). Before the model is
    /// shared.
    pub fn with_startup(mut self, startup: Arc<dyn StartupService>) -> SettingsViewModel {
        Arc::get_mut(&mut self.0).expect("not shared yet").startup = Some(startup);
        self.load_startup();
        self
    }

    /// The desktop has no tray (GNOME without its extension): the tray cards are off and say why. Before the model is
    /// shared.
    pub fn without_tray(mut self) -> SettingsViewModel {
        Arc::get_mut(&mut self.0).expect("not shared yet").tray = false;
        self
    }

    /// The desktop shows tray icons.
    pub fn tray_available(&self) -> bool {
        self.0.tray
    }

    /// The card "Oturum açılışında başlat" is shown.
    pub fn can_start_at_login(&self) -> bool {
        self.0.startup.is_some()
    }

    pub fn start_at_login(&self) -> bool {
        self.0.state.read(|s| s.start_at_login)
    }

    /// Reads the state again: the desktop's startup settings can change it outside the app.
    pub fn load_startup(&self) {
        let Some(startup) = &self.0.startup else { return };
        let on = startup.state() == StartupState::Enabled;
        self.0.state.update(|s| s.start_at_login = on);
    }

    /// The switch: writes or removes the autostart file; a failure shows in the page's bar.
    pub fn set_start_at_login(&self, on: bool) {
        let Some(startup) = &self.0.startup else { return };
        match startup.set(on) {
            Ok(state) => self.0.state.update(|s| {
                s.start_at_login = state == StartupState::Enabled;
                s.error_message = None;
            }),
            Err(why) => {
                self.0.state.update(|s| s.error_message = Some(fmt(S::Settings_StartupChangeFailed, &[&why])));
                self.load_startup();
            }
        }
    }

    /// The signature the editor opens with: the HTML one, else an earlier version's plain one as HTML (C#
    /// `SignatureHtml`).
    pub fn signature_html(&self) -> String {
        self.read(crate::compose::html::signature_html)
    }

    /// Saves the editor's signature as it is typed; true when it differed from the saved one ("Kaydedildi" shows only
    /// then). A signature of no text and no picture is saved empty; the old plain one goes with the first save.
    pub fn save_signature(&self, html: &str) -> bool {
        let value = if is_blank_html(html) { String::new() } else { html.to_owned() };
        if self.read(|p| p.signature_html == value && p.signature.is_empty()) {
            return false;
        }
        self.set(|p| {
            p.signature_html = value;
            p.signature.clear();
        });
        true
    }

    // Calendar.

    /// Kept as typed but trimmed; `link::parse_hosts` reads it.
    pub fn set_meeting_hosts(&self, hosts: &str) {
        let value = hosts.trim().to_owned();
        self.set(|p| p.meeting_hosts = value);
    }

    // Appearance.

    pub fn theme_index(&self) -> usize {
        self.read(|p| p.theme as usize)
    }

    pub fn set_theme_index(&self, index: usize) {
        let theme = match index {
            0 => AppTheme::System,
            1 => AppTheme::Light,
            _ => AppTheme::Dark,
        };
        self.set(|p| p.theme = theme);
    }

    /// 0 the app's own title bar, 1 the desktop's.
    pub fn title_bar_index(&self) -> usize {
        usize::from(self.read(|p| p.system_title_bar))
    }

    pub fn set_title_bar_index(&self, index: usize) {
        self.set(|p| p.system_title_bar = index == 1);
    }

    /// 0 compact, 1 comfortable.
    pub fn message_density_index(&self) -> usize {
        usize::from(!self.read(|p| p.compact_message_list))
    }

    pub fn set_message_density_index(&self, index: usize) {
        self.set(|p| p.compact_message_list = index == 0);
    }

    /// 0 one line, 1 two.
    pub fn preview_lines_index(&self) -> usize {
        usize::from(self.read(|p| p.message_preview_lines) > 1)
    }

    pub fn set_preview_lines_index(&self, index: usize) {
        self.set(|p| p.message_preview_lines = if index == 0 { 1 } else { 2 });
    }

    pub fn folder_density_index(&self) -> usize {
        usize::from(!self.read(|p| p.compact_folder_list))
    }

    pub fn set_folder_density_index(&self, index: usize) {
        self.set(|p| p.compact_folder_list = index == 0);
    }

    /// An unknown stored language is the system's.
    pub fn language_index(&self) -> usize {
        self.read(|p| LANGUAGES.iter().position(|l| *l == p.language).unwrap_or(0))
    }

    pub fn set_language_index(&self, index: usize) {
        let language = LANGUAGES[index.min(LANGUAGES.len() - 1)].to_owned();
        self.set(|p| p.language = language);
    }

    // Fonts.

    /// "Varsayılan" (don't change), then the installed families, sorted, each once.
    pub fn font_choices(&self) -> Vec<String> {
        self.0.font_choices.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// The installed families, when fontconfig has answered (it can take a while the first time).
    pub fn set_fonts(&self, fonts: Vec<String>) {
        *self.0.font_choices.lock().unwrap_or_else(|e| e.into_inner()) = choices(fonts);
        // The page redraws on a change of the state.
        self.0.state.update(|_| {});
    }

    fn to_choice(family: &str) -> String {
        if family.trim().is_empty() { text(S::Settings_DefaultFont).to_owned() } else { family.to_owned() }
    }

    fn from_choice(choice: &str) -> String {
        if choice.trim().is_empty() || choice == text(S::Settings_DefaultFont) { String::new() } else { choice.to_owned() }
    }

    pub fn ui_font_choice(&self) -> String {
        self.read(|p| Self::to_choice(&p.ui_font_family))
    }

    pub fn set_ui_font_choice(&self, choice: &str) {
        let family = Self::from_choice(choice);
        self.set(|p| p.ui_font_family = family);
    }

    pub fn reading_font_choice(&self) -> String {
        self.read(|p| Self::to_choice(&p.reading_font_family))
    }

    pub fn set_reading_font_choice(&self, choice: &str) {
        let family = Self::from_choice(choice);
        self.set(|p| p.reading_font_family = family);
    }

    pub fn compose_font_choice(&self) -> String {
        self.read(|p| Self::to_choice(&p.compose_font_family))
    }

    pub fn set_compose_font_choice(&self, choice: &str) {
        let family = Self::from_choice(choice);
        self.set(|p| p.compose_font_family = family);
    }

    pub fn ui_text_scale_index(&self) -> usize {
        self.read(|p| index_of(&UI_TEXT_SCALES, p.ui_text_scale, 1))
    }

    pub fn set_ui_text_scale_index(&self, index: usize) {
        self.set(|p| p.ui_text_scale = pick(&UI_TEXT_SCALES, index));
    }

    pub fn reading_zoom_index(&self) -> usize {
        self.read(|p| index_of(&READING_ZOOMS, p.reading_zoom, 2))
    }

    pub fn set_reading_zoom_index(&self, index: usize) {
        self.set(|p| p.reading_zoom = pick(&READING_ZOOMS, index));
    }

    pub fn compose_font_size_index(&self) -> usize {
        self.read(|p| index_of(&COMPOSE_FONT_SIZES, p.compose_font_size, 2))
    }

    pub fn set_compose_font_size_index(&self, index: usize) {
        self.set(|p| p.compose_font_size = pick(&COMPOSE_FONT_SIZES, index));
    }

    /// The size choices' names: Küçük, Normal, Büyük, Çok büyük.
    pub fn size_labels() -> [&'static str; 4] {
        [text(S::Settings_SizeSmall), text(S::Settings_SizeNormal), text(S::Settings_SizeLarge), text(S::Settings_SizeExtraLarge)]
    }

    /// "Varsayılan · Normal".
    pub fn interface_summary(&self) -> String {
        format!("{} · {}", self.ui_font_choice(), Self::size_labels()[self.ui_text_scale_index()])
    }

    /// "Varsayılan · %100".
    pub fn reading_summary(&self) -> String {
        format!("{} · {}", self.reading_font_choice(), zoom_label(READING_ZOOMS[self.reading_zoom_index()]))
    }

    /// "Varsayılan · 11 pt".
    pub fn compose_summary(&self) -> String {
        format!("{} · {} pt", self.compose_font_choice(), COMPOSE_FONT_SIZES[self.compose_font_size_index()])
    }

    // Restarts: what differs from the preferences this run started with.

    /// The interface font or size.
    pub fn is_restart_needed(&self) -> bool {
        let start = &self.0.start;
        self.read(|p| p.ui_font_family != start.ui_font_family || p.ui_text_scale != start.ui_text_scale)
    }

    pub fn is_language_restart_needed(&self) -> bool {
        self.read(|p| p.language != self.0.start.language)
    }

    pub fn is_title_bar_restart_needed(&self) -> bool {
        self.read(|p| p.system_title_bar != self.0.start.system_title_bar)
    }

    /// "Şimdi yeniden başlat".
    pub fn restart(&self) {
        let _ = self.0.notices.send(SettingsNotice::RestartRequested);
    }

    // Account.

    pub fn account_email(&self) -> String {
        self.0.session.account.email.clone()
    }

    /// The name the account's initials come from.
    pub fn account_name(&self) -> String {
        account_text::name_from_address(&self.0.session.account.email)
    }

    pub fn account_description(&self) -> String {
        account_text::description(&self.0.session.account)
    }

    pub fn server_url(&self) -> String {
        self.0.session.client.ews_url().to_string()
    }

    pub fn has_saved_password(&self) -> bool {
        self.0.state.read(|s| s.has_saved_password)
    }

    /// Where the password is kept, or that it is not saved (then there is nothing to delete).
    pub fn password_description(&self) -> &'static str {
        text(if self.has_saved_password() { S::Settings_PasswordSavedHint } else { S::Settings_PasswordNotSaved })
    }

    /// Deletes the saved password; when the keyring refuses, says so and the password stays saved.
    pub fn forget_password(&self) {
        match self.0.credentials.remove_password(&self.0.session.account.effective_user_name()) {
            Ok(()) => self.0.state.update(|s| {
                s.has_saved_password = false;
                s.error_message = None;
                s.info_message = Some(text(S::Settings_PasswordForgotten).to_owned());
            }),
            Err(kind) => self.0.state.update(|s| {
                s.info_message = None;
                s.error_message = Some(fmt(S::Credentials_DeleteFailed, &[&kind]));
            }),
        }
    }

    pub fn dismiss_info(&self) {
        self.0.state.update(|s| s.info_message = None);
    }

    pub fn show_error(&self, message: String) {
        self.0.state.update(|s| s.error_message = Some(message));
    }

    pub fn dismiss_error(&self) {
        self.0.state.update(|s| s.error_message = None);
    }

    /// Forgets the saved password, so the next start shows the sign-in page, and asks the app to go there now. The
    /// access of agents and the panel ends first: closing the open messages can take a while, and it was allowed for
    /// this account only.
    pub fn sign_out(&self) {
        if self.preferences().read(UserPreferences::shares_calendar) {
            self.preferences().update(UserPreferences::stop_sharing_calendar);
        }
        let _ = self.0.credentials.remove_password(&self.0.session.account.effective_user_name());
        self.0.state.update(|s| s.has_saved_password = false);
        let _ = self.0.notices.send(SettingsNotice::SignedOut);
    }
}

/// The account card's texts.
pub mod account_text {
    use crate::settings::AccountSettings;
    use crate::strings::{fmt, text, S};

    /// How the account signs in, then that closing the window keeps it signed in. The user name is named only when it
    /// differs from the address (the card's title), case aside.
    pub fn description(account: &AccountSettings) -> String {
        let user = account.effective_user_name();
        let sign_in = if user.to_lowercase() == account.email.trim().to_lowercase() {
            text(S::Settings_SignedInPassword).to_owned()
        } else {
            fmt(S::Settings_SignedInAs, &[&user])
        };
        format!("{sign_in} {}", text(S::Settings_CloseKeepsSignedIn))
    }

    /// The words of an address's local part, for initials: "deniz.kaya@sirket.com" → "deniz kaya".
    pub fn name_from_address(address: &str) -> String {
        let local = address.split('@').next().unwrap_or_default();
        local.split(['.', '_', '-', '+']).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ")
    }
}

/// The installed font families, from fontconfig.
pub mod fonts {
    /// `fc-list : family` output: one line per font, its family names separated by commas. Every name once, sorted in
    /// the culture's order.
    pub fn parse_fc_list(output: &str) -> Vec<String> {
        let mut names: Vec<String> = output.lines().flat_map(|line| line.split(',')).map(str::trim).filter(|n| !n.is_empty()).map(str::to_owned).collect();
        names.sort_by(|a, b| crate::format::compare_text(a, b));
        names.dedup();
        names
    }

    /// Runs `fc-list`; no fontconfig (or a failure) is an empty list, and the lists show only "Varsayılan".
    pub fn installed() -> Vec<String> {
        std::process::Command::new("fc-list")
            .args([":", "family"])
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| parse_fc_list(&String::from_utf8_lossy(&o.stdout)))
            .unwrap_or_default()
    }
}

#[cfg(test)]
#[path = "settings_view_tests.rs"]
mod tests;
