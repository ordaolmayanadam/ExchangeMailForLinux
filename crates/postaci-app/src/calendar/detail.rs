//! The selected event's details (C# `CalendarPage.xaml`'s `DetailPane`): the toolbar (join the online meeting, Edit,
//! your answer, Delete or cancel, ✕), then the subject, a small calendar page with when and how long, the day ("Yarın")
//! and the place, whether the time is free, the card that gets you ready (who is coming, the invitation's files) and
//! the description in the reading pane's message frame.

use super::appointment::use_editor;
use super::list::attendance_class;
use crate::bind::use_model;
use crate::desktop;
use crate::icons::Icon;
use crate::mail::attachments::{save_as_with, FileIcon};
use crate::mail::body::{body_options, MessageFrame};
use crate::pages::Shared;
use crate::theme::{is_dark, SystemDark};
use dioxus::prelude::*;
use postaci_core::calendar::entry::CalendarDetail;
use postaci_core::calendar::prep::{AttendancePill, AttendeeMark};
use postaci_core::calendar::view_model::CalendarViewModel;
use postaci_core::message_html::{prepare, BodyOptions};
use postaci_core::strings::{fmt, text, S};
use crate::theme::use_message_background;
use postaci_ews::model::{AttachmentInfo, MeetingResponse};

/// The description as the message frame shows it: the core's `prepare`, as for a message in the reading pane.
pub fn body_document(detail: &CalendarDetail, options: &BodyOptions) -> String {
    prepare(&detail.body_html(), options)
}

