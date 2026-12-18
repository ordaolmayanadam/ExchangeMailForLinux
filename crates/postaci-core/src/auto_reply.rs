//! Out of Office ("Otomatik yanıtlar", C# `AutoReplyViewModel`): edited on the settings page, shown as a banner over
//! the mail page while replies go out, with "Kapat" to turn them off. Nothing goes to the server before Save.

use crate::clock::Zone;
use crate::compose::html::plain_text_to_html;
use crate::error_text::describe;
use crate::format::culture;
use crate::format::mail_format::{day_month, short_time};
use crate::message_html::html_to_plain_text;
use crate::model::Model;
use crate::session::MailSession;
use crate::strings::{fmt, text, S};
use chrono::{DateTime, Days, NaiveDate, NaiveTime, TimeZone};
use postaci_ews::model::{AutoReplySettings, AutoReplyState as OofState, ExternalAudience, Time};
use std::sync::Arc;

/// The settings page's form: every field always shown and editable, the switch off too (a reply can be written first
/// and turned on later).
#[derive(Debug, Clone, PartialEq)]
pub struct AutoReplyForm {
    pub is_enabled: bool,
    pub is_scheduled: bool,
    pub start_date: Option<NaiveDate>,
    pub start_time: NaiveTime,
    pub end_date: Option<NaiveDate>,
    pub end_time: NaiveTime,
    pub internal_message: String,
    pub reply_to_external: bool,
    /// 0 only my contacts, 1 everyone outside the organization.
    pub external_audience_index: usize,
    pub external_message: String,
}

fn nine() -> NaiveTime {
    NaiveTime::from_hms_opt(9, 0, 0).unwrap_or_default()
}

impl AutoReplyForm {
    /// Today 09:00 to tomorrow 09:00, replies to everyone outside.
    pub fn starting(today: NaiveDate) -> AutoReplyForm {
        AutoReplyForm {
            is_enabled: false,
            is_scheduled: false,
            start_date: Some(today),
            start_time: nine(),
            end_date: today.checked_add_days(Days::new(1)),
            end_time: nine(),
            internal_message: String::new(),
            reply_to_external: false,
            external_audience_index: 1,
            external_message: String::new(),
        }
    }
}

impl Default for AutoReplyForm {
    fn default() -> Self {
        AutoReplyForm::starting(NaiveDate::default())
    }
}

/// What the banner, the switch's card and the form show.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AutoReplyState {
    /// What the server has, as last loaded or saved.
    pub server_state: Option<AutoReplySettings>,
    /// Replies are being sent now (the banner shows).
    pub is_active: bool,
    pub is_busy: bool,
    pub error_message: Option<String>,
    pub info_message: Option<String>,
    pub form: AutoReplyForm,
    /// The form as last loaded or saved.
    pub saved: Option<AutoReplyForm>,
    /// The time shown on the banner, in the clock's zone ("22 Ekim 18:00").
    until_text: Option<String>,
}

impl AutoReplyState {
    /// The banner over the mail page while replies go out; none otherwise.
    pub fn banner_text(&self) -> Option<String> {
        if !self.is_active {
            return None;
        }
        Some(match &self.until_text {
            Some(until) => fmt(S::AutoReply_ActiveUntil, &[until]),
            None => text(S::AutoReply_Active).to_owned(),
        })
    }

    pub fn can_turn_off(&self) -> bool {
        !self.is_busy
    }

    /// The form differs from what the server has ("Kaydedilmemiş değişiklikler").
    pub fn has_changes(&self) -> bool {
        self.saved.as_ref().is_some_and(|saved| *saved != self.form)
    }

    /// Save waits for a change; before the page could load it is open, so that a press loads first.
    pub fn can_save(&self) -> bool {
        !self.is_busy && (self.has_changes() || self.saved.is_none())
    }
}

