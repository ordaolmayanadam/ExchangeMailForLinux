//! The calendar page (C# `CalendarPage.xaml`): the small month on the left, the agenda in the middle and the selected
//! event's details on the right, with splitters whose widths are kept; the page's keys; the questions asked before a
//! meeting is cancelled and before a recurring event is deleted.

pub mod agenda;
pub mod grid;
pub mod list;
pub mod month;

use crate::bind::use_model;
use crate::icons::Icon;
use crate::mail::columns::{self, Column};
use crate::mail::{Asker, ConfirmDialog, Splitter};
use crate::pages::Shared;
use crate::shortcuts::{self, CalendarCommand, Focus, KeyPress};
use agenda::AgendaCard;
use dioxus::prelude::*;
use month::MiniMonth;
use postaci_core::calendar::view_model::{CalendarViewModel, RecurrenceScope};
use postaci_core::mail::main::Confirmation;
use postaci_core::strings::{text, S};
use tokio::sync::{mpsc, oneshot};

/// The left column: the small month (316 px, 264–480).
pub const SIDEBAR: Column = Column { default: 316.0, min: 264.0, max: 480.0 };
/// The details (400 px, 280–900).
pub const DETAIL: Column = Column { default: 400.0, min: 280.0, max: 900.0 };

type ScopeQuestion = ((String, String), oneshot::Sender<Option<RecurrenceScope>>);

/// Asks in the page's dialog whether a change is for this occurrence or the whole series (C# `Dialogs.AskScopeAsync`).
#[derive(Clone)]
pub struct Scoper(mpsc::UnboundedSender<ScopeQuestion>);

impl Scoper {
    /// The occurrence, the series, or none (cancelled, or the page is gone).
    pub async fn ask(&self, title: String, question: String) -> Option<RecurrenceScope> {
        let (answer, answered) = oneshot::channel();
        if self.0.send(((title, question), answer)).is_err() {
            return None;
        }
        answered.await.ok().flatten()
    }
}

/// A splitter being dragged: which column, and where the drag started.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Drag {
    sidebar: bool,
    start_x: f64,
    start_w: f64,
}

