//! The agenda card (C# `CalendarPage`'s middle column): the range shown with the loading ring, the toolbar (Today,
//! ‹ ›, Day · Week · Month, Refresh), the error, the week, day or month itself, Undo after a delete and the count.

use crate::bind::use_model;
use crate::icons::Icon;
use super::grid::WeekGrid;
use super::list::AgendaList;
use crate::pages::Shared;
use dioxus::prelude::*;
use postaci_core::calendar::month::{first_day_of_week, CalendarRange};
use postaci_core::calendar::view_model::CalendarViewModel;
use postaci_core::strings::{text, S};

#[component]
pub fn AgendaCard(calendar: Shared<CalendarViewModel>) -> Element {
    let state = use_model(calendar.state());
    // Where the grid body is scrolled: none until the page first shows it, which opens it at the morning (C#
    // `_scrolledToMorning`); kept while the month list stands in its place, as C#'s grid keeps its own.
    let scroll = use_signal(|| None::<f64>);
    let range_text = state.range_text(first_day_of_week());
    let go = |f: fn(CalendarViewModel) -> std::pin::Pin<Box<dyn std::future::Future<Output = ()>>>| {
        let c = calendar.0.as_ref().clone();
        move |_| {
            spawn(f(c.clone()));
        }
    };
    let ranges = [(CalendarRange::Day, S::Calendar_Day), (CalendarRange::Week, S::Calendar_Week), (CalendarRange::Month, S::Calendar_Month)];
    let (dismiss, undo, dismiss_undo) = (calendar.clone(), calendar.clone(), calendar.clone());
    rsx! {
        section { class: "pane agenda", "data-pane": "agenda", "aria-label": text(S::Calendar_AgendaPane),
            div { class: "ag-top",
                div { class: "ag-head",
                    h2 { "{range_text}" }
                    if state.is_loading { span { class: "spinner", role: "progressbar" } }
                }
                div { class: "ag-tools",
                    button { class: "btn", onclick: go(|c| Box::pin(async move { c.go_to_today().await })), {text(S::Calendar_Today)} }
                    button { class: "icon-btn", title: text(S::Calendar_Previous), "aria-label": text(S::Calendar_Previous),
                        onclick: go(|c| Box::pin(async move { c.previous().await })), Icon { name: "chevron-left", size: 16 } }
                    button { class: "icon-btn step-gap", title: text(S::Calendar_Next), "aria-label": text(S::Calendar_Next),
                        onclick: go(|c| Box::pin(async move { c.next().await })), Icon { name: "chevron-right", size: 16 } }
                    div { class: "seg", role: "radiogroup",
                        for (range, key) in ranges {
                            {
                                let pick = calendar.clone();
                                rsx! {
                                    button { role: "radio", "aria-checked": "{state.range == range}",
                                        onclick: move |_| { let c = pick.clone(); spawn(async move { c.set_range(range).await }); },
                                        {text(key)} }
                                }
                            }
                        }
                    }
                    button { class: "icon-btn", title: text(S::Common_RefreshF5), "aria-label": text(S::Common_RefreshF5),
                        onclick: go(|c| Box::pin(async move { c.refresh().await })), Icon { name: "refresh-cw", size: 15 } }
                }
            }
            if let Some(error) = &state.error_message {
                div { class: "bar error ag-error", role: "alert",
                    Icon { name: "triangle-alert", size: 16 }
                    span { class: "grow", "{error}" }
                    button { class: "icon-btn", title: text(S::Common_Close), "aria-label": text(S::Common_Close),
                        onclick: move |_| dismiss.dismiss_error(), Icon { name: "x", size: 14 } }
                }
            }
            div { class: "agenda-body",
                if state.is_grid_mode() {
                    WeekGrid { calendar: calendar.clone(), state: state.clone(), scroll }
                } else {
                    AgendaList { calendar: calendar.clone(), state: state.clone() }
                }
            }
            if let Some(offer) = &state.undo {
                div { class: "undo", role: "status", "aria-live": "polite",
                    span { class: "undo-ok", Icon { name: "check", size: 14 } }
                    span { class: "grow", "{offer.text}" }
                    button { onclick: move |_| { let c = undo.clone(); spawn(async move { c.undo().await }); }, {text(S::Mail_Undo)} }
                    button { class: "undo-x", title: text(S::Common_Close), "aria-label": text(S::Common_Close),
                        onclick: move |_| dismiss_undo.dismiss_undo(), Icon { name: "x", size: 12 } }
                }
            }
            if !state.status_text.is_empty() {
                div { class: "status", role: "status", "{state.status_text}" }
            }
        }
    }
}
