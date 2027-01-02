use super::*;
use crate::clock::Clock;
use crate::preferences::MarkAsReadMode;
use crate::settings::{AccountSettings, MemoryCredentialStore};
use chrono::NaiveTime;
use postaci_ews::fake::FakeEwsServer;
use secrecy::SecretString;

fn settings_with(account: AccountSettings, credentials: Arc<dyn CredentialStore>, fonts: Vec<String>) -> SettingsViewModel {
    let server = FakeEwsServer::new();
    let session = MailSession::new(server.client(), account, UserPreferences::default(), Clock::system());
    SettingsViewModel::new(Arc::new(session), credentials, fonts, Model::new(None))
}

fn deniz() -> AccountSettings {
    AccountSettings { email: "deniz.kaya@sirket.example".into(), ..AccountSettings::default() }
}

fn settings() -> SettingsViewModel {
    settings_with(deniz(), Arc::new(MemoryCredentialStore::default()), Vec::new())
}

fn saved_password() -> Arc<dyn CredentialStore> {
    let store = MemoryCredentialStore::default();
    store.save_password("deniz.kaya@sirket.example", &SecretString::from("parola")).unwrap();
    Arc::new(store)
}

fn prefs(vm: &SettingsViewModel) -> UserPreferences {
    vm.preferences().snapshot()
}

#[test]
fn closed_cards_show_what_is_chosen() {
    let vm = settings();
    let default = text(S::Settings_DefaultFont);
    assert_eq!(vm.interface_summary(), format!("{default} · {}", text(S::Settings_SizeNormal)));
    assert_eq!(vm.reading_summary(), format!("{default} · {}", zoom_label(100)));
    vm.set_compose_font_size_index(4);
    assert!(vm.compose_summary().ends_with("· 14 pt"), "{}", vm.compose_summary());
    vm.set_ui_text_scale_index(2);
    vm.set_reading_zoom_index(4);
    assert!(vm.interface_summary().ends_with(text(S::Settings_SizeLarge)));
    assert!(vm.reading_summary().ends_with(&zoom_label(125)));
}

#[test]
fn zoom_labels_follow_the_interface_language() {
    assert_eq!(zoom_label_in(crate::strings::Lang::Tr, 125), "%125");
    assert_eq!(zoom_label_in(crate::strings::Lang::En, 125), "125%");
}

#[test]
fn quiet_hours_show_off_or_their_range() {
    let vm = settings();
    vm.preferences().update(|p| p.quiet_hours_enabled = false);
    assert_eq!(vm.quiet_hours_summary(), text(S::Common_Off));
    vm.preferences().update(|p| {
        p.quiet_hours_enabled = true;
        p.quiet_weekends = false;
    });
    vm.set_quiet_start(NaiveTime::from_hms_opt(18, 0, 0).unwrap());
    vm.set_quiet_end(NaiveTime::from_hms_opt(9, 0, 0).unwrap());
    assert_eq!(vm.quiet_hours_summary(), "18:00 – 09:00");
    vm.preferences().update(|p| p.quiet_weekends = true);
    assert_eq!(vm.quiet_hours_summary(), fmt(S::Settings_QuietSummaryWeekends, &[&"18:00 – 09:00"]));
}

#[test]
fn quiet_times_are_stored_as_hours_and_minutes_and_default_when_unreadable() {
    let vm = settings();
    vm.set_quiet_start(NaiveTime::from_hms_opt(7, 45, 30).unwrap());
    assert_eq!(prefs(&vm).quiet_start, "07:45");
    vm.preferences().update(|p| {
        p.quiet_start = "yarın".into();
        p.quiet_end = "".into();
    });
    assert_eq!(vm.quiet_start(), NaiveTime::from_hms_opt(18, 0, 0).unwrap());
    assert_eq!(vm.quiet_end(), NaiveTime::from_hms_opt(9, 0, 0).unwrap());
}

#[test]
fn the_signature_is_saved_only_when_it_changed() {
    let vm = settings();
    vm.preferences().update(|p| p.signature = "Eski".into());
    assert!(vm.save_signature("<b>Deniz</b>"));
    assert_eq!(prefs(&vm).signature_html, "<b>Deniz</b>");
    assert_eq!(prefs(&vm).signature, "", "the old plain signature goes with the first save");
    assert!(!vm.save_signature("<b>Deniz</b>"));
    assert!(vm.save_signature("<br>"));
    assert_eq!(prefs(&vm).signature_html, "");
    assert!(vm.save_signature("<img src=\"data:image/png;base64,AA\">"), "a picture alone is a signature");
    assert_eq!(vm.state().read(|s| s.info_message.clone()), None);
}