#[component]
pub fn DetailPane(calendar: Shared<CalendarViewModel>) -> Element {
    let state = use_model(calendar.state());
    let editor = use_editor();
    let prefs = use_model(&calendar.session().preferences);
    let system_dark = try_use_context::<SystemDark>().map(|d| (d.0)()).unwrap_or(false);
    let app_dark = is_dark(prefs.theme, system_dark);
    let close = calendar.clone();
    let Some(detail) = state.detail.clone() else {
        return rsx! {
            section { class: "pane cal-detail", "data-pane": "detail", "aria-label": text(S::Calendar_DetailPane),
                div { class: "cd-bar",
                    span { class: "grow" }
                    button { class: "icon-btn", title: text(S::Common_Close), "aria-label": text(S::Common_Close),
                        onclick: move |_| close.close_detail(), Icon { name: "x", size: 14 } }
                }
                if state.is_loading_detail {
                    div { class: "reading-loading", role: "status", span { class: "spinner" } }
                } else {
                    div { class: "reading-empty",
                        div { class: "empty-tile", Icon { name: "calendar-days", size: 28 } }
                        p { {text(S::Calendar_SelectEvent)} }
                    }
                }
            }
        };
    };
    let now = calendar.session().clock.now();
    let zone = now.timezone();
    let dark_background = use_message_background(&calendar.session().color_sets);
    let options = body_options(&prefs, app_dark, detail.allow_remote(), false, &dark_background);
    let document = detail.has_body().then(|| body_document(&detail, &options));
    let respond = |response: MeetingResponse| {
        let c = calendar.0.as_ref().clone();
        move |_| {
            let c = c.clone();
            // The answer and the delete outlive the pane: they close or redraw it before they are over (reload, undo).
            dioxus::dioxus_core::spawn_forever(async move { c.respond(response).await });
        }
    };
    let join = detail.join_url().map(str::to_owned);
    let delete = calendar.clone();
    let edit = calendar.0.as_ref().clone();
    let relative = detail.relative_day_text(&now);
    let pills = detail.attendance_pills();
    rsx! {
        section { class: "pane cal-detail", "data-pane": "detail", "aria-label": text(S::Calendar_DetailPane),
            div { class: "cd-bar",
                div { class: "cd-tools", role: "toolbar",
                if let Some(url) = join {
                    button { class: "btn ghost", title: detail.join_tooltip(),
                        onclick: move |_| { let url = url.clone(); spawn(async move { desktop::open_uri(&url).await; }); },
                        Icon { name: "video", size: 16 } span { {text(S::Meeting_Join)} } }
                }
                if detail.can_edit() {
                    button { class: "btn ghost", disabled: state.is_acting || editor.is_none(),
                        onclick: move |_| {
                            let c = edit.clone();
                            if let Some(editor) = editor { spawn(async move { editor.edit_selected(c).await }); }
                        },
                        Icon { name: "pencil", size: 16 } span { {text(S::Common_Edit)} } }
                }
                if detail.can_respond() {
                    span { class: "cd-answer-label", {text(S::Calendar_YourResponse)} }
                    button { class: "btn ghost answer", "aria-pressed": "{detail.is_accepted()}", disabled: state.is_acting, onclick: respond(MeetingResponse::Accept),
                        Icon { name: "check", size: 14 } span { {text(S::Meeting_Accept)} } }
                    button { class: "btn ghost answer", "aria-pressed": "{detail.is_tentative()}", disabled: state.is_acting, onclick: respond(MeetingResponse::Tentative),
                        Icon { name: "help", size: 14 } span { {text(S::Response_Tentative)} } }
                    button { class: "btn ghost answer", "aria-pressed": "{detail.is_declined()}", disabled: state.is_acting, onclick: respond(MeetingResponse::Decline),
                        Icon { name: "x", size: 14 } span { {text(S::Meeting_Decline)} } }
                }
                if detail.show_toolbar_separator() { span { class: "bar-sep" } }
                if detail.can_delete() {
                    button { class: "btn ghost", disabled: state.is_acting, onclick: move |_| { let c = delete.clone(); dioxus::dioxus_core::spawn_forever(async move { c.delete().await }); },
                        Icon { name: "trash", size: 16 } span { {text(S::Calendar_DeleteOrCancel)} } }
                }
                }
                button { class: "icon-btn", title: text(S::Common_Close), "aria-label": text(S::Common_Close),
                    onclick: move |_| close.close_detail(), Icon { name: "x", size: 14 } }
            }
            div { class: "cd-content",
                div { class: "cd-head",
                    h2 { class: "cd-subject", {detail.subject()} }
                    div { class: "cd-when",
                        div { class: "cal-leaf", "aria-hidden": "true",
                            span { class: "cal-leaf-month", {detail.month_text(zone)} }
                            span { class: "cal-leaf-day", {detail.day_text(zone)} }
                        }
                        div { class: "cd-when-text",
                            div { class: "cd-when-line",
                                span { b { {detail.when_text(zone)} } " " span { class: "muted", {detail.duration_text(zone)} } }
                                if !relative.is_empty() { span { class: "cd-relative", "{relative}" } }
                            }
                            if detail.has_place() { small { class: "muted selectable", {detail.place_text()} } }
                        }
                    }
                    if let Some(status) = detail.status() {
                        div { class: "cd-status",
                            span { class: if status.is_free() { "st-dot free" } else { "st-dot conflict" } }
                            span { {status.status_text()} " " b { {status.conflict_subject()} } {status.conflict_detail(zone)} }
                        }
                    }
                    if detail.has_prep_card() {
                        div { class: "cd-card",
                            if detail.has_people() {
                                People { pills, required: detail.attendee_marks(), optional: detail.optional_attendee_marks() }
                            }
                            if detail.show_attachments_divider() { div { class: "cd-divider" } }
                            if detail.has_attachments() {
                                div { class: "cd-files",
                                    b { {text(S::Prep_Attachments)} }
                                    div { class: "cd-file-list", role: "list", "aria-label": text(S::Prep_Attachments),
                                        for info in detail.attachments().iter().cloned() {
                                            FileRow { calendar: calendar.clone(), info }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                if let Some(document) = document {
                    div { class: "cd-body", MessageFrame { document, label: text(S::Mail_MessageBody).to_owned() } }
                }
            }
        }
    }
}

/// The answers counted, then everyone by name. Who has not answered or declined is not said once more in between, as on
/// Windows: the dots under it say it, and each name's tooltip in words.
#[component]
fn People(pills: Vec<AttendancePill>, required: Vec<AttendeeMark>, optional: Vec<AttendeeMark>) -> Element {
    rsx! {
        div { class: "cd-people",
            div { class: "cd-people-head",
                b { {text(S::Calendar_AttendeesLabel)} }
                for p in pills.iter() {
                    span { class: "att-pill", "aria-label": "{p.text}", span { class: "att-dot {attendance_class(p.kind)}" } small { "{p.text}" } }
                }
            }
            if !required.is_empty() {
                Marks { label: text(S::Calendar_AttendeesLabel).to_owned(), marks: required }
            }
            if !optional.is_empty() {
                small { class: "cd-optional", {text(S::Calendar_OptionalLabel)} }
                Marks { label: text(S::Calendar_OptionalLabel).to_owned(), marks: optional }
            }
        }
    }
}

/// The attendees after a dot in the color of their answer, with a faint role ("düzenleyen", "siz").
#[component]
fn Marks(label: String, marks: Vec<AttendeeMark>) -> Element {
    rsx! {
        div { class: "cd-marks", role: "list", "aria-label": "{label}",
            for m in marks {
                span { class: "cd-mark", role: "listitem", title: m.accessible_name(), "aria-label": m.accessible_name(),
                    span { class: "att-dot {attendance_class(m.kind)}" }
                    small { "{m.name}" }
                    if !m.role.is_empty() { small { class: "faint", "{m.role}" } }
                }
            }
        }
    }
}

/// A file of the invitation: a click asks where to save it (C# `OnInvitationAttachmentClick`).
#[component]
fn FileRow(calendar: Shared<CalendarViewModel>, info: AttachmentInfo) -> Element {
    let name = info.name.clone();
    rsx! {
        button { class: "cd-file", role: "listitem", title: text(S::Mail_AttachmentSaveAs), "aria-label": "{name}",
            onclick: move |_| {
                let (c, info) = (calendar.clone(), info.clone());
                spawn(async move {
                    match save_as_with(&info, c.download_attachment(&info)).await {
                        Ok(None) => {}
                        Ok(Some(path)) => c.show_status(fmt(S::Mail_SavedTo, &[&path.display()])),
                        Err(e) => c.show_error(fmt(S::Mail_AttachmentSaveFailed, &[&e])),
                    }
                });
            },
            FileIcon { name: name.clone(), is_item: info.is_item_attachment, size: 18 }
            span { class: "att-name", "{name}" }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{FixedOffset, TimeZone};
    use postaci_core::calendar::format::AttendanceKind;
    use postaci_core::message_html::BodyOptions;
    use postaci_ews::model::{CalendarEvent, CalendarEventDetail, FreeBusyStatus, ItemId, ResponseType};

    fn invitation(body: &str) -> CalendarDetail {
        let at = |h| FixedOffset::east_opt(0).unwrap().with_ymd_and_hms(2026, 12, 14, h, 0, 0).unwrap();
        let event = CalendarEvent {
            item_id: ItemId::new("e1", None),
            subject: "Müşteri hazırlığı".into(),
            start: at(9),
            end: at(10),
            is_all_day: false,
            location: String::new(),
            organizer: None,
            my_response: ResponseType::NoResponseReceived,
            is_meeting: true,
            is_cancelled: false,
            is_recurring: false,
            is_private: false,
            free_busy: FreeBusyStatus::Tentative,
        };
        let source = CalendarEventDetail {
            event,
            body: body.into(),
            is_html: true,
            required_attendees: vec![],
            optional_attendees: vec![],
            reminder_minutes: None,
            join_url: None,
            attachments: None,
        };
        CalendarDetail::new(source, false, false, None, None, None)
    }

    #[test]
    fn who_has_not_answered_is_named_once_with_the_answer_in_the_tooltip() {
        let mark = |name: &str, kind, answer: &str| AttendeeMark { name: name.into(), kind, answer: answer.into(), role: String::new() };
        let props = PeopleProps {
            pills: vec![],
            required: vec![mark("Mert", AttendanceKind::NoResponse, "Yanıt bekleniyor"), mark("Elif", AttendanceKind::Accepted, "Kabul edildi")],
            optional: vec![],
        };
        let mut dom = VirtualDom::new_with_props(People, props);
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        assert_eq!(html.matches(">Mert<").count(), 1, "{html}");
        assert!(html.contains("title=\"Mert, Yanıt bekleniyor\""), "{html}");
    }

    #[test]
    fn the_invitation_body_goes_through_the_message_frame() {
        let options = BodyOptions {
            allow_remote: false,
            dark: false,
            light_background: true,
            font_family: String::new(),
            override_fonts: false,
            zoom: 1.0,
            dark_background: String::new(),
        };
        let document = body_document(&invitation("<p>Gündem</p><script>alert(1)</script>"), &options);
        assert!(document.contains("Gündem"));
        // As in the reading pane: the policy comes first and lets no script run (the frame's sandbox allows none either).
        assert!(document.starts_with("<!DOCTYPE html><html><head><meta http-equiv=\"Content-Security-Policy\""));
        assert!(document.contains("script-src 'none'"));
    }
}