/// What the server has, for the switch's card: off, on, on until an end, starting later, or ended (times in the
/// clock's zone, "22 Ekim 18:00"). Never only "Açık"/"Kapalı": the switch says that.
pub fn status(state: Option<&AutoReplySettings>, now: &DateTime<Zone>) -> String {
    let when = |t: &Time| {
        let local = t.with_timezone(&now.timezone()).naive_local();
        format!("{} {}", day_month(local.date()), short_time(culture(), local))
    };
    let Some(state) = state else { return String::new() };
    let now = now.fixed_offset();
    match (state.state, &state.start, &state.end) {
        (OofState::Disabled, _, _) => text(S::AutoReply_StatusOff).to_owned(),
        (OofState::Scheduled, Some(start), _) if now < *start => fmt(S::AutoReply_StatusStarts, &[&when(start)]),
        (OofState::Scheduled, _, Some(end)) if now >= *end => fmt(S::AutoReply_StatusEnded, &[&when(end)]),
        (OofState::Scheduled, _, Some(end)) => fmt(S::AutoReply_StatusUntil, &[&when(end)]),
        _ => text(S::AutoReply_StatusOn).to_owned(),
    }
}

/// Out of Office: loads what the server has, edits it, saves it, and turns it off from the banner.
pub struct AutoReplyViewModel {
    session: Arc<MailSession>,
    state: Model<AutoReplyState>,
}

impl AutoReplyViewModel {
    pub fn new(session: Arc<MailSession>) -> AutoReplyViewModel {
        let today = session.clock.now().date_naive();
        let state = AutoReplyState { form: AutoReplyForm::starting(today), ..AutoReplyState::default() };
        AutoReplyViewModel { session, state: Model::new(state) }
    }

    pub fn state(&self) -> &Model<AutoReplyState> {
        &self.state
    }

    /// The switch's description: what the server has now.
    pub fn status_text(&self) -> String {
        let now = self.session.clock.now();
        self.state.read(|s| status(s.server_state.as_ref(), &now))
    }

    /// Reads the server's settings into the form; a form edited while they came stays as typed (C# overwrote it).
    pub async fn load(&self) {
        self.load_keeping(None).await;
    }

    /// `load`; `typed` (the form as typed before) replaces the server's in the form when it came.
    async fn load_keeping(&self, typed: Option<AutoReplyForm>) {
        let before = self.state.update(|s| {
            s.is_busy = true;
            s.error_message = None;
            s.form.clone()
        });
        let result = self.session.client.get_auto_reply(&self.session.account.email).await;
        self.state.update(|s| {
            s.is_busy = false;
            match result {
                Ok(settings) => {
                    let typed = if s.form != before { Some(s.form.clone()) } else { typed };
                    self.apply(s, settings);
                    if let Some(form) = typed {
                        s.form = form;
                    }
                }
                Err(e) => s.error_message = Some(fmt(S::AutoReply_LoadFailed, &[&describe(&e)])),
            }
        });
    }

    /// Changes the form; nothing goes to the server.
    pub fn edit(&self, f: impl FnOnce(&mut AutoReplyForm)) {
        self.state.update(|s| f(&mut s.form));
    }

    /// "İç yanıtı kopyala": usually the same text goes outside too.
    pub fn copy_internal_reply(&self) {
        self.edit(|f| f.external_message = f.internal_message.clone());
    }

    /// Checks the form and sends it: the dates when scheduled, end after start, an inside text when on. Loads first
    /// when the page never could, keeping what was typed; a failed load stops here (the form would replace what the
    /// server has unseen).
    pub async fn save(&self) {
        self.state.update(|s| {
            s.error_message = None;
            s.info_message = None;
        });
        if self.state.read(|s| s.saved.is_none()) {
            // What was typed is what is sent; an untouched form takes what the server has.
            let today = self.session.clock.now().date_naive();
            let typed = self.state.read(|s| s.form.clone());
            self.load_keeping((typed != AutoReplyForm::starting(today)).then_some(typed)).await;
            if self.state.read(|s| s.saved.is_none()) {
                return;
            }
        }
        let form = self.state.read(|s| s.form.clone());
        let settings = match self.settings_from(&form) {
            Ok(settings) => settings,
            Err(message) => {
                self.state.update(|s| s.error_message = Some(message));
                return;
            }
        };
        let done = if settings.state == OofState::Disabled { S::AutoReply_TurnedOff } else { S::AutoReply_Saved };
        self.send(settings, done).await;
    }

