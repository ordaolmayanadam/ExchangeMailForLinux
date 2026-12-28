//! The meeting band in the reading pane (C# `MailPage.xaml`'s band over the body): for an invitation, a small calendar
//! page, when and how long, where, whether the time is free, then the answers or the answer already given; for a
//! cancellation the same said in red with the time struck through, then "Takvimden kaldır"; for an answer, who said
//! what. Without the meeting (it could not be read) an invitation offers the answers alone.

use crate::calendar::list::{attendance_class, time_dot};
use crate::icons::Icon;
use crate::pages::Shared;
use dioxus::prelude::*;
use postaci_core::calendar::format::AttendanceKind;
use postaci_core::mail::list::MailState;
use postaci_core::mail::main::MainViewModel;
use postaci_core::strings::{text, S};
use postaci_ews::model::MeetingResponse;

/// The line icon that marks an answer: a check, a question mark or a cross.
pub fn reply_icon(kind: AttendanceKind) -> &'static str {
    match kind {
        AttendanceKind::Accepted => "check",
        AttendanceKind::Tentative | AttendanceKind::NoResponse => "help",
        AttendanceKind::Declined => "x",
    }
}

#[component]
pub fn MeetingBandView(mail: Shared<MainViewModel>, state: std::rc::Rc<MailState>) -> Element {
    if !state.shows_meeting_band() {
        return rsx! {};
    }
    let zone = mail.session().clock.now().timezone();
    let band = state.invitation.clone();
    let respond = |response: MeetingResponse| {
        let m = mail.0.as_ref().clone();
        move |_| {
            let m = m.clone();
            spawn(async move { m.respond_to_meeting(response).await });
        }
    };
    let show = {
        let m = mail.clone();
        move |_| m.show_in_calendar()
    };
    let (change, remove) = (mail.clone(), mail.clone());
    // Once the meeting has ended, accepting is not the suggested answer.
    let over = band.as_ref().is_some_and(|b| b.is_over());
    let buttons = band.as_ref().map_or(state.is_meeting_request(), |b| b.show_buttons());
    rsx! {
        div { class: "meeting-band", role: "group", "aria-label": state.meeting_band_name(),
            if let Some(b) = &band {
                div { class: "mb-top",
                    div { class: if b.is_cancellation() { "cal-leaf cancelled" } else { "cal-leaf" }, "aria-hidden": "true",
                        span { class: "cal-leaf-month", {b.month_text(zone)} }
                        span { class: "cal-leaf-day", style: "opacity:{b.day_opacity()}", {b.day_text(zone)} }
                    }
                    div { class: "mb-text",
                        if b.is_cancellation() {
                            span { class: "mb-cancelled", Icon { name: "x", size: 14 } b { {text(S::Mail_MeetingCancelled)} } }
                            span { class: "muted mb-struck", {b.when_text(zone)} " " {b.duration_text(zone)} }
                        } else {
                            if b.is_reply() {
                                span { class: "mb-reply",
                                    span { class: "mb-reply-mark {attendance_class(b.reply_kind())}", Icon { name: reply_icon(b.reply_kind()), size: 11 } }
                                    b { {b.reply_text()} }
                                }
                            }
                            span {
                                if b.is_invitation() { b { {b.when_text(zone)} } } else { span { class: "semibold", {b.when_text(zone)} } }
                                " " span { class: "muted", {b.duration_text(zone)} }
                            }
                        }
                        if b.has_place() { small { class: "muted", {b.place_text()} } }
                    }
                    if b.is_reply() {
                        button { class: "link", onclick: show.clone(), Icon { name: "calendar-days", size: 14 } span { {text(S::Invite_ShowInCalendar)} } }
                    }
                }
                if b.show_status() {
                    div { class: "cd-status",
                        span { class: time_dot(b.status()) }
                        span { {b.status().status_text()} " " b { {b.status().conflict_subject()} } {b.status().conflict_detail(zone)} }
                    }
                }
            }
            if buttons {
                div { class: "mb-row",
                    div { class: "mb-answers", title: text(S::Mail_MeetingInvitationHint),
                        button { class: if over { "btn" } else { "btn accent" }, disabled: state.is_answering_meeting, onclick: respond(MeetingResponse::Accept), Icon { name: "check", size: 14 } span { {text(S::Meeting_Accept)} } }
                        button { class: "btn", disabled: state.is_answering_meeting, onclick: respond(MeetingResponse::Tentative), Icon { name: "help", size: 14 } span { {text(S::Response_Tentative)} } }
                        button { class: "btn", disabled: state.is_answering_meeting, onclick: respond(MeetingResponse::Decline), Icon { name: "x", size: 14 } span { {text(S::Meeting_Decline)} } }
                    }
                    if band.is_some() {
                        button { class: "link", onclick: show.clone(), Icon { name: "calendar-days", size: 14 } span { {text(S::Invite_ShowInCalendar)} } }
                    }
                }
            }
            if let Some(b) = band.as_ref().filter(|b| b.is_answered()) {
                div { class: "mb-row",
                    span { class: "mb-done", Icon { name: "check", size: 11 } }
                    span { class: "grow", {b.answered_text()} }
                    button { class: "link", onclick: move |_| change.change_response(), Icon { name: "pencil", size: 14 } span { {text(S::Invite_ChangeResponse)} } }
                }
            }
            if state.can_remove_from_calendar() {
                div { class: "mb-row",
                    button { class: "btn accent", disabled: state.is_answering_meeting, onclick: move |_| { let m = remove.0.as_ref().clone(); spawn(async move { m.remove_from_calendar().await }); },
                        Icon { name: "trash", size: 14 } span { {text(S::Meeting_RemoveFromCalendar)} } }
                    span { class: "grow" }
                    button { class: "link", onclick: show.clone(), Icon { name: "calendar-days", size: 14 } span { {text(S::Invite_ShowInCalendar)} } }
                }
            }
            if band.as_ref().is_some_and(|b| b.is_removed_from_calendar()) {
                div { class: "mb-row",
                    span { class: "mb-done", Icon { name: "check", size: 11 } }
                    span { {text(S::Meeting_RemovedFromCalendar)} }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{FixedOffset, TimeZone};
    use postaci_core::calendar::band::MeetingBand;
    use postaci_core::clock::Clock;
    use postaci_core::mail::items::MessageDetailViewModel;
    use postaci_core::preferences::UserPreferences;
    use postaci_core::session::MailSession;
    use postaci_core::settings::AccountSettings;
    use postaci_ews::fake::FakeEwsServer;
    use postaci_ews::model::{Importance, ItemId, MailDetail, MeetingInvitation};
    use std::sync::Arc;

    #[component]
    fn Host(mail: Shared<MainViewModel>) -> Element {
        let state = std::rc::Rc::new(mail.state().snapshot());
        rsx! { MeetingBandView { mail, state } }
    }

    /// The band of an invitation to a meeting from 14:00 to 15:00, read at `hour`.
    fn band_at(hour: u32) -> String {
        let at = |h| FixedOffset::east_opt(3 * 3600).unwrap().with_ymd_and_hms(2026, 12, 14, h, 0, 0).unwrap();
        let session = MailSession::new(FakeEwsServer::new().client(), AccountSettings::default(), UserPreferences::default(), Clock::fixed(at(hour)));
        let mail = MainViewModel::new(Arc::new(session));
        let open = MailDetail {
            item_id: ItemId::new("M", None),
            subject: "Bütçe".into(),
            from: None,
            to: Vec::new(),
            cc: Vec::new(),
            bcc: Vec::new(),
            sent: None,
            received: Some(at(9)),
            body: String::new(),
            is_html: false,
            is_read: true,
            attachments: Vec::new(),
            importance: Importance::Normal,
            item_class: Some("IPM.Schedule.Meeting.Request".into()),
        };
        let meeting =
            MeetingInvitation { start: at(14), end: at(15), is_all_day: false, location: String::new(), organizer: None, calendar_item_id: None, is_series: false };
        mail.state().update(|s| {
            s.current = Some(MessageDetailViewModel::new(open, None));
            s.invitation = Some(MeetingBand::new(meeting, &[], false, None, at(hour)));
        });
        let mut dom = VirtualDom::new_with_props(Host, HostProps { mail: Shared(Arc::new(mail)) });
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[tokio::test]
    async fn accepting_is_not_suggested_once_the_meeting_has_ended() {
        let ahead = band_at(10);
        assert!(ahead.contains("st-dot free") && ahead.contains("btn accent"), "{ahead}");
        let over = band_at(16);
        assert!(over.contains("st-dot over") && over.contains(text(S::Invite_Over)), "{over}");
        assert!(!over.contains("btn accent") && over.contains(text(S::Meeting_Accept)));
    }
}