#[test]
fn the_editor_opens_an_old_plain_signature_as_html() {
    let vm = settings();
    vm.preferences().update(|p| p.signature = "Ali Veli\nBT".into());
    let html = vm.signature_html();
    assert!(html.contains("Ali Veli") && html.contains("BT"), "{html}");
    vm.preferences().update(|p| p.signature_html = "<b>Yeni</b>".into());
    assert_eq!(vm.signature_html(), "<b>Yeni</b>", "the HTML one wins");
}

#[test]
fn the_password_row_says_where_it_is_or_that_there_is_none() {
    let vm = settings_with(deniz(), saved_password(), Vec::new());
    assert!(vm.has_saved_password());
    assert_eq!(vm.password_description(), text(S::Settings_PasswordSavedHint));
    assert!(vm.password_description().contains("Secret Service"));
    vm.show_error("Parola sistem anahtarlığından silinemedi (keyring locked or not reachable).".into());
    vm.forget_password();
    assert!(!vm.has_saved_password());
    assert_eq!(vm.state().read(|s| s.error_message.clone()), None, "an earlier refusal's error goes");
    assert_eq!(vm.password_description(), text(S::Settings_PasswordNotSaved));
    assert_eq!(vm.state().read(|s| s.info_message.clone()).as_deref(), Some(text(S::Settings_PasswordForgotten)));
}

/// A keyring that keeps the password and refuses to delete it (locked, or the service gone).
struct RefusingStore;

impl CredentialStore for RefusingStore {
    fn get_password(&self, _user: &str) -> Option<SecretString> {
        Some(SecretString::from("parola"))
    }
    fn save_password(&self, _user: &str, _password: &SecretString) -> Result<(), String> {
        Ok(())
    }
    fn remove_password(&self, _user: &str) -> Result<(), String> {
        Err("keyring locked or not reachable".into())
    }
    fn is_available(&self) -> bool {
        true
    }
}

#[test]
fn a_password_the_keyring_will_not_delete_is_not_said_to_be_deleted() {
    let vm = settings_with(deniz(), Arc::new(RefusingStore), Vec::new());
    vm.forget_password();
    assert!(vm.has_saved_password());
    vm.state().read(|s| {
        assert_eq!(s.info_message, None);
        assert_eq!(s.error_message.as_deref(), Some(fmt(S::Credentials_DeleteFailed, &[&"keyring locked or not reachable"]).as_str()));
    });
}

#[test]
fn the_accounts_initials_come_from_the_words_of_its_address() {
    for (address, name) in [("deniz.kaya@sirket.com", "deniz kaya"), ("mert_yilmaz+is@sirket.com", "mert yilmaz is"), ("ayse@sirket.com", "ayse"), ("", "")] {
        assert_eq!(account_text::name_from_address(address), name);
    }
    assert_eq!(crate::format::avatar::initials(&account_text::name_from_address("deniz.kaya@sirket.com")), "DK");
    assert_eq!(settings().account_name(), "deniz kaya");
}

#[test]
fn the_account_description_names_the_user_only_when_it_differs() {
    let close = text(S::Settings_CloseKeepsSignedIn);
    assert_eq!(account_text::description(&deniz()), format!("{} {close}", text(S::Settings_SignedInPassword)));
    let other = AccountSettings { user_name: "SIRKET\\dkaya".into(), ..deniz() };
    assert_eq!(account_text::description(&other), format!("{} {close}", fmt(S::Settings_SignedInAs, &[&"SIRKET\\dkaya"])));
    let same = AccountSettings { user_name: "Deniz.Kaya@sirket.example".into(), ..deniz() };
    assert!(account_text::description(&same).starts_with(text(S::Settings_SignedInPassword)), "case aside");
}