    fn settings_from(&self, f: &AutoReplyForm) -> Result<AutoReplySettings, String> {
        let zone = self.session.clock.now().timezone();
        let local = |d: NaiveDate, t: NaiveTime| zone.from_local_datetime(&d.and_time(t)).earliest().map(|t| t.fixed_offset());
        let (mut start, mut end) = (None, None);
        if f.is_enabled && f.is_scheduled {
            let (Some(sd), Some(ed)) = (f.start_date, f.end_date) else { return Err(text(S::AutoReply_PickDates).to_owned()) };
            let (Some(s), Some(e)) = (local(sd, f.start_time), local(ed, f.end_time)) else { return Err(text(S::AutoReply_PickDates).to_owned()) };
            if e <= s {
                return Err(text(S::Common_EndBeforeStart).to_owned());
            }
            (start, end) = (Some(s), Some(e));
        }
        if f.is_enabled && f.internal_message.trim().is_empty() {
            return Err(text(S::AutoReply_InternalRequired).to_owned());
        }
        Ok(AutoReplySettings {
            state: if !f.is_enabled {
                OofState::Disabled
            } else if f.is_scheduled {
                OofState::Scheduled
            } else {
                OofState::Enabled
            },
            start,
            end,
            internal_reply_html: plain_text_to_html(&f.internal_message),
            external_reply_html: if f.reply_to_external { plain_text_to_html(&f.external_message) } else { String::new() },
            external_audience: match (f.reply_to_external, f.external_audience_index) {
                (false, _) => ExternalAudience::None,
                (true, 0) => ExternalAudience::Known,
                (true, _) => ExternalAudience::All,
            },
        })
    }

    /// "Kapat" on the banner: replies stop, the rest of the settings stay for next time.
    pub async fn turn_off(&self) {
        let current = self.state.update(|s| {
            s.error_message = None;
            s.info_message = None;
            s.server_state.clone()
        });
        let settings = AutoReplySettings {
            state: OofState::Disabled,
            ..current.unwrap_or(AutoReplySettings {
                state: OofState::Disabled,
                start: None,
                end: None,
                internal_reply_html: String::new(),
                external_reply_html: String::new(),
                external_audience: ExternalAudience::None,
            })
        };
        self.send(settings, S::AutoReply_TurnedOff).await;
    }

    async fn send(&self, settings: AutoReplySettings, done: S) {
        self.state.update(|s| s.is_busy = true);
        let result = self.session.client.set_auto_reply(&self.session.account.email, &settings).await;
        self.state.update(|s| {
            s.is_busy = false;
            match result {
                Ok(()) => {
                    self.apply(s, settings);
                    s.info_message = Some(text(done).to_owned());
                }
                Err(e) => s.error_message = Some(fmt(S::AutoReply_SaveFailed, &[&describe(&e)])),
            }
        });
    }