#[component]
pub fn CalendarPage(calendar: Shared<CalendarViewModel>) -> Element {
    let state = use_model(calendar.state());
    let prefs = use_model(&calendar.session().preferences);
    let mut focus = use_signal(|| Focus::Other);

    // The questions: before cancelling a meeting (yes/no), and this occurrence or the series.
    let mut question = use_signal(|| Option::<(Confirmation, oneshot::Sender<bool>)>::None);
    let mut scope_question = use_signal(|| Option::<ScopeQuestion>::None);
    use_hook(|| {
        let (tx, mut rx) = mpsc::unbounded_channel();
        spawn(async move {
            while let Some(q) = rx.recv().await {
                question.set(Some(q));
            }
        });
        let asker = Asker::new(tx);
        calendar.set_confirm(std::sync::Arc::new(move |c| {
            let ask = asker.clone();
            Box::pin(async move { ask.ask(c).await })
        }));
        let (tx, mut rx) = mpsc::unbounded_channel::<ScopeQuestion>();
        spawn(async move {
            while let Some(q) = rx.recv().await {
                scope_question.set(Some(q));
            }
        });
        let scoper = Scoper(tx);
        calendar.set_ask_scope(std::sync::Arc::new(move |title, question| {
            let ask = scoper.clone();
            Box::pin(async move { ask.ask(title, question).await })
        }));
        let opened = calendar.clone();
        spawn(async move { opened.initialize().await });
    });

    let mut sidebar_w = use_signal(|| SIDEBAR.restored(prefs.calendar_sidebar_width));
    let mut detail_w = use_signal(|| DETAIL.restored(prefs.calendar_detail_pane_width));
    let mut drag = use_signal(|| Option::<Drag>::None);
    let save_width = {
        let calendar = calendar.clone();
        move |sidebar: bool, w: f64| {
            calendar.session().preferences.update(|p| {
                if sidebar {
                    p.calendar_sidebar_width = SIDEBAR.to_saved(w);
                } else {
                    p.calendar_detail_pane_width = DETAIL.to_saved(w);
                }
            });
        }
    };
    let save_drag = save_width.clone();
    let save_detail = save_width.clone();

    let on_key = {
        let calendar = calendar.clone();
        move |e: KeyboardEvent| {
            let key = e.key().to_string();
            let m = e.modifiers();
            let press = KeyPress { key: &key, ctrl: m.ctrl(), shift: m.shift(), alt: m.alt() };
            let Some(command) = shortcuts::calendar(press, *focus.peek()) else { return };
            let c = calendar.0.as_ref().clone();
            match command {
                CalendarCommand::Refresh => {
                    spawn(async move { c.refresh().await });
                }
                CalendarCommand::CloseDetail if c.state().read(|s| s.selected.is_some()) => c.close_detail(),
                CalendarCommand::Undo if c.state().read(|s| s.undo.is_some()) => {
                    spawn(async move { c.undo().await });
                }
                _ => return,
            }
            e.prevent_default();
            e.stop_propagation();
        }
    };
    let shows_detail = state.selected.is_some();
    let columns_style = if shows_detail {
        format!("grid-template-columns:{}px var(--gap) minmax(360px,1fr) var(--gap) {}px", sidebar_w(), detail_w())
    } else {
        format!("grid-template-columns:{}px var(--gap) minmax(360px,1fr)", sidebar_w())
    };
    rsx! {
        div { class: "calendar-page", style: "{columns_style}", onkeydown: on_key,
            onfocusin: move |_| {
                // The keys that differ while typing (Ctrl+Z) ask where the focus is.
                spawn(async move {
                    let mut eval = document::eval("const a = document.activeElement; dioxus.send(!!a && (a.tagName === 'INPUT' || a.tagName === 'TEXTAREA' || a.isContentEditable));");
                    if let Ok(typing) = eval.recv::<bool>().await {
                        focus.set(if typing { Focus::Text } else { Focus::Other });
                    }
                });
            },
            aside { class: "cal-side", "data-pane": "month", "aria-label": text(S::Calendar_MonthPane),
                // As on Windows: there, but the event dialog comes with its stage (4b).
                button { class: "btn accent new-event", disabled: true, Icon { name: "plus", size: 16 } {text(S::Calendar_NewEvent)} }
                MiniMonth { calendar: calendar.clone() }
            }
            Splitter { column: SIDEBAR, width: sidebar_w, label: text(S::Calendar_MonthPane),
                on_start: move |x| drag.set(Some(Drag { sidebar: true, start_x: x, start_w: *sidebar_w.peek() })),
                on_saved: move |w| save_width(true, w) }
            AgendaCard { calendar: calendar.clone() }
            if shows_detail {
                Splitter { column: DETAIL, width: detail_w, label: text(S::Calendar_DetailPane),
                    on_start: move |x| drag.set(Some(Drag { sidebar: false, start_x: x, start_w: *detail_w.peek() })),
                    on_saved: move |w| save_detail(false, w) }
                section { class: "pane cal-detail", "data-pane": "detail", "aria-label": text(S::Calendar_DetailPane) }
            }
            if let Some(d) = drag() {
                div { class: "drag-cover",
                    onmousemove: move |e: MouseEvent| {
                        let dx = e.client_coordinates().x - d.start_x;
                        // The details' splitter is on their left: dragging left widens them.
                        if d.sidebar {
                            sidebar_w.set(columns::clamp_width(d.start_w + dx, SIDEBAR.min, SIDEBAR.max));
                        } else {
                            detail_w.set(columns::clamp_width(d.start_w - dx, DETAIL.min, DETAIL.max));
                        }
                    },
                    onmouseup: move |_| {
                        drag.set(None);
                        let w = if d.sidebar { *sidebar_w.peek() } else { *detail_w.peek() };
                        save_drag(d.sidebar, w);
                    },
                }
            }
            if let Some((q, _)) = &*question.read() {
                ConfirmDialog { question: q.clone(), on_answer: move |yes: bool| {
                    if let Some((_, answer)) = question.write().take() {
                        let _ = answer.send(yes);
                    }
                } }
            }
            if let Some(((title, asked), _)) = &*scope_question.read() {
                ScopeDialog { title: title.clone(), question: asked.clone(), on_answer: move |scope: Option<RecurrenceScope>| {
                    if let Some((_, answer)) = scope_question.write().take() {
                        let _ = answer.send(scope);
                    }
                } }
            }
        }
    }
}

/// "Yalnızca bu mu, tüm seri mi?" (C# `Dialogs.AskScopeAsync`): this occurrence (the default), the whole series, or
/// Cancel; Esc and a click outside cancel.
#[component]
fn ScopeDialog(title: String, question: String, on_answer: EventHandler<Option<RecurrenceScope>>) -> Element {
    rsx! {
        div { class: "scrim", onclick: move |_| on_answer.call(None),
            div { class: "dialog", role: "dialog", "aria-modal": "true", "aria-labelledby": "scope-title", "aria-describedby": "scope-text",
                onclick: move |e: MouseEvent| e.stop_propagation(),
                onkeydown: move |e: KeyboardEvent| {
                    e.stop_propagation();
                    if e.key() == Key::Escape {
                        on_answer.call(None);
                    }
                },
                h2 { id: "scope-title", "{title}" }
                p { id: "scope-text", "{question}" }
                div { class: "dialog-buttons",
                    button { class: "btn accent", onmounted: move |e| async move { let _ = e.set_focus(true).await; },
                        onclick: move |_| on_answer.call(Some(RecurrenceScope::Occurrence)), {text(S::Calendar_ThisOccurrence)} }
                    button { class: "btn", onclick: move |_| on_answer.call(Some(RecurrenceScope::Series)), {text(S::Calendar_WholeSeries)} }
                    button { class: "btn", onclick: move |_| on_answer.call(None), {text(S::Common_Cancel)} }
                }
            }
        }
    }
}