#[test]
fn font_choices_map_default_label_and_flag_restart_for_interface_changes() {
    let vm = settings_with(deniz(), Arc::new(MemoryCredentialStore::default()), vec!["Verdana".into(), "Arial".into(), "Arial".into()]);
    let default = text(S::Settings_DefaultFont).to_owned();
    assert_eq!(vm.font_choices(), vec![default.clone(), "Arial".into(), "Verdana".into()]);
    let mut changes = vm.state().subscribe();
    vm.set_fonts(vec!["Noto Sans".into()]);
    assert_eq!(vm.font_choices(), vec![default.clone(), "Noto Sans".into()]);
    assert!(changes.has_changed().unwrap(), "the page redraws");
    changes.mark_unchanged();
    vm.set_fonts(vec!["Verdana".into(), "Arial".into()]);
    assert_eq!(vm.ui_font_choice(), default);
    assert!(!vm.is_restart_needed());
    vm.set_reading_font_choice("Verdana");
    vm.set_reading_zoom_index(4);
    assert!(!vm.is_restart_needed(), "reading settings apply live");
    vm.set_ui_font_choice("Arial");
    vm.set_ui_text_scale_index(2);
    assert!(vm.is_restart_needed());
    assert_eq!(prefs(&vm).ui_font_family, "Arial");
    assert_eq!(prefs(&vm).ui_text_scale, 115);
    assert_eq!(prefs(&vm).reading_zoom, 125);
    vm.set_ui_font_choice(&default);
    vm.set_ui_text_scale_index(1);
    assert!(!vm.is_restart_needed());
    assert_eq!(prefs(&vm).ui_font_family, "");
}

#[test]
fn the_delay_box_takes_one_to_a_hundred_and_twenty() {
    let vm = settings();
    vm.set_mark_as_read_index(1);
    assert!(vm.is_delay_enabled());
    assert_eq!(prefs(&vm).mark_as_read, MarkAsReadMode::AfterDelay);
    for (typed, kept) in [(Some(0), 1), (Some(500), 120), (Some(30), 30), (None, 5)] {
        vm.set_mark_as_read_delay(typed);
        assert_eq!(prefs(&vm).mark_as_read_delay_seconds, kept, "{typed:?}");
    }
    vm.set_mark_as_read_index(9);
    assert_eq!(vm.mark_as_read_index(), 2);
    assert!(!vm.is_delay_enabled());
}

#[test]
fn an_unknown_refresh_interval_is_the_first_choice() {
    let vm = settings();
    vm.preferences().update(|p| p.refresh_interval_seconds = 45);
    assert_eq!(vm.refresh_index(), 0);
    vm.set_refresh_index(3);
    assert_eq!(prefs(&vm).refresh_interval_seconds, 300);
}

#[test]
fn an_unknown_language_is_the_system() {
    let vm = settings();
    vm.preferences().update(|p| p.language = "de".into());
    assert_eq!(vm.language_index(), 0);
    vm.set_language_index(2);
    assert_eq!(prefs(&vm).language, "en");
    assert!(vm.is_language_restart_needed());
}

#[test]
fn the_title_bar_needs_a_restart() {
    let vm = settings();
    assert_eq!(vm.title_bar_index(), 0);
    assert!(!vm.is_title_bar_restart_needed());
    vm.set_title_bar_index(1);
    assert!(prefs(&vm).system_title_bar);
    assert!(vm.is_title_bar_restart_needed());
    vm.set_title_bar_index(0);
    assert!(!vm.is_title_bar_restart_needed());
}

#[test]
fn restarts_compare_with_how_the_app_started_not_with_the_sign_in() {
    // Changed, then signed out and in again: the window still runs as it started, so the bars stay.
    let vm = settings();
    let started = UserPreferences { system_title_bar: true, language: "en".into(), ui_text_scale: 115, ..prefs(&vm) };
    let vm = vm.started_with(started);
    assert!(vm.is_title_bar_restart_needed());
    assert!(vm.is_language_restart_needed());
    assert!(vm.is_restart_needed());
}