    /// What the server has: the banner, and the form (the texts as plain text; the range only when scheduled, else
    /// the form keeps its dates).
    fn apply(&self, s: &mut AutoReplyState, settings: AutoReplySettings) {
        let now = self.session.clock.now();
        s.is_active = settings.is_active(now.fixed_offset());
        s.until_text = match (settings.state, settings.end) {
            (OofState::Scheduled, Some(end)) => {
                let local = end.with_timezone(&now.timezone()).naive_local();
                Some(format!("{} {}", day_month(local.date()), short_time(culture(), local)))
            }
            _ => None,
        };
        let f = &mut s.form;
        f.is_enabled = settings.state != OofState::Disabled;
        f.is_scheduled = settings.state == OofState::Scheduled;
        if let (OofState::Scheduled, Some(start), Some(end)) = (settings.state, settings.start, settings.end) {
            let (start, end) = (start.with_timezone(&now.timezone()).naive_local(), end.with_timezone(&now.timezone()).naive_local());
            f.start_date = Some(start.date());
            f.start_time = start.time();
            f.end_date = Some(end.date());
            f.end_time = end.time();
        }
        f.internal_message = html_to_plain_text(&settings.internal_reply_html);
        f.external_message = html_to_plain_text(&settings.external_reply_html);
        f.reply_to_external = settings.external_audience != ExternalAudience::None;
        f.external_audience_index = if settings.external_audience == ExternalAudience::Known { 0 } else { 1 };
        s.saved = Some(s.form.clone());
        s.server_state = Some(settings);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mail::fixtures::{clock, ME};
    use crate::preferences::UserPreferences;
    use crate::session::MailSession;
    use crate::settings::AccountSettings;
    use postaci_ews::fake::FakeEwsServer;
    use chrono::{NaiveDate, NaiveTime};
    use std::sync::Arc;

    fn oof(state: &str, end: &str) -> String {
        format!(
            r#"<GetUserOofSettingsResponse xmlns="http://schemas.microsoft.com/exchange/services/2006/messages">
              <ResponseMessage ResponseClass="Success"><ResponseCode>NoError</ResponseCode></ResponseMessage>
              <OofSettings xmlns="http://schemas.microsoft.com/exchange/services/2006/types">
                <OofState>{state}</OofState><ExternalAudience>Known</ExternalAudience>
                <Duration><StartTime>2026-10-19T06:00:00Z</StartTime><EndTime>{end}</EndTime></Duration>
                <InternalReply><Message>&lt;html&gt;&lt;body&gt;İzindeyim.&lt;/body&gt;&lt;/html&gt;</Message></InternalReply>
                <ExternalReply><Message>Out of office.</Message></ExternalReply>
              </OofSettings>
              <AllowExternalOof>All</AllowExternalOof>
            </GetUserOofSettingsResponse>"#
        )
    }

    const SET_OK: &str = r#"<SetUserOofSettingsResponse xmlns="http://schemas.microsoft.com/exchange/services/2006/messages"><ResponseMessage ResponseClass="Success"><ResponseCode>NoError</ResponseCode></ResponseMessage></SetUserOofSettingsResponse>"#;

    fn view(server: &FakeEwsServer) -> AutoReplyViewModel {
        let account = AccountSettings { email: ME.into(), ..AccountSettings::default() };
        AutoReplyViewModel::new(Arc::new(MailSession::new(server.client(), account, UserPreferences::default(), clock())))
    }

    #[tokio::test]
    async fn the_banner_shows_while_replies_go_out_and_says_until_when() {
        let server = FakeEwsServer::new();
        server.on("GetUserOofSettingsRequest", &oof("Scheduled", "2026-10-22T15:00:00Z"));
        let vm = view(&server);
        vm.load().await;
        vm.state().read(|s| {
            assert!(s.is_active);
            assert_eq!(s.banner_text().as_deref(), Some("Otomatik yanıtlar 22 Ekim 18:00 tarihine kadar gönderiliyor."));
            assert_eq!(s.error_message, None);
        });

        let server = FakeEwsServer::new();
        server.on("GetUserOofSettingsRequest", &oof("Enabled", "2026-10-22T15:00:00Z"));
        let vm = view(&server);
        vm.load().await;
        assert_eq!(vm.state().read(|s| s.banner_text()).as_deref(), Some("Otomatik yanıtlar açık. Size gelen iletilere otomatik yanıt gönderiliyor."));
    }

    #[tokio::test]
    async fn no_banner_when_replies_are_off_or_their_time_is_over() {
        for (state, end) in [("Disabled", "2026-10-22T15:00:00Z"), ("Scheduled", "2026-10-20T08:00:00Z")] {
            let server = FakeEwsServer::new();
            server.on("GetUserOofSettingsRequest", &oof(state, end));
            let vm = view(&server);
            vm.load().await;
            assert_eq!(vm.state().read(|s| s.banner_text()), None, "{state}");
        }
    }

    #[tokio::test]
    async fn turning_off_from_the_banner_disables_auto_reply_and_hides_the_banner() {
        let server = FakeEwsServer::new();
        server.on("GetUserOofSettingsRequest", &oof("Scheduled", "2026-10-22T15:00:00Z")).on("SetUserOofSettingsRequest", SET_OK);
        let vm = view(&server);
        vm.load().await;
        assert_eq!(server.request("GetUserOofSettingsRequest").descendants().into_iter().find(|d| d.local() == "Address").unwrap().value(), ME);

        vm.turn_off().await;

        let set = server.request("SetUserOofSettingsRequest");
        let settings = set.descendants().into_iter().find(|d| d.local() == "UserOofSettings").unwrap();
        assert_eq!(settings.elements().map(|e| e.local().to_owned()).collect::<Vec<_>>(), ["OofState", "ExternalAudience", "Duration", "InternalReply", "ExternalReply"]);
        assert_eq!(settings.elements().next().unwrap().value(), "Disabled");
        vm.state().read(|s| {
            assert!(!s.is_active);
            assert_eq!(s.banner_text(), None);
            assert_eq!(s.info_message.as_deref(), Some("Otomatik yanıtlar kapatıldı."));
        });
    }

    #[tokio::test]
    async fn a_failed_load_says_so_and_shows_no_banner() {
        let server = FakeEwsServer::new();
        server.on_reply("GetUserOofSettingsRequest", postaci_ews::fake::FakeReply::Status(500, "boom".into()));
        let vm = view(&server);
        vm.load().await;
        vm.state().read(|s| {
            assert!(s.error_message.as_deref().is_some_and(|e| e.starts_with("Otomatik yanıt ayarları okunamadı: ")));
            assert_eq!(s.banner_text(), None);
        });
    }

    fn at(h: u32, m: u32) -> NaiveTime {
        NaiveTime::from_hms_opt(h, m, 0).unwrap()
    }

    fn day(d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 10, d).unwrap()
    }

