//! Out of Office ("Otomatik yanıtlar", C# `AutoReplyViewModel`): in this stage only its banner over the mail page,
//! shown while replies are going out, with "Kapat" to turn them off. Editing comes with the settings page.

use crate::error_text::describe;
use crate::format::culture;
use crate::format::mail_format::{day_month, short_time};
use crate::model::Model;
use crate::session::MailSession;
use crate::strings::{fmt, text, S};
use postaci_ews::model::{AutoReplySettings, AutoReplyState as OofState, ExternalAudience};
use std::sync::Arc;

/// What the banner and the "Kapat" button show.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AutoReplyState {
    /// What the server has, as last loaded or saved.
    pub server_state: Option<AutoReplySettings>,
    /// Replies are being sent now (the banner shows).
    pub is_active: bool,
    pub is_busy: bool,
    pub error_message: Option<String>,
    pub info_message: Option<String>,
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
}

/// Out of Office for the banner: loads what the server has, and turns it off.
pub struct AutoReplyViewModel {
    session: Arc<MailSession>,
    state: Model<AutoReplyState>,
}

impl AutoReplyViewModel {
    pub fn new(session: Arc<MailSession>) -> AutoReplyViewModel {
        AutoReplyViewModel { session, state: Model::new(AutoReplyState::default()) }
    }

    pub fn state(&self) -> &Model<AutoReplyState> {
        &self.state
    }

    pub async fn load(&self) {
        self.state.update(|s| {
            s.is_busy = true;
            s.error_message = None;
        });
        let result = self.session.client.get_auto_reply(&self.session.account.email).await;
        self.state.update(|s| {
            s.is_busy = false;
            match result {
                Ok(settings) => self.apply(s, settings),
                Err(e) => s.error_message = Some(fmt(S::AutoReply_LoadFailed, &[&describe(&e)])),
            }
        });
    }

    /// "Kapat" on the banner: replies stop, the rest of the settings stay for next time.
    pub async fn turn_off(&self) {
        let current = self.state.update(|s| {
            s.is_busy = true;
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
        let result = self.session.client.set_auto_reply(&self.session.account.email, &settings).await;
        self.state.update(|s| {
            s.is_busy = false;
            match result {
                Ok(()) => {
                    self.apply(s, settings);
                    s.info_message = Some(text(S::AutoReply_TurnedOff).to_owned());
                }
                Err(e) => s.error_message = Some(fmt(S::AutoReply_SaveFailed, &[&describe(&e)])),
            }
        });
    }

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
}