#[test]
fn indexes_write_their_preferences() {
    let vm = settings();
    vm.set_theme_index(2);
    vm.set_message_density_index(0);
    vm.set_folder_density_index(1);
    let p = prefs(&vm);
    assert_eq!(p.theme, crate::preferences::AppTheme::Dark);
    assert!(p.compact_message_list);
    assert!(!p.compact_folder_list);
    assert_eq!((vm.theme_index(), vm.message_density_index(), vm.folder_density_index()), (2, 0, 1));
    assert_eq!(vm.preview_lines_index(), 0);
    vm.set_preview_lines_index(1);
    assert_eq!((prefs(&vm).message_preview_lines, vm.preview_lines_index()), (2, 1));
    // A number the list does not offer, written in the file by hand, shows the nearest choice.
    for (stored, index) in [(0, 0), (9, 1)] {
        vm.preferences().update(|p| p.message_preview_lines = stored);
        assert_eq!(vm.preview_lines_index(), index);
    }
    vm.set_meeting_hosts("  meet.sirket.example \n");
    assert_eq!(prefs(&vm).meeting_hosts, "meet.sirket.example");
}

#[test]
fn fc_list_output_becomes_a_sorted_font_list() {
    let out = "DejaVu Sans,DejaVu Sans Condensed\nNoto Sans\n  Cantarell \nNoto Sans\n\nÇağ Sans\nZilla Slab\n";
    assert_eq!(fonts::parse_fc_list(out), ["Cantarell", "Çağ Sans", "DejaVu Sans", "DejaVu Sans Condensed", "Noto Sans", "Zilla Slab"]);
}

#[test]
fn signing_out_forgets_the_password_and_says_so() {
    let credentials = saved_password();
    let vm = settings_with(deniz(), credentials.clone(), Vec::new());
    let mut notices = vm.notices();
    vm.preferences().update(|p| (p.share_calendar_agents, p.share_calendar_panel) = (true, true));
    vm.sign_out();
    // At once, not when the windows are closed; and the next account is asked anew.
    assert!(!vm.preferences().read(|p| p.shares_calendar()), "agents and the panel do not read the calendar any more");
    assert!(credentials.get_password("deniz.kaya@sirket.example").is_none());
    assert_eq!(notices.try_recv().unwrap(), SettingsNotice::SignedOut);
    vm.restart();
    assert_eq!(notices.try_recv().unwrap(), SettingsNotice::RestartRequested);
}

#[test]
fn the_save_error_is_the_savers() {
    let server = FakeEwsServer::new();
    let session = MailSession::new(server.client(), deniz(), UserPreferences::default(), Clock::system());
    let error = Model::new(Some("Ayarlar kaydedilemedi: disk dolu".to_owned()));
    let vm = SettingsViewModel::new(Arc::new(session), Arc::new(MemoryCredentialStore::default()), Vec::new(), error);
    assert_eq!(vm.error_message().as_deref(), Some("Ayarlar kaydedilemedi: disk dolu"));
}

#[test]
fn a_failed_restart_is_told_until_closed() {
    let vm = settings();
    vm.show_error("Yeniden başlatılamadı".into());
    assert_eq!(vm.state().read(|s| s.error_message.clone()).as_deref(), Some("Yeniden başlatılamadı"));
    vm.dismiss_error();
    assert_eq!(vm.state().read(|s| s.error_message.clone()), None);
}

/// A startup service in memory; it can be made to fail.
#[derive(Default)]
struct FakeStartup {
    on: std::sync::Mutex<bool>,
    fails: bool,
}

impl StartupService for FakeStartup {
    fn state(&self) -> StartupState {
        if *self.on.lock().unwrap() { StartupState::Enabled } else { StartupState::Disabled }
    }

    fn set(&self, on: bool) -> Result<StartupState, String> {
        if self.fails {
            return Err("salt okunur".into());
        }
        *self.on.lock().unwrap() = on;
        Ok(self.state())
    }
}

#[test]
fn start_at_login_is_applied_through_its_service() {
    assert!(!settings().can_start_at_login(), "no service: no card");
    let service = Arc::new(FakeStartup::default());
    let vm = settings().with_startup(service.clone());
    assert!(vm.can_start_at_login() && !vm.start_at_login());
    vm.set_start_at_login(true);
    assert!(vm.start_at_login() && *service.on.lock().unwrap());
    // Turned off in the desktop's startup settings: read again when the page opens.
    *service.on.lock().unwrap() = false;
    vm.load_startup();
    assert!(!vm.start_at_login());

    let failing = settings().with_startup(Arc::new(FakeStartup { fails: true, ..FakeStartup::default() }));
    failing.set_start_at_login(true);
    assert!(!failing.start_at_login());
    assert_eq!(failing.state().read(|s| s.error_message.clone()), Some(fmt(S::Settings_StartupChangeFailed, &[&"salt okunur"])));
}