    /// The last SetUserOofSettings request's settings.
    fn sent(server: &FakeEwsServer) -> postaci_ews::xml::El {
        let set = server.requests().into_iter().rfind(|r| r.name == "SetUserOofSettingsRequest").expect("a save");
        set.descendants().into_iter().find(|d| d.local() == "UserOofSettings").unwrap().clone()
    }

    fn asked(server: &FakeEwsServer, op: &str) -> bool {
        server.requests().iter().any(|r| r.name == op)
    }

    fn child(el: &postaci_ews::xml::El, name: &str) -> String {
        el.descendants().into_iter().find(|d| d.local() == name).map(|d| d.value()).unwrap_or_default()
    }

    #[tokio::test]
    async fn the_form_starts_today_and_ends_tomorrow_at_nine() {
        let vm = view(&FakeEwsServer::new());
        let f = vm.state().read(|s| s.form.clone());
        assert_eq!((f.start_date, f.start_time, f.end_date, f.end_time), (Some(day(20)), at(9, 0), Some(day(21)), at(9, 0)));
        assert_eq!(f.external_audience_index, 1, "everyone");
        assert!(vm.state().read(|s| s.can_save()), "before a load: open, so that a press loads first");
    }

    #[tokio::test]
    async fn loading_fills_the_form_as_plain_text() {
        let server = FakeEwsServer::new();
        server.on("GetUserOofSettingsRequest", &oof("Enabled", "2026-10-22T15:00:00Z"));
        let vm = view(&server);
        vm.load().await;
        let f = vm.state().read(|s| s.form.clone());
        assert!(f.is_enabled && !f.is_scheduled);
        assert_eq!(f.internal_message, "İzindeyim.");
        assert_eq!(f.external_message, "Out of office.");
        assert!(f.reply_to_external);
        assert_eq!(f.external_audience_index, 0, "known");
        assert!(!vm.state().read(|s| s.has_changes()));
        assert!(!vm.state().read(|s| s.can_save()));
    }

