//! Automatic replies (Out of Office) settings: the Windows version's `EwsClient.AutoReply.cs`.

use chrono::{Duration, Utc};

use crate::client::{parse_time, ChildExt, EwsClient};
use crate::error::{EwsError, InputProblem};
use crate::model::{AutoReplySettings, AutoReplyState, ExternalAudience};
use crate::ops::calendar::ews_date;
use crate::xml::{m, ns, t, El};

/// OOF operations answer with a single ResponseMessage instead of the usual ResponseMessages list.
fn ensure_oof_success(response: &El) -> Result<(), EwsError> {
    let message = response
        .elements()
        .find(|e| e.local() == "ResponseMessage")
        .ok_or_else(|| EwsError::Malformed("no response message".into()))?;
    if message.attr_value("ResponseClass") != Some("Error") {
        return Ok(());
    }
    let text = |name: &str| message.elements().find(|e| e.local() == name).map(El::value);
    let code = text("ResponseCode");
    let message = text("MessageText").or_else(|| code.clone()).unwrap_or_default();
    Err(EwsError::Server { code, message })
}

fn state_name(s: AutoReplyState) -> &'static str {
    match s {
        AutoReplyState::Disabled => "Disabled",
        AutoReplyState::Enabled => "Enabled",
        AutoReplyState::Scheduled => "Scheduled",
    }
}

fn audience_name(a: ExternalAudience) -> &'static str {
    match a {
        ExternalAudience::None => "None",
        ExternalAudience::Known => "Known",
        ExternalAudience::All => "All",
    }
}

impl EwsClient {
    /// The Out of Office (automatic replies) settings of `mailbox`.
    pub async fn get_auto_reply(&self, mailbox: &str) -> Result<AutoReplySettings, EwsError> {
        let request = m("GetUserOofSettingsRequest").child(t("Mailbox").child(t("Address").text(mailbox)));
        let response = self.execute(request, false).await?;
        ensure_oof_success(&response)?;
        let settings = response.get(ns::T, "OofSettings").ok_or_else(|| EwsError::Malformed("OofSettings missing".into()))?;
        let duration = settings.get(ns::T, "Duration");
        let time = |name: &str| duration.and_then(|d| d.t_str(name)).filter(|v| !v.trim().is_empty()).and_then(|v| parse_time(&v));
        let reply = |name: &str| settings.get(ns::T, name).and_then(|r| r.t_str("Message")).unwrap_or_default();
        Ok(AutoReplySettings {
            state: match settings.t_str("OofState").as_deref() {
                Some("Enabled") => AutoReplyState::Enabled,
                Some("Scheduled") => AutoReplyState::Scheduled,
                _ => AutoReplyState::Disabled,
            },
            start: time("StartTime"),
            end: time("EndTime"),
            internal_reply_html: reply("InternalReply"),
            external_reply_html: reply("ExternalReply"),
            external_audience: match settings.t_str("ExternalAudience").as_deref() {
                Some("Known") => ExternalAudience::Known,
                Some("All") => ExternalAudience::All,
                _ => ExternalAudience::None,
            },
        })
    }

    pub async fn set_auto_reply(&self, mailbox: &str, settings: &AutoReplySettings) -> Result<(), EwsError> {
        let scheduled_ok = matches!((settings.start, settings.end), (Some(s), Some(e)) if s < e);
        if settings.state == AutoReplyState::Scheduled && !scheduled_ok {
            return Err(EwsError::InvalidInput(InputProblem::EndBeforeStart));
        }
        // Exchange always expects a valid window, even when replies are not scheduled.
        let start = settings.start.unwrap_or_else(|| Utc::now().fixed_offset());
        let end = settings.end.filter(|e| *e > start).unwrap_or(start + Duration::days(1));
        let request = m("SetUserOofSettingsRequest").child(t("Mailbox").child(t("Address").text(mailbox))).child(
            t("UserOofSettings")
                .child(t("OofState").text(state_name(settings.state)))
                .child(t("ExternalAudience").text(audience_name(settings.external_audience)))
                .child(t("Duration").child(t("StartTime").text(ews_date(start))).child(t("EndTime").text(ews_date(end))))
                .child(t("InternalReply").child(t("Message").text(settings.internal_reply_html.as_str())))
                .child(t("ExternalReply").child(t("Message").text(settings.external_reply_html.as_str()))),
        );
        let response = self.execute(request, false).await?;
        ensure_oof_success(&response)
    }
}

#[cfg(test)]
mod tests {
    use crate::client::parse_time;
    use crate::fake::FakeEwsServer;
    use crate::model::*;
    use crate::ops::testing::element_names;
    use crate::xml::ns;
    use crate::{EwsError, InputProblem};

    const OOF: &str = r#"<GetUserOofSettingsResponse xmlns="http://schemas.microsoft.com/exchange/services/2006/messages">
      <ResponseMessage ResponseClass="Success"><ResponseCode>NoError</ResponseCode></ResponseMessage>
      <OofSettings xmlns="http://schemas.microsoft.com/exchange/services/2006/types">
        <OofState>Scheduled</OofState>
        <ExternalAudience>Known</ExternalAudience>
        <Duration><StartTime>2026-12-01T06:00:00Z</StartTime><EndTime>2026-12-05T15:00:00Z</EndTime></Duration>
        <InternalReply><Message>&lt;p&gt;İzindeyim.&lt;/p&gt;</Message></InternalReply>
        <ExternalReply><Message>&lt;p&gt;Out of office.&lt;/p&gt;</Message></ExternalReply>
      </OofSettings>
      <AllowExternalOof>All</AllowExternalOof>
    </GetUserOofSettingsResponse>"#;

