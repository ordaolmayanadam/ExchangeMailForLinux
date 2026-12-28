//! Postacı's desktop interface (Dioxus; WebKitGTK on Linux). The pages draw the core's view models and hold no logic
//! of their own: what a page does is in `postaci-core`.

pub mod args;
pub mod bind;
pub mod calendar;
pub mod compose;
pub mod contacts;
pub mod desktop;
pub mod notices;
pub mod tray;
pub mod font;
pub mod font_list;
pub mod icons;
pub mod pages;
pub mod palette;
pub mod restart;
pub mod session;
pub mod settings;
#[cfg(target_os = "linux")]
pub mod keyring_store;
#[cfg(target_os = "linux")]
pub mod mcp;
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
    fn scroll_bars_float_off_the_edge_and_can_be_seen() {
        let thumb = rule(".win ::-webkit-scrollbar-thumb");
        assert!(thumb.contains("border:3px solid transparent") && thumb.contains("background-clip:padding-box"), "{thumb}");
        assert!(!thumb.contains("var(--line)"), "the line colour hardly shows on a light panel: {thumb}");
        assert!(rule(".win ::-webkit-scrollbar-thumb:hover").contains("background-color:"));
    }

    #[test]
    fn the_undo_bar_keeps_its_gap_at_the_bottom_of_a_pane() {
        // Without the status line under it (a loaded list, a search) nothing else would hold it off the edge.
        assert!(rule(".undo").contains("margin:8px 12px 0"));
        assert!(rule(".undo:last-child").contains("margin-bottom:12px"));
    }

    #[test]
    fn a_round_window_is_rounded_as_gtks_frame_around_it() {
        assert_eq!(px(".win", "--wr:"), f64::from(crate::window::CORNER_RADIUS));
        let round = rule(".win.round");
        assert!(!round.contains("margin") && !round.contains("box-shadow"), "GTK draws the shadow outside the window: {round}");
    }

    #[test]
    fn the_rail_icons_sit_in_the_middle_of_their_buttons() {
        // The rail's icons are 18 px (shell.rs); the button is as wide as the rail.
        assert_eq!(px(".rail-item", "padding:0 "), (px(".rail", "width:") - 18.0) / 2.0);
    }

    #[test]
    fn the_proposed_time_band_keeps_two_pixels() {
        // C# PlaceBand: Math.Max(2, …): a time outside 07–20 still shows at the window's edge.
        assert_eq!(px(".avl-band", "min-width:"), 2.0);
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

    /// The first button's icon, the subject, the sender's picture, the attachments and the message's box share a left edge.
    #[test]
    fn a_pane_that_shows_one_thing_has_one_left_edge() {
        assert!(rule(".win").contains("--edge:16px"));
        for (selector, text) in [
            (".reading-bar", "padding:6px calc(var(--edge) - 12px)"),
            (".cd-bar", "padding:6px calc(var(--edge) - 12px)"),
            (".reading-bar .btn.ghost,.cd-bar .btn.ghost", "padding:0 12px"),
            (".reading-head", "padding:4px var(--edge) 12px"),
            (".body-wrap", "margin:0 var(--edge) var(--edge)"),
            (".cd-content", "padding:4px var(--edge) var(--edge)"),
            (".ct-scroll", "padding:4px var(--edge) 24px"),
        ] {
            assert!(rule(selector).contains(text), "{selector}: {}", rule(selector));
        }
    }

    #[test]
    fn dividers_are_drawn_once_and_the_settings_pane_is_round_like_the_others() {
        assert!(rule(".sub>:first-child").contains("border-top:0"), "the open card's own edge is there");
        assert!(!APP_CSS.contains(".set-body{border-radius"));
        assert!(rule(".ctd-names .ctd-group").contains("minmax(0,1fr) minmax(0,1fr)"), "a long name's box stays in the dialog");
        assert!(rule(".ctd-pair").contains("minmax(0,1fr) minmax(0,1fr)"));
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
        assert_eq!(color_literal(crate::compose::view::DROP_JS), None, "compose-drop.js");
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

    /// In a narrow reading pane the answer buttons keep their icons only, so the ones after them stay in reach.
    #[test]
    fn a_narrow_reading_pane_drops_the_toolbars_words() {
        assert!(APP_CSS.contains("@container (max-width:36em){.reading-bar .btn.ghost>span:not(.ic){position:absolute;"));
        assert!(rule(".reading-bar .btn.ghost,.cd-bar .btn.ghost").contains("white-space:nowrap"));
    }

    /// The reading pane's files: a line each, as wide as the name needs, with no divider inside.
    #[test]
    fn attachments_are_one_line_high() {
        assert_eq!(px(".att-card", "height:"), 30.0);
        assert!(rule(".att-card").contains("max-width:min(300px,100%)"));
        assert!(!rule(".att-more").contains("border"));
    }

    // The compose window's cards are .catt: .att-card is the reading pane's.
    #[test]
    fn attachment_cards_are_220_px() {
        assert_eq!(px(".catt", "width:"), 220.0);
    }

    #[test]
    fn the_drop_overlay_is_dashed_in_the_accent() {
        assert!(rule(".drop-overlay").contains("dashed var(--accent)"));
    }

    // `.link` stands at the top of its row, which put the name 4 px above the pill's middle.
    #[test]
    fn a_pills_name_is_in_its_middle() {
        assert!(rule(".rcp-name").contains("align-self:center"));
    }

    #[test]
    fn the_small_month_marks_busy_days_with_the_unread_color() {
        assert!(rule(".mm-dot").contains("background:var(--unread)"));
        assert!(rule(".mm-day.today .mm-dot").contains("background:var(--on-accent)"));
        assert_eq!(px(".mm-dot", "width:"), 4.0);
    }

    #[test]
    fn the_recipient_lines_are_read_at_the_body_size() {
        // Windows' Caption (12 px) read too small in the app's font next to the 14 px sender line.
        assert_eq!(px(".to-line", "font-size:calc("), 13.5);
        // Its parts are `small`, which the browser shrinks again unless told otherwise: 12 px was drawn at about 10.
        assert!(rule(".to-line small").contains("font-size:inherit"), "{}", rule(".to-line small"));
    }

    #[test]
    fn drop_downs_are_drawn_by_the_app_not_the_gtk_theme() {
        // WebKitGTK draws a native select with the GTK theme's own box, whose corners clashed with the app's.
        let select = rule(".timeselect");
        assert!(select.contains("appearance:none") && select.contains("-webkit-appearance:none"), "{select}");
        assert!(select.contains("border-radius:8px"), "{select}");
        // Its arrow, from the palette.
        assert!(select.contains("var(--muted)"), "{select}");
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
            rsx! { AppointmentDialog { calendar, request: EditorRequest::New { start, attendees: None }, on_close: |_| {} } }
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

        #[component]
        fn StaleHost() -> Element {
            let rows = vec![row("ben@x.com", "Siz", Vec::new(), None)];
            let band = Some(Band { left: 23.0, width: 4.0, label: "10:00–10:30".into() });
            rsx! { AvailabilityView { rows, band, stale: true } }
        }

        #[test]
        fn rows_left_from_a_read_that_failed_are_faint_and_without_the_band() {
            // The hint says the read failed; the rows are another day's or attendees', so the band is not put on them.
            let mut dom = VirtualDom::new(StaleHost);
            dom.rebuild_in_place();
            let html = dioxus_ssr::render(&dom);
            assert!(html.contains(r#"class="avl-rows stale""#), "{html}");
            assert!(!html.contains("avl-band"));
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
                is_private: false,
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
                editor.open(EditorRequest::New { start: at(10), attendees: None });
                // A late request (an edit whose details came in) while the dialog is open.
                editor.open(EditorRequest::New { start: at(11), attendees: None });
            });
            let shown = match editor.0() {
                Some(EditorRequest::New { start, .. }) => start.format("%H:%M").to_string(),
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

    /// The event dialog as the shell opens it: from any page, and from a card with the person invited.
    mod shell_editor {
        use crate::calendar::appointment::{AppointmentDialog, Editor, EditorLayer, EditorRequest};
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

        fn calendar() -> Shared<CalendarViewModel> {
            let server = FakeEwsServer::new();
            let now = chrono::FixedOffset::east_opt(3 * 3600).unwrap().with_ymd_and_hms(2026, 12, 14, 9, 0, 0).unwrap();
            let session = MailSession::new(server.client(), AccountSettings::default(), UserPreferences::default(), Clock::fixed(now));
            Shared(Arc::new(CalendarViewModel::new(Arc::new(session))))
        }

        fn ten() -> chrono::NaiveDateTime {
            NaiveDate::from_ymd_opt(2026, 12, 14).unwrap().and_hms_opt(10, 0, 0).unwrap()
        }

        #[component]
        fn Invite(calendar: Shared<CalendarViewModel>) -> Element {
            let request = EditorRequest::New { start: ten(), attendees: Some("Elif Kaya <elif@sirket.com>; ".into()) };
            rsx! { AppointmentDialog { calendar, request, on_close: |_| {} } }
        }

        #[tokio::test]
        async fn a_meeting_request_opens_with_the_person_invited() {
            let mut dom = VirtualDom::new_with_props(Invite, InviteProps { calendar: calendar() });
            dom.rebuild_in_place();
            let html = dioxus_ssr::render(&dom);
            assert!(html.contains(text(S::Calendar_NewEvent)));
            let attendees = html.find(r#"id="recipients-attendees""#).expect("the attendees box");
            let pill = html.find(r#"class="rcp""#).expect("a pill");
            assert!(pill < attendees && html[pill..attendees].contains("Elif Kaya"));
        }

        #[component]
        fn MailShell(calendar: Shared<CalendarViewModel>) -> Element {
            let editor = use_context_provider(|| Editor(Signal::new(None)));
            use_hook(move || editor.open(EditorRequest::New { start: ten(), attendees: None }));
            rsx! {
                div { class: "page-host", "posta" }
                EditorLayer { calendar }
            }
        }

        #[tokio::test]
        async fn the_event_dialog_opens_on_the_mail_page() {
            let mut dom = VirtualDom::new_with_props(MailShell, MailShellProps { calendar: calendar() });
            dom.rebuild_in_place();
            let html = dioxus_ssr::render(&dom);
            assert!(html.contains("posta") && html.contains(r#"role="dialog""#));
        }
    }

    mod person_card {
        use crate::contacts::card::{CardActions, PersonCard};
        use crate::pages::Shared;
        use chrono::TimeZone;
        use dioxus::prelude::*;
        use postaci_core::calendar::format::AttendanceKind;
        use postaci_core::clock::Clock;
        use postaci_core::contacts::card::{PersonCardState, PersonCardViewModel};
        use postaci_core::contacts::day_strip::DayStrip;
        use postaci_core::preferences::UserPreferences;
        use postaci_core::session::MailSession;
        use postaci_core::settings::AccountSettings;
        use postaci_core::strings::{fmt, text, S};
        use postaci_ews::fake::FakeEwsServer;
        use postaci_ews::model::{
            AutomaticReply, BusyInterval, ContactInfo, DirectoryPerson, DistributionListMember, DistributionListMembers, FreeBusyStatus, Importance,
            ItemId, MailSummary, MailboxAddress,
        };
        use std::sync::Arc;

        fn person(name: &str, address: &str, title: &str) -> DirectoryPerson {
            DirectoryPerson {
                display_name: name.into(),
                email: Some(address.into()),
                job_title: (!title.is_empty()).then(|| title.into()),
                ..DirectoryPerson::default()
            }
        }

        fn address(name: &str, address: &str) -> MailboxAddress {
            MailboxAddress { name: Some(name.into()), address: address.into() }
        }

        /// Burak, a warehouse lead: one manager above him, one report under him, away today with a reply on.
        fn burak(s: &mut PersonCardState) {
            s.address = Some(address("Burak Şahin", "burak@sirket.com"));
            s.person = Some(DirectoryPerson {
                department: Some("Lojistik".into()),
                company: Some("Kuzey".into()),
                office: Some("İstanbul Depo".into()),
                business_phone: Some("+90 212 555 01 01".into()),
                direct_reports: vec![address("Can Ak", "can@sirket.com")],
                ..person("Burak Şahin", "burak@sirket.com", "Depo Sorumlusu")
            });
            s.managers = vec![person("Elif Yıldız", "elif@sirket.com", "Operasyon Müdürü")];
            s.today = Some((AttendanceKind::Declined, "Bugün yok".into()));
            s.automatic_reply = Some(AutomaticReply { message: "Yıllık izindeyim.".into(), start: None, end: None });
        }

        #[derive(Clone, PartialEq)]
        struct Shown {
            card: Shared<PersonCardViewModel>,
            actions: bool,
            embedded: bool,
        }

        #[component]
        fn Host(shown: Shown) -> Element {
            let actions = shown.actions.then(|| CardActions {
                mail: EventHandler::new(|_| {}),
                send_file: EventHandler::new(|_| {}),
                schedule: EventHandler::new(|_| {}),
                add_contact: EventHandler::new(|_| {}),
                open_mail: EventHandler::new(|_| {}),
            });
            rsx! { PersonCard { card: shown.card.clone(), photos: None, actions, embedded: shown.embedded, on_open: |_| {} } }
        }

        fn render(fill: impl FnOnce(&mut PersonCardState), actions: bool, embedded: bool) -> String {
            let server = FakeEwsServer::new();
            let now = chrono::FixedOffset::east_opt(3 * 3600).unwrap().with_ymd_and_hms(2026, 12, 14, 9, 0, 0).unwrap();
            let session = MailSession::new(server.client(), AccountSettings::default(), UserPreferences::default(), Clock::fixed(now));
            let card = PersonCardViewModel::new(Arc::new(session));
            card.state().update(fill);
            let mut dom = VirtualDom::new_with_props(Host, HostProps { shown: Shown { card: Shared(Arc::new(card)), actions, embedded } });
            dom.rebuild_in_place();
            dioxus_ssr::render(&dom)
        }

        /// Each of `parts` is found after the one before it.
        fn in_order(html: &str, parts: &[&str]) {
            let mut at = 0;
            for part in parts {
                let found = html[at..].find(part).unwrap_or_else(|| panic!("{part} not after the one before"));
                at += found + part.len();
            }
        }

        #[tokio::test]
        async fn a_loaded_card_shows_its_parts_in_order() {
            let html = render(burak, true, false);
            in_order(&html, &[
                r#"class="person-card""#,
                "Burak Şahin",
                "Depo Sorumlusu",
                "Lojistik · Kuzey",
                r#"class="att-dot declined""#,
                "Bugün yok",
                "burak@sirket.com",
                text(S::Person_CopyAddress),
                "İstanbul Depo",
                r#"href="tel:"#,
                text(S::Contacts_SendEmail),
                text(S::Person_SendFile),
                text(S::Person_ScheduleMeeting),
                text(S::Person_AutomaticReply),
                "Yıllık izindeyim.",
                text(S::Person_Organization),
                "Elif Yıldız · Operasyon Müdürü",
                "Burak Şahin",
                &fmt(S::Person_DirectReports, &[&1]),
                "Can Ak",
            ]);
            // The chain steps in by 14 px a level: the manager at the left, Burak under him.
            assert!(html.contains(r#"class="pc-self" style="margin-left:14px""#), "{html}");
            assert!(html.contains("margin-left:-4px"));
        }

        #[tokio::test]
        async fn embedded_leaves_out_what_the_page_shows() {
            let html = render(burak, true, true);
            assert!(!html.contains("burak@sirket.com") && !html.contains("tel:") && !html.contains(text(S::Contacts_SendEmail)));
            assert!(!html.contains(r#"class="pc-head""#));
            in_order(&html, &["Bugün yok", "Yıllık izindeyim.", text(S::Person_Organization), "Can Ak"]);
        }

        #[tokio::test]
        async fn a_card_without_actions_has_no_buttons() {
            let html = render(burak, false, false);
            assert!(html.contains("burak@sirket.com") && html.contains(text(S::Person_CopyAddress)));
            for s in [S::Contacts_SendEmail, S::Person_SendFile, S::Person_ScheduleMeeting] {
                assert!(!html.contains(text(s)), "{}", text(s));
            }
        }

        #[tokio::test]
        async fn outside_the_directory_says_so() {
            let html = render(|s| s.address = Some(address("Dış Kişi", "dis@disari.com")), true, false);
            in_order(&html, &["Dış Kişi", "dis@disari.com", text(S::Contacts_SendEmail), text(S::Person_NotInDirectory)]);
            assert!(!html.contains("att-pill") && !html.contains(text(S::Person_Organization)));
            // Embedded in the Contacts page there is nothing to add.
            let embedded = render(|s| s.address = Some(address("Dış Kişi", "dis@disari.com")), true, true);
            assert!(!embedded.contains(text(S::Person_NotInDirectory)) && !embedded.contains("Dış Kişi"));
        }

        fn mail(id: &str, subject: &str, day: u32) -> MailSummary {
            MailSummary {
                item_id: ItemId::new(id, None),
                subject: subject.into(),
                from: None,
                display_to: String::new(),
                received: chrono::FixedOffset::east_opt(3 * 3600).unwrap().with_ymd_and_hms(2026, 12, day, 8, 30, 0).unwrap(),
                is_read: true,
                has_attachments: false,
                importance: Importance::Normal,
                preview: String::new(),
                item_class: "IPM.Note".into(),
            }
        }

        #[tokio::test]
        async fn the_day_is_a_strip_under_the_status() {
            let at = |h| chrono::FixedOffset::east_opt(3 * 3600).unwrap().with_ymd_and_hms(2026, 12, 14, h, 0, 0).unwrap();
            let busy = [BusyInterval { start: at(9), end: at(10), status: FreeBusyStatus::Busy }];
            let fill = move |s: &mut PersonCardState| {
                burak(s);
                s.today_strip = DayStrip::of(&busy, at(13));
            };
            for (actions, embedded) in [(true, false), (false, false), (true, true)] {
                let html = render(fill.clone(), actions, embedded);
                in_order(&html, &["Bugün yok", r#"class="pc-strip""#, r#"aria-label="09:00 – 10:00 Meşgul""#, "blk busy", "left:10%;width:10%", "pc-strip-now", "left:50%", ">08<", ">13<", ">18<"]);
            }
            // The day over, or unknown: no strip.
            assert!(!render(burak, true, false).contains("pc-strip"));
        }

        #[tokio::test]
        async fn the_strips_place_is_held_while_the_day_loads() {
            let loading = |s: &mut PersonCardState| {
                burak(s);
                s.today = None;
                s.is_loading_today = true;
            };
            let html = render(loading, true, false);
            assert!(html.contains(r#"class="pc-strip""#) && !html.contains("blk busy") && !html.contains("pc-strip-now"), "{html}");
        }

        #[tokio::test]
        async fn the_last_messages_open_from_the_card() {
            let fill = |s: &mut PersonCardState| {
                burak(s);
                s.recent_mail = vec![mail("M1", "Depo sayımı", 14), mail("M2", "  ", 2)];
            };
            for embedded in [false, true] {
                let html = render(fill, true, embedded);
                in_order(&html, &["Yıllık izindeyim.", text(S::Person_RecentMail), "Depo sayımı", "08:30", text(S::Common_NoSubject), text(S::Person_ShowAllMail), text(S::Person_Organization)]);
            }
            // Nothing opens from the compose window's card, and nothing found leaves no heading.
            assert!(!render(fill, false, false).contains(text(S::Person_RecentMail)));
            assert!(!render(burak, true, false).contains(text(S::Person_RecentMail)));
        }

        #[tokio::test]
        async fn faint_lines_hold_the_messages_place() {
            let loading = |s: &mut PersonCardState| {
                burak(s);
                s.is_loading_recent_mail = true;
            };
            let html = render(loading, true, false);
            in_order(&html, &[text(S::Person_RecentMail), "pc-mail-wait", "pc-mail-wait", "pc-mail-wait"]);
            assert!(!html.contains(text(S::Person_ShowAllMail)));
        }

        #[tokio::test]
        async fn your_contacts_fill_in_someone_outside_the_company() {
            let outside = |s: &mut PersonCardState| s.address = Some(address("Kemal Aksoy", "kemal@disari.com"));
            let html = render(outside, true, false);
            in_order(&html, &["kemal@disari.com", text(S::Person_NotInDirectory), text(S::Contacts_AddToMine)]);
            // Without buttons nothing can be added.
            assert!(!render(outside, false, false).contains(text(S::Contacts_AddToMine)));

            let saved = |s: &mut PersonCardState| {
                s.address = Some(address("Kemal Aksoy", "kemal@disari.com"));
                s.contact = Some(ContactInfo {
                    display_name: "Kemal Aksoy".into(),
                    job_title: Some("Satın Alma Müdürü".into()),
                    company: Some("Denizyolu".into()),
                    mobile_phone: Some("+90 555 000 00 00".into()),
                    ..ContactInfo::default()
                });
            };
            let html = render(saved, true, false);
            in_order(&html, &["Kemal Aksoy", "Satın Alma Müdürü", "Denizyolu", "+90 555 000 00 00", text(S::Person_InContacts)]);
            assert!(!html.contains(text(S::Person_NotInDirectory)) && !html.contains(text(S::Contacts_AddToMine)));
        }

        #[tokio::test]
        async fn a_list_shows_members_not_a_day() {
            let html = render(
                |s| {
                    s.address = Some(address("Depo Ekibi", "depo@sirket.com"));
                    s.person = Some(DirectoryPerson { is_distribution_list: true, ..person("Depo Ekibi", "depo@sirket.com", "") });
                    s.members = Some(DistributionListMembers {
                        members: vec![
                            DistributionListMember { address: address("Ali Veli", "ali@sirket.com"), is_group: false },
                            DistributionListMember { address: address("Vardiya", "vardiya@sirket.com"), is_group: true },
                        ],
                        total_count: 3,
                    });
                },
                false,
                false,
            );
            in_order(&html, &[&fmt(S::Person_Members, &[&3]), "Vardiya", "Ali Veli", &fmt(S::Person_MoreMembers, &[&"1"])]);
            assert!(!html.contains("att-pill") && !html.contains(text(S::Person_Organization)));
        }
    }

    mod attachment_row {
        use crate::mail::attachments::{AttachmentList, AttachmentListProps};
        use crate::pages::Shared;
        use dioxus::prelude::*;
        use postaci_core::clock::Clock;
        use postaci_core::mail::items::AttachmentViewModel;
        use postaci_core::mail::main::MainViewModel;
        use postaci_core::session::MailSession;
        use postaci_core::strings::{text, S};
        use postaci_demo::{DemoMailbox, DemoOptions, DemoTransport};
        use postaci_ews::model::AttachmentInfo;
        use std::sync::Arc;

        fn render(names: &[&str]) -> String {
            let demo = DemoTransport::new(DemoMailbox::new(postaci_core::strings::language(), chrono::Local::now()));
            let session = MailSession::new(demo.client_with(&DemoOptions::default()), Default::default(), Default::default(), Clock::system());
            let attachments = names
                .iter()
                .map(|n| AttachmentViewModel { info: AttachmentInfo {
                    id: (*n).into(), name: (*n).into(), content_type: None, content_id: None, size: 2048, is_inline: false, is_item_attachment: false,
                } })
                .collect();
            let props = AttachmentListProps {
                mail: Shared(Arc::new(MainViewModel::new(Arc::new(session)))),
                attachments,
                summary: "2 ek · 4 KB".into(),
                size: "4 KB".into(),
            };
            let mut dom = VirtualDom::new_with_props(AttachmentList, props);
            dom.rebuild_in_place();
            dioxus_ssr::render(&dom)
        }

        #[tokio::test]
        async fn saving_all_comes_after_the_files_with_the_total_size() {
            let html = render(&["Program.pdf", "Liste.xlsx"]);
            let all = html.find(text(S::Mail_SaveAll)).expect("save all");
            assert!(html.find("Liste.xlsx, ").unwrap() < all, "{html}");
            assert!(html[all..].contains("4 KB"));
            assert!(html.contains("title=\"2 ek · 4 KB\""), "the count is in its tooltip: {html}");
        }

        #[tokio::test]
        async fn one_file_has_nothing_to_save_all_of() {
            let html = render(&["Program.pdf"]);
            assert!(html.contains("Program.pdf") && !html.contains(text(S::Mail_SaveAll)));
        }
    }

    mod reading_pane {
        use crate::mail::header::RecipientLinks;
        use dioxus::prelude::*;
        use postaci_core::strings::{fmt, S};
        use postaci_ews::model::MailboxAddress;

        #[component]
        fn Host(count: usize) -> Element {
            let people: Vec<MailboxAddress> =
                (1..=count).map(|i| MailboxAddress { name: Some(format!("Kişi {i}")), address: format!("k{i}@sirket.com") }).collect();
            rsx! { RecipientLinks { people, id: "to" } }
        }

        fn render(count: usize) -> String {
            let mut dom = VirtualDom::new_with_props(Host, HostProps { count });
            dom.rebuild_in_place();
            dioxus_ssr::render(&dom)
        }

        #[component]
        fn Menu() -> Element {
            let open = use_signal(|| true);
            rsx! { crate::mail::reading::MoreMenu { open, on_print: |_| {} } }
        }

        #[test]
        fn the_print_item_is_enabled_with_a_message() {
            let mut dom = VirtualDom::new(Menu);
            dom.rebuild_in_place();
            let html = dioxus_ssr::render(&dom);
            let item = &html[html.find("role=\"menuitem\"").expect("the print item")..];
            let item = &item[..item.find("</button>").unwrap()];
            assert!(item.contains(postaci_core::strings::text(S::Mail_Print)) && !item.contains("disabled"), "{item}");
        }

        #[test]
        fn each_recipient_is_a_link_and_long_lists_end_in_more() {
            let four = render(4);
            assert_eq!(four.matches(r#"class="name-link""#).count(), 4);
            assert!(four.contains(r#"id="card-to-3""#) && four.contains("; "));
            assert!(!four.contains("daha"));

            let six = render(6);
            assert_eq!(six.matches(r#"class="name-link""#).count(), 3);
            assert!(!six.contains("Kişi 4"));
            assert!(six.contains(&fmt(S::Mail_MoreRecipients, &[&3])));
        }

        #[test]
        fn the_more_link_stays_in_its_line() {
            // It was "name-link more", and `.more` is the message list's loading strip (position:absolute): the link
            // left the header and stood over the sender's picture.
            let six = render(6);
            let more = &six[..six.find(&fmt(S::Mail_MoreRecipients, &[&3])).unwrap()];
            let class = &more[more.rfind("class=\"").unwrap() + 7..];
            let class = &class[..class.find('"').unwrap()];
            for name in class.split_whitespace() {
                let rule = crate::APP_CSS.find(&format!("\n.{name}{{")).map(|at| &crate::APP_CSS[at..at + crate::APP_CSS[at..].find('}').unwrap()]);
                assert!(!rule.is_some_and(|r| r.contains("position:")), "{class}: {rule:?}");
            }
        }
    }

    mod recipient_box {
        use crate::compose::recipient_box::{source_of, RecipientBox, RecipientSource};
        use dioxus::prelude::*;
        use postaci_ews::model::MailboxAddress;
        use std::collections::HashMap;
        use std::future::Future;
        use std::pin::Pin;

        struct Nobody;

        impl RecipientSource for Nobody {
            fn suggest(&self, _: String) -> Pin<Box<dyn Future<Output = Vec<MailboxAddress>>>> {
                Box::pin(async { Vec::new() })
            }
            fn find_name(&self, _: String) -> Pin<Box<dyn Future<Output = Option<String>>>> {
                Box::pin(async { None })
            }
        }

        #[component]
        fn Host(opens: bool) -> Element {
            let source = use_hook(|| source_of(Nobody));
            let on_pill_open = opens.then(|| EventHandler::new(|_: (MailboxAddress, String)| {}));
            rsx! {
                RecipientBox { source, value: "Elif Yıldız <elif@sirket.com>; ", on_change: |_| {}, marks: HashMap::new(), id: "to",
                    label: "Kime", on_pill_open }
            }
        }

        fn render(opens: bool) -> String {
            let mut dom = VirtualDom::new_with_props(Host, HostProps { opens });
            dom.rebuild_in_place();
            dioxus_ssr::render(&dom)
        }

        #[tokio::test]
        async fn a_pill_opens_the_card_when_asked() {
            let opens = render(true);
            assert!(opens.contains(r#"id="pill-to-0""#), "{opens}");
            assert!(opens.contains(r#"class="rcp-name link""#));
            let plain = render(false);
            assert!(!plain.contains("pill-to-0") && plain.contains(r#"class="rcp-name""#));
        }
    }

    mod contacts_page {
        use crate::contacts::card::CardActions;
        use crate::contacts::page::ContactsPage;
        use crate::pages::Shared;
        use chrono::TimeZone;
        use dioxus::prelude::*;
        use postaci_core::clock::Clock;
        use postaci_core::contacts::item::ContactItem;
        use postaci_core::contacts::view_model::{ContactSource, ContactsState, ContactsViewModel};
        use postaci_core::preferences::UserPreferences;
        use postaci_core::session::MailSession;
        use postaci_core::settings::AccountSettings;
        use postaci_core::strings::{text, S};
        use postaci_ews::fake::FakeEwsServer;
        use postaci_ews::model::{ContactInfo, ItemId};
        use std::sync::Arc;

        /// One of your contacts (with an id) or a directory entry (without).
        fn contact(name: &str, email: Option<&str>, mine: bool) -> ContactItem {
            ContactItem::new(ContactInfo {
                item_id: mine.then(|| ItemId::new(format!("c-{name}"), None)),
                display_name: name.into(),
                email: email.map(str::to_owned),
                job_title: Some("Uzman".into()),
                ..ContactInfo::default()
            })
        }

        fn mine() -> Vec<ContactItem> {
            ["Ayşe Kaya", "Ali Veli", "Burak Şahin", "Can Ak", "Çiğdem Er", "Elif Yıldız", "Emre Çelik", "Kemal Aksoy", "Nazlı Erdem", "Zeynep Su"]
                .iter()
                .map(|n| contact(n, Some("kisi@sirket.com"), true))
                .collect()
        }

        #[component]
        fn Host(contacts: Shared<ContactsViewModel>) -> Element {
            let actions = CardActions {
                mail: EventHandler::new(|_| {}),
                send_file: EventHandler::new(|_| {}),
                schedule: EventHandler::new(|_| {}),
                add_contact: EventHandler::new(|_| {}),
                open_mail: EventHandler::new(|_| {}),
            };
            rsx! { ContactsPage { contacts, photos: None, actions } }
        }

        fn render(fill: impl FnOnce(&mut ContactsState)) -> String {
            let server = FakeEwsServer::new();
            let now = chrono::FixedOffset::east_opt(3 * 3600).unwrap().with_ymd_and_hms(2026, 12, 14, 9, 0, 0).unwrap();
            let session = MailSession::new(server.client(), AccountSettings::default(), UserPreferences::default(), Clock::fixed(now));
            let contacts = ContactsViewModel::new(Arc::new(session));
            contacts.state().update(fill);
            let mut dom = VirtualDom::new_with_props(Host, HostProps { contacts: Shared(Arc::new(contacts)) });
            dom.rebuild_in_place();
            dioxus_ssr::render(&dom)
        }

        /// The opening tag of the element with this id.
        fn tag<'a>(html: &'a str, id: &str) -> &'a str {
            let at = html.find(&format!(r#"id="{id}""#)).unwrap_or_else(|| panic!("no #{id}"));
            let start = html[..at].rfind('<').unwrap();
            &html[start..at + html[at..].find('>').unwrap()]
        }

        /// Where the element that opens at `at` ends (just after its closing tag).
        fn element_end(html: &str, at: usize) -> usize {
            let mut depth = 0;
            let mut i = at;
            loop {
                let open = html[i..].find("<div").map(|p| p + i);
                let close = html[i..].find("</div>").map(|p| p + i).expect("a closing tag");
                match open {
                    Some(o) if o < close => {
                        depth += 1;
                        i = o + 4;
                    }
                    _ => {
                        depth -= 1;
                        i = close + 6;
                        if depth == 0 {
                            return i;
                        }
                    }
                }
            }
        }

        #[tokio::test]
        async fn the_listbox_holds_only_its_rows() {
            let html = render(|s| {
                s.contacts = mine();
                s.by_letter = true;
                s.has_more = true;
            });
            // Nothing selected: no empty active row.
            assert!(!tag(&html, "contact-list").contains("aria-activedescendant"), "{}", tag(&html, "contact-list"));
            // "Daha fazla yükle" is a button under the list, not an item of it.
            let list = html.find(r#"id="contact-list""#).unwrap();
            let list = html[..list].rfind('<').unwrap();
            let more = html.find(r#"class="more-row""#).expect("the load-more row");
            assert!(more > element_end(&html, list));
            let html = render(|s| {
                s.contacts = mine();
                s.selected = Some(2);
            });
            assert!(tag(&html, "contact-list").contains(r#"aria-activedescendant="contact-2""#));
        }

        #[tokio::test]
        async fn letters_head_your_contacts() {
            let html = render(|s| {
                s.contacts = mine();
                s.by_letter = true;
            });
            // A, B, C, Ç, E, K, N, Z: the letter alone, apart from the rows.
            assert_eq!(html.matches(r#"class="cl-letter""#).count(), 8, "{html}");
            assert_eq!(html.matches(r#"role="option""#).count(), 10);
            let (a, ali, b) = (html.find(">A<").unwrap(), html.find("Ali Veli").unwrap(), html.find(">B<").unwrap());
            assert!(a < ali && ali < b);
        }

        #[tokio::test]
        async fn the_directory_has_its_hint_and_no_letters() {
            let html = render(|s| s.source = ContactSource::Directory);
            assert!(html.contains(text(S::Contacts_DirectorySearchHint)));
            assert!(html.contains(text(S::Contacts_DirectoryHint)));
            assert!(html.contains(text(S::Contacts_SearchDirectoryPlaceholder)));
            assert!(!html.contains("cl-letter") && !html.contains(r#"role="option""#));

            let found = render(|s| {
                s.source = ContactSource::Directory;
                s.by_letter = false;
                s.search_text = "emre".into();
                s.contacts = vec![contact("Emre Çelik", Some("emre@sirket.com"), false)];
            });
            assert!(!found.contains("cl-letter") && found.contains("Emre Çelik"), "{found}");
        }

        #[tokio::test]
        async fn the_toolbar_follows_the_selection() {
            let own = render(|s| {
                s.contacts = mine();
                s.selected = Some(0);
            });
            assert!(own.contains(text(S::Common_Edit)) && own.contains(text(S::Common_Delete)));
            assert!(!own.contains(text(S::Contacts_AddToMine)));
            assert!(!tag(&own, "ct-mail").contains("disabled"), "{}", tag(&own, "ct-mail"));

            let directory = render(|s| {
                s.source = ContactSource::Directory;
                s.by_letter = false;
                s.contacts = vec![contact("Emre Çelik", Some("emre@sirket.com"), false)];
                s.selected = Some(0);
            });
            assert!(directory.contains(text(S::Contacts_AddToMine)));
            assert!(!directory.contains(text(S::Common_Edit)) && !directory.contains(text(S::Common_Delete)));

            let no_address = render(|s| {
                s.contacts = vec![contact("Adressiz Kişi", None, true)];
                s.selected = Some(0);
            });
            for id in ["ct-mail", "ct-file", "ct-meeting"] {
                assert!(tag(&no_address, id).contains("disabled"), "{id}: {}", tag(&no_address, id));
            }
        }

        #[tokio::test]
        async fn no_selection_says_select_a_contact() {
            let html = render(|s| s.contacts = mine());
            assert!(html.contains(text(S::Contacts_SelectContact)));
            assert!(!html.contains(r#"id="ct-mail""#));
            assert!(html.contains(r#"data-pane="list""#) && html.contains(r#"data-pane="detail""#));
        }

        #[tokio::test]
        async fn the_count_strip_shows_only_with_text() {
            let counted = render(|s| {
                s.contacts = mine();
                s.status_text = "10 kişi".into();
            });
            assert!(counted.contains(r#"class="status""#) && counted.contains("10 kişi"));
            let none = render(|s| s.source = ContactSource::Directory);
            assert!(!none.contains(r#"class="status""#));
        }
    }

    mod contact_dialog {
        use crate::contacts::dialog::ContactDialog;
        use crate::pages::Shared;
        use chrono::TimeZone;
        use dioxus::prelude::*;
        use postaci_core::clock::Clock;
        use postaci_core::contacts::item::ContactItem;
        use postaci_core::contacts::view_model::ContactsViewModel;
        use postaci_core::preferences::UserPreferences;
        use postaci_core::session::MailSession;
        use postaci_core::settings::AccountSettings;
        use postaci_core::strings::{text, S};
        use postaci_ews::fake::FakeEwsServer;
        use postaci_ews::model::{ContactInfo, ItemId};
        use std::sync::Arc;

        #[component]
        fn Host(contacts: Shared<ContactsViewModel>, editing: Option<ContactInfo>, error: Option<String>) -> Element {
            rsx! { ContactDialog { contacts, editing, error, on_close: |_| {} } }
        }

        fn render(editing: Option<usize>) -> String {
            render_with(editing, None)
        }

        fn render_with(editing: Option<usize>, error: Option<String>) -> String {
            let server = FakeEwsServer::new();
            let now = chrono::FixedOffset::east_opt(3 * 3600).unwrap().with_ymd_and_hms(2026, 12, 14, 9, 0, 0).unwrap();
            let session = MailSession::new(server.client(), AccountSettings::default(), UserPreferences::default(), Clock::fixed(now));
            let contacts = ContactsViewModel::new(Arc::new(session));
            contacts.state().update(|s| {
                // Only a display name, as contacts made elsewhere often are.
                s.contacts = vec![ContactItem::new(ContactInfo {
                    item_id: Some(ItemId::new("c1", None)),
                    display_name: "Ayşe Nur Kaya".into(),
                    email: Some("ayse@sirket.com".into()),
                    company: Some("Kuzey".into()),
                    mobile_phone: Some("0532 000 00 00".into()),
                    ..ContactInfo::default()
                })];
            });
            let editing = editing.and_then(|i| contacts.state().read(|s| s.contacts.get(i).map(|c| c.contact.clone())));
            let mut dom = VirtualDom::new_with_props(Host, HostProps { contacts: Shared(Arc::new(contacts)), editing, error });
            dom.rebuild_in_place();
            dioxus_ssr::render(&dom)
        }

        #[tokio::test]
        async fn fields_come_in_three_groups() {
            let html = render(None);
            assert!(html.contains(r#"role="dialog""#) && html.contains(r#"aria-modal="true""#));
            assert!(html.contains(text(S::Contacts_New)));
            let mut at = html.find("ctd-preview").expect("the preview");
            let groups = [
                &[S::Contacts_GivenName, S::Contacts_Surname][..],
                &[S::Common_Email, S::Contacts_BusinessPhone, S::Contacts_MobilePhone][..],
                &[S::Contacts_Company, S::Contacts_JobTitle, S::Contacts_Department][..],
            ];
            for (i, group) in groups.iter().enumerate() {
                let start = html[at..].find(r#"class="ctd-group""#).unwrap_or_else(|| panic!("group {i}")) + at;
                let end = html[start + 1..].find(r#"class="ctd-group""#).map_or(html.len(), |e| e + start + 1);
                let mut inside = start;
                for s in *group {
                    inside = html[inside..end].find(text(*s)).unwrap_or_else(|| panic!("{} in group {i}", text(*s))) + inside;
                }
                at = end.min(html.len() - 1);
            }
        }

        #[tokio::test]
        async fn save_is_off_until_a_name() {
            let html = render(None);
            let save = html.find(&format!(">{}<", text(S::Common_Save))).unwrap();
            let tag = &html[html[..save].rfind("<button").unwrap()..save];
            assert!(tag.contains("disabled"), "{tag}");
        }

        #[tokio::test]
        async fn a_save_error_shows_in_the_strip() {
            let html = render_with(Some(0), Some("Kişi kaydedilemedi: HTTP 503".into()));
            assert!(html.contains(r#"role="alert""#) && html.contains("Kişi kaydedilemedi: HTTP 503"));
            assert!(!render(Some(0)).contains(r#"role="alert""#));
        }

        #[tokio::test]
        async fn editing_fills_the_fields() {
            let html = render(Some(0));
            assert!(html.contains(text(S::Contacts_Edit)));
            for value in ["Ayşe", "Nur Kaya", "ayse@sirket.com", "Kuzey", "0532 000 00 00"] {
                assert!(html.contains(&format!(r#"value="{value}""#)), "{value}");
            }
            let save = html.find(&format!(">{}<", text(S::Common_Save))).unwrap();
            assert!(!html[html[..save].rfind("<button").unwrap()..save].contains("disabled"));
        }
    }

    /// The window's theme from the live preferences (Aşama 6): what the settings page changes shows at once.
    mod theme_root {
        use crate::theme::LiveTheme;
        use dioxus::prelude::*;
        use postaci_core::model::Model;
        use postaci_core::preferences::{AppTheme, UserPreferences};
        use postaci_core::theme::library::ColorSetLibrary;
        use postaci_core::theme::{builtin, default_palette};

        #[component]
        fn Host(preferences: Model<UserPreferences>, color_sets: ColorSetLibrary, scale: u32) -> Element {
            rsx! { LiveTheme { preferences, color_sets, font: String::new(), scale, span { "x" } } }
        }

        fn render_with(preferences: UserPreferences, color_sets: ColorSetLibrary, scale: u32) -> String {
            let mut dom = VirtualDom::new_with_props(Host, HostProps { preferences: Model::new(preferences), color_sets, scale });
            dom.rebuild_in_place();
            dioxus_ssr::render(&dom)
        }

        fn render(preferences: UserPreferences, scale: u32) -> String {
            render_with(preferences, ColorSetLibrary::new(None), scale)
        }

        #[test]
        fn page_follows_the_current_set() {
            let library = ColorSetLibrary::new(None);
            let light = UserPreferences { theme: AppTheme::Light, ..Default::default() };
            assert!(render_with(light.clone(), library.clone(), 100).contains(&format!("--accent: {};", default_palette().light["accent"])));
            library.select(Some("Kehribar"));
            let kehribar = &builtin()[2];
            assert!(render_with(light, library, 100).contains(&format!("--accent: {};", kehribar.light["accent"])));
        }

        #[component]
        fn Background(color_sets: ColorSetLibrary) -> Element {
            let background = crate::theme::use_message_background(&color_sets);
            rsx! { span { "{background}" } }
        }

        #[test]
        fn the_dark_body_takes_the_sets_message_background() {
            let library = ColorSetLibrary::new(None);
            library.select(Some("Grafit"));
            let mut dom = VirtualDom::new_with_props(Background, BackgroundProps { color_sets: library });
            dom.rebuild_in_place();
            assert!(dioxus_ssr::render(&dom).contains(&builtin()[3].dark["messageBackground"]));
        }

        #[test]
        fn the_theme_follows_the_live_preferences() {
            assert!(render(UserPreferences { theme: AppTheme::Dark, ..Default::default() }, 100).contains("data-m=\"dark\""));
            assert!(render(UserPreferences { theme: AppTheme::Light, ..Default::default() }, 100).contains("data-m=\"light\""));
        }

        #[component]
        fn Rounded(rounded: bool) -> Element {
            rsx! { LiveTheme { preferences: Model::new(UserPreferences::default()), color_sets: ColorSetLibrary::new(None),
                font: String::new(), scale: 100, rounded, span { "x" } } }
        }

        #[test]
        fn a_window_with_the_apps_own_title_bar_has_round_corners() {
            let render = |rounded| {
                let mut dom = VirtualDom::new_with_props(Rounded, RoundedProps { rounded });
                dom.rebuild_in_place();
                dioxus_ssr::render(&dom)
            };
            assert!(render(true).contains("class=\"win round\""));
            assert!(render(false).contains("class=\"win\""));
        }

        #[test]
        fn transparency_off_paints_solid_panels() {
            assert!(render(UserPreferences { transparent_panels: false, ..Default::default() }, 100).contains("class=\"win solid\""));
            assert!(render(UserPreferences::default(), 100).contains("class=\"win\""));
        }

        #[test]
        fn the_interface_scale_reaches_the_root() {
            assert!(render(UserPreferences::default(), 115).contains("--ui-scale: 1.15;"));
            assert!(render(UserPreferences::default(), 100).contains("--ui-scale: 1;"));
        }
    }

    #[test]
    fn text_sizes_follow_the_interface_scale() {
        // Every text size but the title bar's grows with "Arayüz boyutu".
        let fixed: Vec<&str> = APP_CSS.split('}').filter(|r| r.contains("font-size:") && !r.trim_start().starts_with(".tb")).filter(|r| {
            r.split("font-size:").skip(1).any(|v| !v.starts_with("calc(") && !v.starts_with("inherit") && !v.starts_with("0"))
        }).collect();
        assert!(fixed.is_empty(), "fixed text sizes: {fixed:?}");
    }

    /// "Oturumu kapat": the password goes, and the sign-in page that follows waits for it (Review Focus 5).
    mod shell_sign_out {
        use crate::args::Args;
        use crate::pages::login::LoginPage;
        use crate::pages::Shared;
        use dioxus::prelude::*;
        use postaci_core::clock::Clock;
        use postaci_core::login::LoginViewModel;
        use postaci_core::settings::{CredentialStore, MemoryCredentialStore, SettingsStore};
        use postaci_core::settings_view::{SettingsNotice, SettingsViewModel};
        use postaci_core::strings::{text, S};
        use secrecy::SecretString;
        use std::sync::Arc;

        #[tokio::test]
        async fn signing_out_forgets_the_password_and_shows_the_sign_in_page() {
            let dir = std::env::temp_dir().join(format!("postaci-sign-out-{}", std::process::id()));
            let store = SettingsStore::new(dir.clone());
            let args = Args { demo: true, ..Args::default() };
            let session = crate::session::demo::session(&args, &store);
            store.save(&session.account).unwrap();
            let user = session.account.effective_user_name();
            let credentials = Arc::new(MemoryCredentialStore::default());
            credentials.save_password(&user, &SecretString::from("parola")).unwrap();
            let login = |c: Arc<MemoryCredentialStore>| LoginViewModel::new(store.clone(), c, Arc::new(crate::session::ServerTransports), Clock::system());
            assert!(login(credentials.clone()).can_auto_connect(), "before: the saved account connects by itself");

            let settings = SettingsViewModel::new(Arc::new(session), credentials.clone(), Vec::new(), postaci_core::model::Model::new(None));
            let mut notices = settings.notices();
            settings.sign_out();
            assert_eq!(notices.try_recv().unwrap(), SettingsNotice::SignedOut);
            assert!(credentials.get_password(&user).is_none());

            let vm = login(credentials);
            assert!(!vm.can_auto_connect(), "after: it waits for the password");
            #[component]
            fn Host(vm: Shared<LoginViewModel>) -> Element {
                rsx! { LoginPage { vm, on_connected: |_| {} } }
            }
            let mut dom = VirtualDom::new_with_props(Host, HostProps { vm: Shared(Arc::new(vm)) });
            dom.rebuild_in_place();
            let html = dioxus_ssr::render(&dom);
            assert!(html.contains(text(S::Login_Password)), "the sign-in page");
            let _ = std::fs::remove_dir_all(dir);
        }
    }

    /// The settings page on the demo mailbox (Aşama 6).
    mod settings_page {
        use crate::args::Args;
        use crate::pages::Shared;
        use crate::settings::{SettingsPage, SettingsPageProps};
        use dioxus::prelude::*;
        use postaci_core::auto_reply::AutoReplyViewModel;
        use postaci_core::model::Model;
        use crate::settings::SettingsUi;
        use postaci_core::preferences::UserPreferences;
        use postaci_core::settings::{CredentialStore, MemoryCredentialStore, SettingsStore};
        use postaci_core::settings_page::layout::{CardId, Section};
        use secrecy::SecretString;
        use postaci_core::settings_view::SettingsViewModel;
        use postaci_core::strings::{text, S};
        use postaci_core::theme::editor::ColorSetEditor;
        use std::sync::Arc;

        pub(crate) fn props(error: Option<&str>) -> SettingsPageProps {
            props_with(error, Arc::new(MemoryCredentialStore::default()), |_| {})
        }

        pub(crate) fn props_with(error: Option<&str>, credentials: Arc<dyn CredentialStore>, change: impl FnOnce(&mut UserPreferences)) -> SettingsPageProps {
            let dir = std::env::temp_dir().join(format!("postaci-settings-page-{}", std::process::id()));
            let session = Arc::new(crate::session::demo::session(&Args { demo: true, ..Args::default() }, &SettingsStore::new(dir)));
            session.preferences.update(change);
            let saver_error = Model::new(error.map(str::to_owned));
            let settings = SettingsViewModel::new(session.clone(), credentials, vec!["Noto Sans".into()], saver_error);
            let colors = ColorSetEditor::new(session.color_sets.clone(), session.preferences.clone());
            SettingsPageProps {
                settings: Shared(Arc::new(settings)),
                auto_reply: Shared(Arc::new(AutoReplyViewModel::new(session))),
                colors: Shared(Arc::new(colors)),
                section: None,
                search: None,
            }
        }

        /// The page with some expanders open, as the shell keeps them.
        pub(crate) fn render_open(p: SettingsPageProps, section: Section, open: &[CardId]) -> String {
            #[component]
            fn Host(p: SettingsPageProps, section: Section, open: Vec<CardId>) -> Element {
                use_context_provider(|| SettingsUi { section: Signal::new(section), open: Signal::new(open.iter().copied().collect()) });
                rsx! { SettingsPage { ..p } }
            }
            let mut dom = VirtualDom::new_with_props(Host, HostProps { p, section, open: open.to_vec() });
            dom.rebuild_in_place();
            dioxus_ssr::render(&dom)
        }

        pub(crate) fn render_with(p: SettingsPageProps, section: Option<Section>) -> String {
            let mut dom = VirtualDom::new_with_props(SettingsPage, SettingsPageProps { section, ..p });
            dom.rebuild_in_place();
            dioxus_ssr::render(&dom)
        }

        fn render(section: Option<Section>) -> String {
            render_with(props(None), section)
        }

        #[tokio::test]
        async fn the_sections_list_in_the_windows_order() {
            let html = render(None);
            let mut at = 0;
            for s in Section::ALL {
                let name = format!(">{}<", s.list_name());
                let found = html[at..].find(&name).unwrap_or_else(|| panic!("{} after {at}", s.list_name()));
                at += found + name.len();
            }
            assert!(html.contains(text(S::Settings_AutoRepliesShort)) && html.contains("role=\"listbox\""));
        }

        #[tokio::test]
        async fn the_first_section_is_mail_with_its_groups() {
            let html = render(None);
            assert!(html.contains(&format!("<h2 aria-live=\"polite\">{}</h2>", text(S::Nav_Mail))), "{html}");
            for group in [S::Settings_GroupReading, S::Settings_GroupNewMail, S::Settings_GroupWriting] {
                assert!(html.contains(&format!(">{}<", text(group))), "{}", text(group));
            }
            assert!(html.contains(text(S::Settings_MarkRead)) && html.contains(text(S::Settings_Signature)));
        }

        #[tokio::test]
        async fn a_closed_expander_shows_its_value() {
            let html = render(None);
            // Quiet hours are off by default.
            let card = &html[html.find(text(S::Settings_QuietHours)).unwrap()..];
            let summary = &card[card.find("class=\"sum\"").unwrap()..];
            assert!(summary.starts_with(&format!("class=\"sum\">{}<", text(S::Common_Off))), "{}", &summary[..60]);
            assert!(!html.contains(text(S::Settings_QuietWeekends)), "closed: its inner cards are not drawn");
            let fonts = render(Some(Section::Fonts));
            assert!(fonts.contains(&format!("{} · {}", text(S::Settings_DefaultFont), text(S::Settings_SizeNormal))));
        }

        #[tokio::test]
        async fn a_switch_says_on_or_off() {
            let html = render(None);
            let at = html.find(&format!("aria-label=\"{}\"", text(S::Settings_RemoteImages))).expect("the remote images switch");
            let switch = &html[html[..at].rfind("<button").unwrap()..];
            let switch = &switch[..switch.find("</button>").unwrap()];
            assert!(switch.contains("role=\"switch\"") && switch.contains("aria-checked=\"false\""), "{switch}");
            assert!(switch.contains(&format!(">{}<", text(S::Common_Off))));
        }

        #[tokio::test]
        async fn the_save_error_bar_shows_only_with_text() {
            assert!(!render(None).contains("class=\"bar error\""));
            let html = render_with(props(Some("Ayarlar kaydedilemedi: disk dolu")), None);
            assert!(html.contains("class=\"bar error\"") && html.contains("Ayarlar kaydedilemedi: disk dolu"));
        }

        #[tokio::test]
        async fn the_rail_button_opens_settings() {
            use crate::shell::{Rail, RailProps};
            use crate::shortcuts::Page;
            #[component]
            fn Host(start: Page) -> Element {
                let page = use_signal(|| start);
                let nav_open = use_signal(|| false);
                rsx! { Rail { page, nav_open } }
            }
            let draw = |start| {
                let mut dom = VirtualDom::new_with_props(Host, HostProps { start });
                dom.rebuild_in_place();
                dioxus_ssr::render(&dom)
            };
            let button = |html: &str| {
                let at = html.find(&format!("title=\"{}\"", text(S::Nav_Settings))).expect("the settings button");
                let start = html[..at].rfind("<button").unwrap();
                html[start..start + html[start..].find('>').unwrap()].to_owned()
            };
            let mail = button(&draw(Page::Mail));
            assert!(!mail.contains("disabled") && mail.contains("aria-current=\"false\""), "{mail}");
            let on = button(&draw(Page::Settings));
            assert!(on.contains("rail-item on") && on.contains("aria-current=\"page\""), "{on}");
            let _ = RailProps::builder;
        }

        /// The card's element, from its anchor to the next card.
        fn card(html: &str, id: CardId) -> &str {
            let anchor = format!("id=\"card-{id:?}\"");
            let at = html.find(&anchor).unwrap_or_else(|| panic!("{id:?}"));
            let start = html[..at].rfind('<').unwrap();
            let after = at + anchor.len();
            let end = html[after..].find("id=\"card-").map_or(html.len(), |e| after + html[after..e + after].rfind('<').unwrap_or(e));
            &html[start..end]
        }

        #[tokio::test]
        async fn the_delay_box_shows_only_for_after_a_delay() {
            assert!(!render(None).contains("id=\"mark-read-delay\""));
            let html = render_with(props_with(None, Arc::new(MemoryCredentialStore::default()), |p| {
                p.mark_as_read = postaci_core::preferences::MarkAsReadMode::AfterDelay;
                p.mark_as_read_delay_seconds = 5;
            }), None);
            let at = html.find("id=\"mark-read-delay\"").expect("the delay box");
            let input = &html[html[..at].rfind("<input").unwrap()..];
            let input = &input[..input.find('>').unwrap()];
            assert!(input.contains("min=\"1\"") && input.contains("max=\"120\"") && input.contains("value=\"5\""), "{input}");
            assert!(input.contains(&format!("title=\"{}\"", text(S::Settings_Seconds))));
        }

        #[tokio::test]
        async fn quiet_hours_are_off_while_notifications_are_off() {
            let on = render(None);
            assert!(card(&on, CardId::QuietHours).contains("aria-disabled=\"false\""));
            let off = render_with(props_with(None, Arc::new(MemoryCredentialStore::default()), |p| p.show_notifications = false), None);
            assert!(card(&off, CardId::QuietHours).contains("aria-disabled=\"true\""));
            let open = render_open(props(None), Section::Mail, &[CardId::QuietHours]);
            let range = card(&open, CardId::QuietRange);
            assert!(range.contains(&format!("aria-label=\"{}\"", text(S::Settings_QuietFrom))));
            assert!(range.contains(&format!("aria-label=\"{}\"", text(S::Settings_QuietTo))));
            assert!(range.contains("role=\"switch\""));
        }

        #[tokio::test]
        async fn the_signature_editor_is_a_vertical_card() {
            let html = render(None);
            let signature = card(&html, CardId::Signature);
            assert!(signature.starts_with("<div id=\"card-Signature\" class=\"scard vertical\""), "{}", &signature[..80]);
            assert!(signature.contains("id=\"compose-editor\"") && signature.contains("class=\"editor-bar\""));
            assert!(signature.contains("class=\"saved\""), "the place where Kaydedildi shows");
        }

        #[tokio::test]
        async fn meeting_hosts_show_their_value_and_hint() {
            // Saving on blur needs a window; the SSR shows only what the box starts with.
            let html = render_with(props_with(None, Arc::new(MemoryCredentialStore::default()), |p| p.meeting_hosts = "zoom.us".into()), Some(Section::Calendar));
            let hosts = card(&html, CardId::MeetingHosts);
            assert!(hosts.contains("id=\"meeting-hosts\"") && hosts.contains("value=\"zoom.us\""), "{hosts}");
            assert!(hosts.contains(&format!("placeholder=\"{}\"", text(S::Settings_MeetingHostsPlaceholder))));
        }

        #[tokio::test]
        async fn agents_are_off_until_turned_on_and_the_command_shows_with_the_switch() {
            // The page is drawn with the demo's preferences, where it is on.
            let with = |on: bool| render_with(props_with(None, Arc::new(MemoryCredentialStore::default()), move |p| p.share_calendar_agents = on), Some(Section::Calendar));
            let html = with(false);
            let agents = card(&html, CardId::Agents);
            assert!(agents.contains(text(S::Settings_LinuxAgents)) && agents.contains("aria-checked=\"false\""), "{agents}");
            assert!(agents.contains(text(S::Settings_LinuxAgentsHint)), "where what they read goes is said before turning it on");
            assert!(!html.contains("claude mcp add"));
            let on = with(true);
            assert!(card(&on, CardId::Agents).contains("aria-checked=\"true\""));
            let command = card(&on, CardId::AgentCommand);
            assert!(command.contains("claude mcp add --scope user postaci -- ") && command.contains(text(S::Common_LinuxCopy)), "{command}");
        }

        #[tokio::test]
        async fn the_panel_is_off_until_turned_on() {
            let with = |on: bool| render_with(props_with(None, Arc::new(MemoryCredentialStore::default()), move |p| p.share_calendar_panel = on), Some(Section::Calendar));
            let html = with(false);
            let panel = card(&html, CardId::Panel);
            assert!(panel.contains(&text(S::Settings_LinuxPanelHint).replace('\'', "&#39;")) && panel.contains("aria-checked=\"false\""), "{panel}");
            assert!(card(&with(true), CardId::Panel).contains("aria-checked=\"true\""));
        }

        #[tokio::test]
        async fn start_at_login_shows_with_a_service_and_not_in_the_demo() {
            // The demo has no service: no card.
            let html = render(Some(Section::Application));
            assert!(!html.contains(text(S::Settings_StartWithWindows)));
            assert!(html.contains(text(S::Settings_MinimizeToTray)));
            struct On;
            impl postaci_core::startup::StartupService for On {
                fn state(&self) -> postaci_core::startup::StartupState {
                    postaci_core::startup::StartupState::Enabled
                }
                fn set(&self, _: bool) -> Result<postaci_core::startup::StartupState, String> {
                    Ok(self.state())
                }
            }
            let p = props(None);
            let settings = Shared(Arc::new(Arc::try_unwrap(p.settings.0).ok().unwrap().with_startup(Arc::new(On))));
            let html = render_with(SettingsPageProps { settings, ..props(None) }, Some(Section::Application));
            let start = card(&html, CardId::StartAtLogin);
            assert!(start.contains(text(S::Settings_StartWithWindows)) && start.contains("aria-checked=\"true\""), "{start}");
        }

        #[tokio::test]
        async fn tray_settings_are_off_without_a_tray() {
            // With a tray (the default): the switches as the preferences say.
            let html = render(Some(Section::Application));
            let to_tray = card(&html, CardId::MinimizeToTray);
            assert!(to_tray.contains("aria-checked=\"true\"") && !to_tray.contains("disabled"), "{to_tray}");
            assert!(!html.contains(&text(S::Settings_LinuxTrayUnavailable).replace('\'', "&#39;")));
            let p = props(None);
            let settings = Shared(Arc::new(Arc::try_unwrap(p.settings.0).ok().unwrap().without_tray()));
            let html = render_with(SettingsPageProps { settings, ..props(None) }, Some(Section::Application));
            for id in [CardId::MinimizeToTray, CardId::MonochromeTrayIcon] {
                let c = card(&html, id);
                assert!(c.contains("aria-checked=\"false\"") && c.contains("disabled"), "{c}");
                assert!(c.contains(&text(S::Settings_LinuxTrayUnavailable).replace('\'', "&#39;")), "{c}");
            }
        }

        #[tokio::test]
        async fn the_shortcut_list_has_every_group() {
            let html = render_open(props(None), Section::Application, &[CardId::Shortcuts]);
            for group in postaci_core::settings_page::shortcut_list::shortcuts() {
                assert!(html.contains(&format!(">{}<", text(group.title))), "{}", text(group.title));
            }
            assert!(html.contains("<kbd class=\"key\">Ctrl</kbd>"));
            assert!(html.contains("id=\"shortcut-0\""), "rows the search can open");
        }

        #[tokio::test]
        async fn the_account_card_shows_address_and_description() {
            let p = props(None);
            let (email, description) = (p.settings.account_email(), p.settings.account_description());
            let html = render_with(p, Some(Section::Account));
            let account = card(&html, CardId::Account);
            assert!(account.contains(&format!(">{email}<")) && account.contains(&format!(">{description}<")), "{account}");
            assert!(account.contains(text(S::Settings_SignOut)) && account.contains("class=\"av\""));
            assert!(card(&html, CardId::Server).contains(&format!("aria-label=\"{}\"", text(S::Person_CopyAddress))));
        }

        #[tokio::test]
        async fn delete_password_shows_only_when_saved() {
            let forget = format!("aria-label=\"{}\"", text(S::Settings_ForgetPassword));
            let html = render(Some(Section::Account));
            assert!(!card(&html, CardId::Password).contains(&forget));
            let p = props(None);
            let user = p.settings.session().account.effective_user_name();
            let saved = Arc::new(MemoryCredentialStore::default());
            saved.save_password(&user, &SecretString::from("parola")).unwrap();
            let html = render_with(props_with(None, saved, |_| {}), Some(Section::Account));
            let password = card(&html, CardId::Password);
            assert!(password.contains(&forget) && password.contains(&format!(">{}<", text(S::Common_Delete))), "{password}");
        }

        #[tokio::test]
        async fn about_shows_the_version() {
            let html = render(Some(Section::About));
            let about = card(&html, CardId::About);
            assert!(about.contains(postaci_core::app_info::NAME) && about.contains(postaci_core::app_info::VERSION), "{about}");
            assert!(card(&html, CardId::OpenDiagnostics).starts_with("<button id=\"card-OpenDiagnostics\" class=\"scard click\""));
        }

        #[tokio::test]
        async fn auto_replies_follow_the_windows_order() {
            let html = render(Some(Section::AutoReplies));
            let mut at = 0;
            for part in [
                text(S::Settings_SendAutoReplies),
                text(S::Settings_OnlyDuringRange),
                text(S::Settings_GroupInternal),
                text(S::Settings_InternalReply),
                text(S::Settings_GroupExternal),
                text(S::Settings_ReplyExternal),
                text(S::Settings_SaveAutoReplies),
            ] {
                at += html[at..].find(part).unwrap_or_else(|| panic!("{part} after {at}"));
            }
            let placeholder = text(S::Settings_InternalReplyPlaceholder).replace('\'', "&#39;");
            assert!(card(&html, CardId::InternalReply).contains(&format!("placeholder=\"{placeholder}\"")));
            assert!(card(&html, CardId::SendAutoReplies).contains("role=\"switch\""));
        }

        #[tokio::test]
        async fn the_range_opens_with_its_switch() {
            let p = props(None);
            let html = render_with(p.clone(), Some(Section::AutoReplies));
            assert!(!html.contains("id=\"card-AutoReplyRange\""), "closed while off");
            assert!(card(&html, CardId::OnlyDuringRange).contains("aria-expanded=\"false\""));
            p.auto_reply.edit(|f| {
                f.is_scheduled = true;
                f.reply_to_external = true;
            });
            let html = render_with(p, Some(Section::AutoReplies));
            let range = card(&html, CardId::AutoReplyRange);
            assert!(range.contains(text(S::Common_Start)) && range.contains(text(S::Common_End)), "{range}");
            assert_eq!(range.matches("class=\"timeselect\"").count(), 2);
            let external = card(&html, CardId::ExternalReply);
            assert!(external.contains(text(S::Settings_ExternalContactsOnly)) && external.contains(text(S::Settings_CopyInternalReply)));
            assert!(external.contains(&format!("aria-label=\"{}\"", text(S::Settings_ExternalReply))));
        }

        fn save_button(html: &str) -> String {
            let at = html.find(&format!(">{}<", text(S::Settings_SaveAutoReplies))).expect("save");
            let start = html[..at].rfind("<button").unwrap();
            html[start..at].to_owned()
        }

        #[tokio::test]
        async fn save_is_off_without_a_change() {
            let p = props(None);
            p.auto_reply.load().await;
            let html = render_with(p, Some(Section::AutoReplies));
            assert!(save_button(&html).contains("disabled"), "{}", save_button(&html));
            assert!(!html.contains(text(S::AutoReply_Unsaved)));
        }

        #[tokio::test]
        async fn unsaved_changes_say_so() {
            let p = props(None);
            p.auto_reply.load().await;
            p.auto_reply.edit(|f| f.internal_message = "Yıllık izindeyim.".into());
            let html = render_with(p, Some(Section::AutoReplies));
            assert!(!save_button(&html).contains("disabled"));
            assert!(html.contains(text(S::AutoReply_Unsaved)));
            assert!(card(&html, CardId::InternalReply).contains("Yıllık izindeyim."));
        }

        #[tokio::test]
        async fn appearance_has_the_linux_cards_after_the_color_set() {
            let html = render(Some(Section::Appearance));
            let at = |id: CardId| html.find(&format!("id=\"card-{id:?}\"")).unwrap_or_else(|| panic!("{id:?}"));
            assert!(at(CardId::Theme) < at(CardId::ColorSet));
            assert!(at(CardId::ColorSet) < at(CardId::TransparentPanels));
            assert!(at(CardId::TransparentPanels) < at(CardId::TitleBar));
            assert!(at(CardId::TitleBar) < at(CardId::DarkBodies));
            // The set's button has the arrow of the other boxes and none of its own beside it.
            let button = &html[html.find("id=\"color-set-button\"").expect("the button")..];
            assert!(!button[..button.find("</button>").unwrap()].contains("<svg"), "a second arrow");
            assert!(card(&html, CardId::TransparentPanels).contains("aria-checked=\"true\""), "on by default");
            assert!(card(&html, CardId::TitleBar).contains(&text(S::Settings_LinuxTitleBarOwn).replace('\'', "&#39;")));
        }

        #[tokio::test]
        async fn the_title_bar_restart_bar_shows_after_a_change() {
            let p = props(None);
            assert!(!render_with(p.clone(), Some(Section::Appearance)).contains(text(S::Settings_LinuxTitleBarRestartNeeded)));
            p.settings.set_title_bar_index(1);
            let html = render_with(p, Some(Section::Appearance));
            let bar = &html[html.find(text(S::Settings_LinuxTitleBarRestartNeeded)).expect("the bar")..];
            let bar = &bar[..bar.find("id=\"card-").expect("a card after the bar")];
            assert!(bar.contains(text(S::Settings_RestartNow)), "the button is in the bar: {bar}");
            assert!(html.find(text(S::Settings_LinuxTitleBarRestartNeeded)).unwrap() < html.find("id=\"card-DarkBodies\"").unwrap(), "under its card");
        }

        #[tokio::test]
        async fn the_language_restart_bar_shows_after_a_change() {
            let p = props(None);
            assert!(!render_with(p.clone(), Some(Section::Appearance)).contains(text(S::Settings_LanguageRestartNeeded)));
            let other = if p.settings.language_index() == 2 { 1 } else { 2 };
            p.settings.set_language_index(other);
            assert!(render_with(p, Some(Section::Appearance)).contains(text(S::Settings_LanguageRestartNeeded)));
        }

        #[tokio::test]
        async fn fonts_show_their_summaries() {
            let p = props_with(None, Arc::new(MemoryCredentialStore::default()), |p| {
                p.reading_font_family = "Noto Serif".into();
                p.reading_zoom = 125;
            });
            let (interface, reading, compose) = (p.settings.interface_summary(), p.settings.reading_summary(), p.settings.compose_summary());
            let html = render_with(p, Some(Section::Fonts));
            assert!(reading.contains("Noto Serif"), "{reading}");
            for (id, summary) in [(CardId::Interface, interface), (CardId::Reading, reading), (CardId::Compose, compose)] {
                assert!(card(&html, id).contains(&format!("class=\"sum\">{summary}<")), "{id:?}: {summary}");
            }
        }

        #[tokio::test]
        async fn the_interface_sample_takes_the_chosen_font() {
            let p = props_with(None, Arc::new(MemoryCredentialStore::default()), |p| {
                p.ui_font_family = "Noto Sans".into();
                p.compose_font_size = 14;
            });
            let html = render_open(p, Section::Fonts, &[CardId::Interface, CardId::Reading, CardId::Compose]);
            let sample = card(&html, CardId::InterfaceSample);
            assert!(sample.contains("Noto Sans") && sample.contains("font-size:14px"), "{sample}");
            assert!(sample.contains(text(S::Settings_SampleSender)) && sample.contains(text(S::Settings_SampleSubject)) && sample.contains("14:30"));
            assert!(card(&html, CardId::ReadingSample).contains(text(S::Settings_ReadingSample)));
            let compose = card(&html, CardId::ComposeSample);
            assert!(compose.contains(text(S::Settings_ComposeSample)) && compose.contains("font-size:18.7px"), "{compose}");
        }

        #[tokio::test]
        async fn the_search_box_and_the_panes() {
            let html = render(None);
            assert!(html.contains("id=\"settings-search\""));
            assert!(html.contains("data-pane=\"sections\"") && html.contains("data-pane=\"settings\""));
        }
    }

    /// The color set's panel and picker (Aşama 6, Task 14).
    mod color_set_panel {
        use super::settings_page::{props, render_open};
        use crate::pages::Shared;
        use crate::settings::color_set::{parse_hex, ColorPicker, ColorSetBox, ColorSetBoxProps, PickerState};
        use dioxus::prelude::*;
        use postaci_core::settings_page::layout::{CardId, Section};
        use postaci_core::strings::{text, S};
        use postaci_core::theme::editor::ColorSetEditor;
        use postaci_core::theme::library::ColorSetLibrary;
        use postaci_core::theme::{builtin, KEYS, KEY_GROUPS};
        use std::sync::Arc;

        fn editor_in(dir: &str) -> Shared<ColorSetEditor> {
            let p = props(None);
            let folder = std::env::temp_dir().join(format!("postaci-color-panel-{dir}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&folder);
            std::fs::create_dir_all(&folder).unwrap();
            Shared(Arc::new(ColorSetEditor::new(ColorSetLibrary::new(Some(folder)), p.settings.preferences().clone())))
        }

        #[tokio::test]
        async fn the_set_list_shows_dots_and_names() {
            let colors = editor_in("list");
            let mut dom = VirtualDom::new_with_props(ColorSetBox, ColorSetBoxProps { colors, dark: false, initially_open: true });
            dom.rebuild_in_place();
            let html = dioxus_ssr::render(&dom);
            assert!(html.contains("role=\"listbox\""));
            let options = html.matches("role=\"option\"").count();
            assert_eq!(options, builtin().len());
            for set in builtin() {
                assert!(html.contains(&format!(">{}<", set.name)), "{}", set.name);
            }
            // Four dots a set, and four beside the chosen one on the button.
            assert_eq!(html.matches("class=\"dot\"").count(), 4 * (builtin().len() + 1));
            let first = &builtin()[0];
            assert!(html.contains(&format!("background:{}", first.values(false)["statusBusy"])));
            assert!(html.contains("aria-selected=\"true\""));
        }

        #[tokio::test]
        async fn rows_come_in_five_groups_with_light_and_dark() {
            let html = render_open(props(None), Section::Appearance, &[CardId::ColorSet]);
            for (title, _) in KEY_GROUPS {
                assert!(html.contains(&format!(">{}<", text(title))), "{}", text(title));
            }
            for key in KEYS {
                let label = postaci_core::theme::editor::label(key).replace('\'', "&#39;");
                assert!(html.contains(&format!("aria-label=\"{label}, {}\"", text(S::Settings_ColorSetLight))), "{key}");
                assert!(html.contains(&format!("aria-label=\"{label}, {}\"", text(S::Settings_ColorSetDark))), "{key}");
            }
            assert_eq!(html.matches("class=\"swatch-btn\"").count(), 2 * KEYS.len());
            assert!(html.contains(text(S::Settings_ColorSetImport)) && html.contains(text(S::Settings_ColorSetExport)));
            assert!(html.contains("--sample-accent:"), "the sample strip");
            assert!(html.contains(text(S::Settings_LinuxColorSamplePanel)));
        }

        fn picker(colors: Shared<ColorSetEditor>, key: &'static str) -> String {
            #[component]
            fn Host(colors: Shared<ColorSetEditor>, color_key: &'static str) -> Element {
                let preview = use_signal(|| None);
                rsx! { ColorPicker { colors, color_key, dark: false, preview, on_close: |_| {} } }
            }
            let mut dom = VirtualDom::new_with_props(Host, HostProps { colors, color_key: key });
            dom.rebuild_in_place();
            dioxus_ssr::render(&dom)
        }

        #[tokio::test]
        async fn the_opacity_slider_is_only_for_linux_keys() {
            let colors = editor_in("opacity");
            let accent = picker(colors.clone(), "accent");
            assert!(!accent.contains("type=\"range\""));
            assert!(accent.contains("type=\"color\"") && accent.contains(text(S::Settings_ColorUseWindowsAccent)));
            assert!(accent.contains(&format!("{} · {}", text(S::Settings_ColorAccent), text(S::Settings_ColorSetLight))));
            let panel = picker(colors, "panel");
            assert!(panel.contains("type=\"range\"") && panel.contains(text(S::Settings_LinuxColorOpacity)));
            assert!(!panel.contains(text(S::Settings_ColorUseWindowsAccent)));
        }

        #[tokio::test]
        async fn delete_shows_only_for_a_users_set() {
            let delete = format!(">{}<", text(S::Settings_ColorSetDelete));
            let p = props(None);
            let colors = editor_in("delete");
            let html = render_open(crate::settings::SettingsPageProps { colors: colors.clone(), ..p.clone() }, Section::Appearance, &[CardId::ColorSet]);
            assert!(!html.contains(&delete), "Buzul is built in");
            colors.set_color("statusBusy", false, Some("#123456"));
            assert!(!colors.selected().is_built_in());
            let html = render_open(crate::settings::SettingsPageProps { colors, ..p }, Section::Appearance, &[CardId::ColorSet]);
            assert!(html.contains(&delete), "the copy is the user's");
        }

        #[test]
        fn the_pickers_first_color_changes_nothing() {
            let mut state = PickerState::new(Some("#112233".into()));
            assert!(!state.preview(Some("#112233".into())), "the color it opened with");
            assert_eq!(state.take(), None, "nothing to apply");
            let mut unset = PickerState::new(None);
            assert!(!unset.preview(None));
            assert_eq!(unset.take(), None, "an unset accent stays unset");
            assert!(state.preview(Some("#445566".into())));
            assert_eq!(state.take(), Some(Some("#445566".into())));
            assert!(state.preview(Some("#112233".into())), "back to the first color, after a change, is a change");
            assert!(state.preview(None));
            assert_eq!(state.take(), Some(None));
        }

        #[test]
        fn an_invalid_hex_is_not_applied() {
            assert_eq!(parse_hex("#12345", false), None);
            assert_eq!(parse_hex("#GG0000", false), None);
            assert_eq!(parse_hex("#11223344", false), None, "no transparency for the shared keys");
            assert_eq!(parse_hex(" #a1b2c3 ", false).as_deref(), Some("#A1B2C3"));
            assert_eq!(parse_hex("a1b2c3", false).as_deref(), Some("#A1B2C3"));
            assert_eq!(parse_hex("#11223380", true).as_deref(), Some("#11223380"));
            assert_eq!(parse_hex("#112233FF", true).as_deref(), Some("#112233"), "fully opaque is written without alpha");
        }
    }
}