    #[tokio::test]
    async fn the_range_is_filled_only_when_scheduled() {
        let server = FakeEwsServer::new();
        server.on("GetUserOofSettingsRequest", &oof("Scheduled", "2026-10-22T15:00:00Z"));
        let vm = view(&server);
        vm.load().await;
        let f = vm.state().read(|s| s.form.clone());
        // In the clock's zone (UTC+3).
        assert_eq!((f.start_date, f.start_time, f.end_date, f.end_time), (Some(day(19)), at(9, 0), Some(day(22)), at(18, 0)));

        let server = FakeEwsServer::new();
        server.on("GetUserOofSettingsRequest", &oof("Enabled", "2026-10-22T15:00:00Z"));
        let vm = view(&server);
        vm.load().await;
        let f = vm.state().read(|s| s.form.clone());
        assert_eq!((f.start_date, f.end_date), (Some(day(20)), Some(day(21))), "the defaults stay");
    }

    #[tokio::test]
    async fn turning_a_switch_back_leaves_nothing_to_save() {
        let server = FakeEwsServer::new();
        server.on("GetUserOofSettingsRequest", &oof("Disabled", "2026-10-22T15:00:00Z"));
        let vm = view(&server);
        vm.load().await;
        vm.edit(|f| f.is_enabled = true);
        assert!(vm.state().read(|s| s.has_changes() && s.can_save()));
        vm.edit(|f| f.is_enabled = false);
        assert!(!vm.state().read(|s| s.has_changes() || s.can_save()));
    }

    #[tokio::test]
    async fn save_before_a_load_loads_first() {
        let server = FakeEwsServer::new();
        server.on("GetUserOofSettingsRequest", &oof("Disabled", "2026-10-22T15:00:00Z")).on("SetUserOofSettingsRequest", SET_OK);
        let vm = view(&server);
        vm.save().await;
        assert!(asked(&server, "GetUserOofSettingsRequest"), "loaded first");
        // What the load brought is what is saved: replies stay off.
        assert_eq!(child(&sent(&server), "OofState"), "Disabled");
    }

    #[tokio::test]
    async fn what_was_typed_after_a_failed_load_is_what_saving_sends() {
        let server = FakeEwsServer::new();
        server
            .on_reply("GetUserOofSettingsRequest", postaci_ews::fake::FakeReply::Status(500, "boom".into()))
            .on("GetUserOofSettingsRequest", &oof("Disabled", "2026-10-22T15:00:00Z"))
            .on("SetUserOofSettingsRequest", SET_OK);
        let vm = view(&server);
        vm.load().await;
        vm.edit(|f| {
            f.is_enabled = true;
            f.internal_message = "İzindeyim".into();
        });
        vm.save().await;
        // Saving loads first (the server's state is needed), but sends the form as typed, not the server's.
        let body = sent(&server);
        assert_eq!(child(&body, "OofState"), "Enabled");
        assert!(child(&body, "Message").contains("İzindeyim"));
        assert_eq!(vm.state().read(|s| s.info_message.clone()).as_deref(), Some(text(S::AutoReply_Saved)));
    }

    #[tokio::test]
    async fn an_edit_made_while_loading_is_kept() {
        let server = FakeEwsServer::new();
        let vm = Arc::new(view(&server));
        let typing = vm.clone();
        server.on_fn("GetUserOofSettingsRequest", move |_| {
            typing.edit(|f| f.internal_message = "Yazılan".into());
            oof("Disabled", "2026-10-22T15:00:00Z")
        });
        vm.load().await;
        vm.state().read(|s| {
            assert_eq!(s.form.internal_message, "Yazılan", "the server's text does not replace what was typed meanwhile");
            assert!(s.has_changes());
            assert!(s.server_state.is_some());
        });
    }