    const SET_OK: &str = r#"<SetUserOofSettingsResponse xmlns="http://schemas.microsoft.com/exchange/services/2006/messages"><ResponseMessage ResponseClass="Success"><ResponseCode>NoError</ResponseCode></ResponseMessage></SetUserOofSettingsResponse>"#;

    #[tokio::test]
    async fn auto_reply_round_trips() {
        let server = FakeEwsServer::new();
        server.on("GetUserOofSettingsRequest", OOF);
        server.on("SetUserOofSettingsRequest", SET_OK);
        let client = server.client();
        let s = client.get_auto_reply("ben@sirket.com").await.unwrap();
        assert_eq!(s.state, AutoReplyState::Scheduled);
        assert_eq!(s.external_audience, ExternalAudience::Known);
        assert_eq!(s.start, parse_time("2026-12-01T06:00:00Z"));
        assert_eq!(s.end, parse_time("2026-12-05T15:00:00Z"));
        assert_eq!(s.internal_reply_html, "<p>İzindeyim.</p>");
        assert_eq!(s.external_reply_html, "<p>Out of office.</p>");
        let get = server.request("GetUserOofSettingsRequest");
        assert_eq!(get.get(ns::T, "Mailbox").and_then(|m| m.child_value(ns::T, "Address")).as_deref(), Some("ben@sirket.com"));

        client.set_auto_reply("ben@sirket.com", &s).await.unwrap();
        let set = server.request("SetUserOofSettingsRequest");
        assert_eq!(element_names(&set), ["Mailbox", "UserOofSettings"]);
        let u = set.get(ns::T, "UserOofSettings").unwrap();
        assert_eq!(element_names(u), ["OofState", "ExternalAudience", "Duration", "InternalReply", "ExternalReply"]);
        assert_eq!(u.child_value(ns::T, "OofState").as_deref(), Some("Scheduled"));
        assert_eq!(u.child_value(ns::T, "ExternalAudience").as_deref(), Some("Known"));
        let d = u.get(ns::T, "Duration").unwrap();
        assert_eq!(d.child_value(ns::T, "StartTime").as_deref(), Some("2026-12-01T06:00:00Z"));
        assert_eq!(d.child_value(ns::T, "EndTime").as_deref(), Some("2026-12-05T15:00:00Z"));
        assert_eq!(u.get(ns::T, "InternalReply").and_then(|r| r.child_value(ns::T, "Message")).as_deref(), Some("<p>İzindeyim.</p>"));
    }

    #[tokio::test]
    async fn an_unscheduled_reply_still_sends_a_valid_window() {
        let server = FakeEwsServer::new();
        server.on("SetUserOofSettingsRequest", SET_OK);
        let s = AutoReplySettings {
            state: AutoReplyState::Enabled,
            start: None,
            end: None,
            internal_reply_html: "x".into(),
            external_reply_html: String::new(),
            external_audience: ExternalAudience::None,
        };
        server.client().set_auto_reply("ben@sirket.com", &s).await.unwrap();
        let req = server.request("SetUserOofSettingsRequest");
        let d = req.get(ns::T, "UserOofSettings").unwrap().get(ns::T, "Duration").unwrap();
        let start = parse_time(&d.child_value(ns::T, "StartTime").unwrap()).unwrap();
        let end = parse_time(&d.child_value(ns::T, "EndTime").unwrap()).unwrap();
        assert_eq!(end - start, chrono::Duration::days(1));
    }

    #[tokio::test]
    async fn a_schedule_must_end_after_it_starts() {
        let server = FakeEwsServer::new();
        let t = parse_time("2026-12-01T06:00:00Z");
        let s = AutoReplySettings {
            state: AutoReplyState::Scheduled,
            start: t,
            end: t,
            internal_reply_html: String::new(),
            external_reply_html: String::new(),
            external_audience: ExternalAudience::All,
        };
        assert_eq!(
            server.client().set_auto_reply("ben@sirket.com", &s).await,
            Err(EwsError::InvalidInput(InputProblem::EndBeforeStart))
        );
        assert!(server.requests().is_empty());
    }

    #[tokio::test]
    async fn a_refused_oof_request_is_a_server_error() {
        let server = FakeEwsServer::new();
        server.on(
            "GetUserOofSettingsRequest",
            r#"<GetUserOofSettingsResponse xmlns="http://schemas.microsoft.com/exchange/services/2006/messages"><ResponseMessage ResponseClass="Error"><MessageText>Access is denied.</MessageText><ResponseCode>ErrorAccessDenied</ResponseCode></ResponseMessage></GetUserOofSettingsResponse>"#,
        );
        let e = server.client().get_auto_reply("ben@sirket.com").await.unwrap_err();
        assert_eq!(e, EwsError::Server { code: Some("ErrorAccessDenied".into()), message: "Access is denied.".into() });
    }
}
