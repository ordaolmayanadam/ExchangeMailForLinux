//! Postacı's desktop interface (Dioxus; WebKitGTK on Linux). The pages draw the core's view models and hold no logic
//! of their own: what a page does is in `postaci-core`.

pub mod args;
pub mod bind;
pub mod calendar;
pub mod compose;
pub mod desktop;
pub mod font;
pub mod icons;
pub mod pages;
pub mod session;
#[cfg(target_os = "linux")]
pub mod keyring_store;
pub mod measure;
pub mod mail;
pub mod shell;
pub mod shortcuts;
pub mod theme;
pub mod titlebar;
pub mod window;

/// The page's style: layout, sizes and the Buzul look. Colors come only from the palette's variables.
pub const APP_CSS: &str = include_str!("../assets/app.css");

#[cfg(test)]
mod tests {
    use super::APP_CSS;

    /// The declarations of the rule whose selector is exactly `selector`.
    fn rule(selector: &str) -> &'static str {
        let start = APP_CSS.find(&format!("\n{selector}{{")).unwrap_or_else(|| panic!("no rule {selector}")) + selector.len() + 2;
        &APP_CSS[start..start + APP_CSS[start..].find('}').unwrap()]
    }

    /// A pixel length in a rule's declarations, e.g. `px(".rail", "width:")`.
    fn px(selector: &str, property: &str) -> f64 {
        let declarations = rule(selector);
        let at = declarations.find(property).unwrap_or_else(|| panic!("{selector} has no {property}")) + property.len();
        declarations[at..].split("px").next().unwrap().trim().parse().unwrap()
    }

    #[test]
    fn the_rail_icons_sit_in_the_middle_of_their_buttons() {
        // The rail's icons are 18 px (shell.rs); the button is as wide as the rail.
        assert_eq!(px(".rail-item", "padding:0 "), (px(".rail", "width:") - 18.0) / 2.0);
    }

    #[test]
    fn a_selected_folder_or_message_has_no_bar_beside_it() {
        // Unlike Windows: the highlight alone shows the selection.
        assert!(!APP_CSS.contains(".on::before"), "a bar beside the selection");
    }

    #[test]
    fn the_count_under_the_list_has_no_line_above_it() {
        assert!(!rule(".status").contains("border-top"));
    }

    #[test]
    fn the_window_text_uses_the_interface_font() {
        assert!(rule(".win").contains("font-family:var(--ui-font)"));
    }

    #[test]
    fn the_message_list_and_its_rows_are_laid_out_on_their_own() {
        // Without it a scroll step re-lays and repaints the whole window: 10 frames a second instead of 40 (Task 16).
        assert!(rule(".items").contains("contain:strict"));
        assert!(rule(".it").contains("contain:strict"));
        assert!(rule(".dh").contains("contain:strict"));
    }

    #[test]
    fn the_editor_toolbar_and_frame_are_one_card() {
        assert!(rule(".editor").contains("border:1px solid var(--line)"));
        assert!(rule(".editor").contains("border-radius:"));
        assert!(rule(".editor-bar").contains("border-bottom:1px solid var(--line)"));
    }

    /// The first color written as a value (`#abc`…`#aabbccdd`, `rgb(`, `rgba(`) in `source`.
    fn color_literal(source: &str) -> Option<String> {
        let lower = source.to_ascii_lowercase();
        if let Some(at) = lower.find("rgb(").or_else(|| lower.find("rgba(")) {
            return Some(source[at..(at + 12).min(source.len())].to_owned());
        }
        let bytes = source.as_bytes();
        for (at, _) in source.match_indices('#') {
            let hex = bytes[at + 1..].iter().take_while(|b| b.is_ascii_hexdigit()).count();
            let next = bytes.get(at + 1 + hex).copied().unwrap_or(b' ');
            if (3..=8).contains(&hex) && !(next.is_ascii_alphanumeric() || next == b'_') {
                return Some(source[at..at + 1 + hex].to_owned());
            }
        }
        None
    }

    #[test]
    fn the_style_sheet_and_the_editor_script_carry_no_colors() {
        assert_eq!(color_literal("a{color:#fff}").as_deref(), Some("#fff"), "the check itself");
        assert_eq!(color_literal("#mail-items{}"), None);
        assert_eq!(color_literal(APP_CSS), None, "app.css");
        assert_eq!(color_literal(crate::compose::editor::BRIDGE_JS), None, "editor.js");
        assert_eq!(color_literal(crate::compose::editor::FRAME_JS), None, "editor-frame.js");
    }

    // The recipient pills are .rcp: .pill is the count badge of the folder list.
    #[test]
    fn recipient_avatars_are_20_px() {
        assert_eq!(px(".rcp .av", "width:"), 20.0);
        assert_eq!(px(".rcp .av", "height:"), 20.0);
    }

    #[test]
    fn a_warned_pill_takes_the_warning_colors() {
        assert!(rule(".rcp.warn").contains("background:var(--warning-background)"));
        assert!(rule(".rcp.warn").contains("color:var(--warning-text)"));
    }

    // The compose window's cards are .catt: .att-card is the reading pane's, 240 px there.
    #[test]
    fn attachment_cards_are_220_px() {
        assert_eq!(px(".catt", "width:"), 220.0);
    }

    #[test]
    fn the_drop_overlay_is_dashed_in_the_accent() {
        assert!(rule(".drop-overlay").contains("dashed var(--accent)"));
    }

    #[test]
    fn the_small_month_marks_busy_days_with_the_unread_color() {
        assert!(rule(".mm-dot").contains("background:var(--unread)"));
        assert!(rule(".mm-day.today .mm-dot").contains("background:var(--on-accent)"));
        assert_eq!(px(".mm-dot", "width:"), 4.0);
    }

    #[test]
    fn blocks_take_a_light_tint_of_their_status() {
        assert!(rule(".blk.busy").contains("background:color-mix(in srgb,var(--status-busy) 20%,transparent)"));
        assert!(rule(".blk.busy.on").contains("background:color-mix(in srgb,var(--status-busy) 40%,transparent)"));
        for status in ["tentative", "away", "free", "cancelled"] {
            assert!(rule(&format!(".blk.{status}")).contains(&format!("var(--status-{status}) 20%")), "{status}");
            assert!(rule(&format!(".blk.{status}.on")).contains(&format!("var(--status-{status}) 40%")), "{status}");
        }
    }

    #[test]
    fn blocks_have_a_3_px_strip_of_their_status_and_the_selected_one_a_2_px_frame() {
        // C# WeekGridView: BorderThickness(3,0,0,0) in the status color; SelectedEventChipStyle a 2 px text-colored frame.
        for status in ["busy", "tentative", "away", "free", "cancelled"] {
            assert!(rule(&format!(".blk.{status}")).contains(&format!("box-shadow:inset 3px 0 0 var(--status-{status})")), "{status}");
            assert!(rule(&format!(".blk.{status}.on")).contains("box-shadow:inset 0 0 0 2px var(--text)"), "{status}");
        }
    }

    #[test]
    fn the_now_line_takes_its_palette_color() {
        assert!(rule(".now-line").contains("background:var(--now-line)"));
        assert!(rule(".now-dot").contains("background:var(--now-line)"));
        assert_eq!(px(".now-dot", "width:"), 10.0);
        assert_eq!(px(".now-dot", "height:"), 10.0);
        assert_eq!(px(".now-line", "height:"), 2.0);
    }

    #[test]
    fn the_hours_are_48_px_and_the_time_column_60_px() {
        assert_eq!(px(".wg-hour", "height:"), 48.0);
        assert_eq!(px(".wg-body-inner", "height:"), 24.0 * 48.0);
        assert!(rule(".wg").contains("--time-col:60px"));
    }

    #[test]
    fn the_agenda_strip_is_4_px_and_its_time_column_96_px() {
        assert!(rule(".al-row").contains("grid-template-columns:4px 96px minmax(0,1fr)"));
    }

    #[test]
    fn every_attendance_kind_has_its_colors() {
        assert!(rule(".att-dot.accepted").contains("background:var(--success)"));
        assert!(rule(".att-dot.tentative").contains("background:var(--status-tentative)"));
        assert!(rule(".att-dot.noresponse").contains("background:var(--muted)"));
        assert!(rule(".att-dot.declined").contains("background:var(--importance)"));
    }

    #[test]
    fn the_calendar_page_is_44_px() {
        assert_eq!(px(".cal-leaf", "width:"), 44.0);
    }

    #[test]
    fn the_calendar_columns_have_their_limits() {
        use crate::calendar::{DETAIL, SIDEBAR};
        assert_eq!((SIDEBAR.default, SIDEBAR.min, SIDEBAR.max), (316.0, 264.0, 480.0));
        assert_eq!((DETAIL.default, DETAIL.min, DETAIL.max), (400.0, 280.0, 900.0));
        assert_eq!(SIDEBAR.restored(0), 316.0);
        assert_eq!(DETAIL.restored(0), 400.0);
    }

    #[test]
    fn compose_fields_are_8_px_apart() {
        assert_eq!(px(".compose-fields", "gap:"), 8.0);
    }

    #[test]
    fn a_date_box_is_150_px_and_its_month_opens_under_it() {
        assert_eq!(px(".datebox", "width:"), 150.0);
        assert!(rule(".datebox-pop").contains("top:100%"));
    }

    #[test]
    fn the_month_steps_across_the_year() {
        use crate::calendar::month::step_month;
        assert_eq!(step_month((2026, 12), true), (2027, 1));
        assert_eq!(step_month((2026, 1), false), (2025, 12));
        assert_eq!(step_month((2026, 6), true), (2026, 7));
    }

    mod appointment_dialog {
        use crate::calendar::appointment::{AppointmentDialog, EditorRequest};
        use crate::pages::Shared;
        use chrono::{NaiveDate, TimeZone};
        use dioxus::prelude::*;
        use postaci_core::calendar::view_model::CalendarViewModel;
        use postaci_core::clock::Clock;
        use postaci_core::preferences::UserPreferences;
        use postaci_core::session::MailSession;
        use postaci_core::settings::AccountSettings;
        use postaci_core::strings::{text, S};
        use postaci_ews::fake::FakeEwsServer;
        use std::sync::Arc;

        #[component]
        fn Host(calendar: Shared<CalendarViewModel>) -> Element {
            let start = NaiveDate::from_ymd_opt(2026, 12, 14).unwrap().and_hms_opt(10, 0, 0).unwrap();
            rsx! { AppointmentDialog { calendar, request: EditorRequest::New { start }, on_close: |_| {} } }
        }

        #[tokio::test]
        async fn the_appointment_dialog_has_its_fields_in_windows_order() {
            let server = FakeEwsServer::new();
            let now = chrono::FixedOffset::east_opt(3 * 3600).unwrap().with_ymd_and_hms(2026, 12, 14, 9, 0, 0).unwrap();
            let session = MailSession::new(server.client(), AccountSettings::default(), UserPreferences::default(), Clock::fixed(now));
            let calendar = Shared(Arc::new(CalendarViewModel::new(Arc::new(session))));
            let mut dom = VirtualDom::new_with_props(Host, HostProps { calendar });
            dom.rebuild_in_place();
            let html = dioxus_ssr::render(&dom);

            assert!(html.contains(r#"role="dialog""#) && html.contains(r#"aria-labelledby="appt-title""#));
            assert!(html.contains(text(S::Calendar_NewEvent)));
            assert!(html.contains(text(S::Common_Save)));
            let order = [
                S::Common_Subject,
                S::Appointment_Attendees,
                S::Calendar_AllDay,
                S::Common_Start,
                S::Common_End,
                S::Appointment_ShowAvailability,
                S::Appointment_Location,
                S::Appointment_Repeat,
                S::Appointment_Reminder,
                S::Appointment_ShowAs,
                S::Appointment_Description,
            ];
            let mut at = 0;
            for s in order {
                let found = html[at..].find(text(s)).unwrap_or_else(|| panic!("{} not after the one before", text(s)));
                at += found + text(s).len();
            }
        }
    }

    mod availability_view {
        use crate::calendar::availability::AvailabilityView;
        use dioxus::prelude::*;
        use postaci_core::calendar::availability::{AvailabilityBlock, AvailabilityRow, Band};
        use postaci_core::calendar::format::StatusKind;
        use postaci_core::strings::{text, S};

        fn row(address: &str, label: &str, blocks: Vec<AvailabilityBlock>, error: Option<&str>) -> AvailabilityRow {
            AvailabilityRow { address: address.into(), label: label.into(), picture_name: label.into(), blocks, error: error.map(str::to_owned) }
        }

        #[component]
        fn Host() -> Element {
            let busy = AvailabilityBlock { left: 25.0, width: 10.0, status: StatusKind::Busy, tooltip: "10:15 – 11:33 · Meşgul".into() };
            let rows = vec![row("ben@x.com", "Siz", vec![busy], None), row("yok@x.com", "yok@x.com", Vec::new(), Some("bulunamadı"))];
            let band = Some(Band { left: 23.0, width: 4.0, label: "10:00–10:30".into() });
            rsx! { AvailabilityView { rows, band } }
        }

        #[test]
        fn the_availability_rows_draw_their_blocks_and_band() {
            let mut dom = VirtualDom::new(Host);
            dom.rebuild_in_place();
            let html = dioxus_ssr::render(&dom);

            assert_eq!((html.matches(r#"class="avl-row""#).count(), html.matches(r#"class="avl-row faint""#).count()), (1, 1));
            let first = html.find("Siz").expect("the user's row");
            assert!(first < html.find("yok@x.com").unwrap());
            assert!(html.contains("left:25%;width:10%"));
            assert!(html.contains("blk busy"));
            assert!(html.contains("10:00–10:30"));
            assert!(html.contains(text(S::Availability_NoInfo)) && html.contains(r#"title="bulunamadı""#));
            assert_eq!(html.matches(r#"class="avl-key""#).count(), 3);
            // The hours above the rows, every two from 07 (as in Windows).
            assert_eq!(html.matches(r#"class="avl-hour""#).count(), 7);
            assert!(html.contains(">07</span>") && html.contains(">19</span>"));
        }
    }

    mod week_grid {
        use crate::calendar::grid::WeekGrid;
        use crate::pages::Shared;
        use chrono::{FixedOffset, NaiveDate, TimeZone};
        use dioxus::prelude::*;
        use postaci_core::calendar::entry::CalendarEntry;
        use postaci_core::calendar::month::CalendarRange;
        use postaci_core::calendar::view_model::{CalendarState, CalendarViewModel};
        use postaci_core::clock::Clock;
        use postaci_core::preferences::UserPreferences;
        use postaci_core::session::MailSession;
        use postaci_core::settings::AccountSettings;
        use postaci_ews::fake::FakeEwsServer;
        use postaci_ews::model::{CalendarEvent, FreeBusyStatus, ItemId, MailboxAddress, ResponseType, Time};
        use std::rc::Rc;
        use std::sync::Arc;

        fn at(d: u32, h: u32) -> Time {
            FixedOffset::east_opt(3 * 3600).unwrap().with_ymd_and_hms(2026, 12, d, h, 0, 0).unwrap()
        }

        fn event(id: &str, subject: &str, start: Time, end: Time) -> CalendarEvent {
            CalendarEvent {
                item_id: ItemId { id: id.into(), change_key: None },
                subject: subject.into(),
                start,
                end,
                is_all_day: false,
                location: String::new(),
                organizer: None,
                my_response: ResponseType::Organizer,
                is_meeting: false,
                is_cancelled: false,
                is_recurring: false,
                free_busy: FreeBusyStatus::Busy,
            }
        }

        #[component]
        fn Host(calendar: Shared<CalendarViewModel>, state: Rc<CalendarState>) -> Element {
            let scroll = use_signal(|| None);
            rsx! { WeekGrid { calendar, state, scroll } }
        }

        #[tokio::test]
        async fn only_editable_timed_blocks_are_draggable() {
            let own = event("A", "Planlama", at(15, 10), at(15, 11));
            let invited = CalendarEvent {
                is_meeting: true,
                my_response: ResponseType::Accept,
                organizer: Some(MailboxAddress { name: Some("Elif".into()), address: "elif@x.com".into() }),
                ..event("R", "Değerlendirme", at(16, 14), at(16, 15))
            };
            let all_day = CalendarEvent { is_all_day: true, ..event("F", "Fuar", at(17, 0), at(18, 0)) };
            let day = |e: &CalendarEvent| e.start.date_naive();
            let events = [own, invited, all_day].into_iter().map(|e| CalendarEntry { day: day(&e), event: e }).collect();
            let state = Rc::new(CalendarState {
                anchor: NaiveDate::from_ymd_opt(2026, 12, 16).unwrap(),
                range: CalendarRange::Week,
                events,
                ..CalendarState::default()
            });
            let server = FakeEwsServer::new();
            let session = MailSession::new(server.client(), AccountSettings::default(), UserPreferences::default(), Clock::fixed(at(16, 10)));
            let calendar = Shared(Arc::new(CalendarViewModel::new(Arc::new(session))));
            let mut dom = VirtualDom::new_with_props(Host, HostProps { calendar, state });
            dom.rebuild_in_place();
            let html = dioxus_ssr::render(&dom);

            assert_eq!(html.matches(r#"data-drag="1""#).count(), 1);
            let at = html[..html.find(r#"data-drag="1""#).unwrap()].rfind("<button").unwrap();
            let block = &html[at..at + html[at..].find("</button>").unwrap()];
            assert!(block.contains("Planlama"), "{block}");
            assert!(block.contains("blk-edge"), "the own block's end can be dragged");
            // The web view keeps style properties a new style leaves out: a block at rest says it is not moved.
            assert!(block.contains("transform:none;z-index:auto"), "{block}");
        }
    }

    mod editor {
        use crate::calendar::appointment::{Editor, EditorRequest};
        use chrono::NaiveDate;
        use dioxus::prelude::*;

        fn at(h: u32) -> chrono::NaiveDateTime {
            NaiveDate::from_ymd_opt(2026, 12, 14).unwrap().and_hms_opt(h, 0, 0).unwrap()
        }

        #[component]
        fn Host() -> Element {
            let editor = use_hook(|| Editor(Signal::new(None)));
            use_hook(move || {
                editor.open(EditorRequest::New { start: at(10) });
                // A late request (an edit whose details came in) while the dialog is open.
                editor.open(EditorRequest::New { start: at(11) });
            });
            let shown = match editor.0() {
                Some(EditorRequest::New { start }) => start.format("%H:%M").to_string(),
                _ => String::new(),
            };
            rsx! { span { "{shown}" } }
        }

        #[test]
        fn a_second_request_does_not_replace_an_open_dialog() {
            let mut dom = VirtualDom::new(Host);
            dom.rebuild_in_place();
            assert!(dioxus_ssr::render(&dom).contains("10:00"));
        }
    }
}