    #[tokio::test]
    async fn save_checks_dates_order_and_the_internal_text() {
        let server = FakeEwsServer::new();
        server.on("GetUserOofSettingsRequest", &oof("Disabled", "2026-10-22T15:00:00Z")).on("SetUserOofSettingsRequest", SET_OK);
        let vm = view(&server);
        vm.load().await;
        vm.edit(|f| {
            f.is_enabled = true;
            f.is_scheduled = true;
            f.end_date = None;
        });
        vm.save().await;
        assert_eq!(vm.state().read(|s| s.error_message.clone()).as_deref(), Some(text(S::AutoReply_PickDates)));
        vm.edit(|f| {
            f.end_date = Some(day(19));
        });
        vm.save().await;
        assert_eq!(vm.state().read(|s| s.error_message.clone()).as_deref(), Some(text(S::Common_EndBeforeStart)));
        vm.edit(|f| {
            f.end_date = Some(day(25));
            f.internal_message = "  ".into();
        });
        vm.save().await;
        assert_eq!(vm.state().read(|s| s.error_message.clone()).as_deref(), Some(text(S::AutoReply_InternalRequired)));
        assert!(!asked(&server, "SetUserOofSettingsRequest"), "nothing was sent");
    }

    #[tokio::test]
    async fn save_sends_state_times_html_and_audience() {
        let server = FakeEwsServer::new();
        server.on("GetUserOofSettingsRequest", &oof("Disabled", "2026-10-22T15:00:00Z")).on("SetUserOofSettingsRequest", SET_OK);
        let vm = view(&server);
        vm.load().await;
        vm.edit(|f| {
            f.is_enabled = true;
            f.is_scheduled = true;
            f.start_date = Some(day(23));
            f.start_time = at(9, 0);
            f.end_date = Some(day(30));
            f.end_time = at(18, 30);
            f.internal_message = "İzindeyim.\n30'unda dönerim.".into();
            f.reply_to_external = true;
            f.external_audience_index = 0;
            f.external_message = "Out of office.".into();
        });
        vm.save().await;
        let set = sent(&server);
        assert_eq!(child(&set, "OofState"), "Scheduled");
        assert_eq!(child(&set, "ExternalAudience"), "Known");
        assert_eq!(child(&set, "StartTime"), "2026-10-23T06:00:00Z");
        assert_eq!(child(&set, "EndTime"), "2026-10-30T15:30:00Z");
        let internal = set.descendants().into_iter().find(|d| d.local() == "InternalReply").unwrap();
        assert!(child(internal, "Message").contains("İzindeyim.<br>"), "{}", child(internal, "Message"));

        // The outside reply off: no outside text goes.
        vm.edit(|f| f.reply_to_external = false);
        vm.save().await;
        let set = sent(&server);
        assert_eq!(child(&set, "ExternalAudience"), "None");
        let external = set.descendants().into_iter().find(|d| d.local() == "ExternalReply").unwrap();
        assert_eq!(child(external, "Message"), "");
    }

    #[tokio::test]
    async fn a_saved_form_has_nothing_to_save_and_says_saved() {
        let server = FakeEwsServer::new();
        server.on("GetUserOofSettingsRequest", &oof("Disabled", "2026-10-22T15:00:00Z")).on("SetUserOofSettingsRequest", SET_OK);
        let vm = view(&server);
        vm.load().await;
        vm.edit(|f| {
            f.is_enabled = true;
            f.internal_message = "İzindeyim.".into();
        });
        vm.save().await;
        vm.state().read(|s| {
            assert_eq!(s.info_message.as_deref(), Some(text(S::AutoReply_Saved)));
            assert!(!s.has_changes());
            assert!(s.is_active, "the banner shows too");
            assert_eq!(s.error_message, None);
        });
    }

    #[tokio::test]
    async fn turning_off_from_the_form_says_turned_off() {
        let server = FakeEwsServer::new();
        server.on("GetUserOofSettingsRequest", &oof("Enabled", "2026-10-22T15:00:00Z")).on("SetUserOofSettingsRequest", SET_OK);
        let vm = view(&server);
        vm.load().await;
        vm.edit(|f| f.is_enabled = false);
        vm.save().await;
        assert_eq!(child(&sent(&server), "OofState"), "Disabled");
        assert_eq!(vm.state().read(|s| s.info_message.clone()).as_deref(), Some(text(S::AutoReply_TurnedOff)));
    }

    #[tokio::test]
    async fn turning_off_from_the_banner_turns_the_forms_switch_off() {
        let server = FakeEwsServer::new();
        server.on("GetUserOofSettingsRequest", &oof("Enabled", "2026-10-22T15:00:00Z")).on("SetUserOofSettingsRequest", SET_OK);
        let vm = view(&server);
        vm.load().await;
        vm.turn_off().await;
        vm.state().read(|s| {
            assert!(!s.form.is_enabled);
            assert!(!s.has_changes());
        });
    }

    #[tokio::test]
    async fn a_failed_save_keeps_what_was_typed() {
        let server = FakeEwsServer::new();
        server
            .on("GetUserOofSettingsRequest", &oof("Disabled", "2026-10-22T15:00:00Z"))
            .on_reply("SetUserOofSettingsRequest", postaci_ews::fake::FakeReply::Status(500, "boom".into()));
        let vm = view(&server);
        vm.load().await;
        vm.edit(|f| {
            f.is_enabled = true;
            f.internal_message = "İzindeyim.".into();
        });
        vm.save().await;
        vm.state().read(|s| {
            assert!(s.error_message.as_deref().is_some_and(|e| e.starts_with(&text(S::AutoReply_SaveFailed).replace("{0}", ""))));
            assert_eq!(s.form.internal_message, "İzindeyim.");
            assert!(s.has_changes());
        });
    }

    #[test]
    fn the_status_says_until_or_starts_or_ended() {
        let now = clock().now();
        let t = |s: &str| chrono::DateTime::parse_from_rfc3339(s).unwrap();
        let settings = |state, start: Option<&str>, end: Option<&str>| AutoReplySettings {
            state,
            start: start.map(t),
            end: end.map(t),
            internal_reply_html: String::new(),
            external_reply_html: String::new(),
            external_audience: ExternalAudience::None,
        };
        assert_eq!(status(None, &now), "");
        assert_eq!(status(Some(&settings(OofState::Disabled, None, None)), &now), text(S::AutoReply_StatusOff));
        assert_eq!(status(Some(&settings(OofState::Enabled, None, None)), &now), text(S::AutoReply_StatusOn));
        let scheduled = |start, end| status(Some(&settings(OofState::Scheduled, Some(start), Some(end))), &now);
        assert_eq!(scheduled("2026-10-19T06:00:00Z", "2026-10-22T15:00:00Z"), "Açık · bitiş: 22 Ekim 18:00");
        assert_eq!(scheduled("2026-10-23T06:00:00Z", "2026-10-24T15:00:00Z"), "Zamanlandı · başlangıç: 23 Ekim 09:00");
        assert_eq!(scheduled("2026-10-10T06:00:00Z", "2026-10-12T15:00:00Z"), "Süresi doldu · bitiş: 12 Ekim 18:00");
    }

    #[test]
    fn the_auto_reply_switch_does_not_repeat_on_or_off() {
        let now = clock().now();
        let off = AutoReplySettings {
            state: OofState::Disabled,
            start: None,
            end: None,
            internal_reply_html: String::new(),
            external_reply_html: String::new(),
            external_audience: ExternalAudience::None,
        };
        let on = AutoReplySettings { state: OofState::Enabled, ..off.clone() };
        let (off, on) = (status(Some(&off), &now), status(Some(&on), &now));
        assert_ne!(off, text(S::Common_Off));
        assert_ne!(on, text(S::Common_On));
        assert!(off.ends_with('.') && on.ends_with('.'));
    }

    #[tokio::test]
    async fn copy_internal_reply_copies() {
        let vm = view(&FakeEwsServer::new());
        vm.edit(|f| f.internal_message = "İzindeyim.".into());
        vm.copy_internal_reply();
        assert_eq!(vm.state().read(|s| s.form.external_message.clone()), "İzindeyim.");
    }
}
