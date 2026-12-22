//! The event dialog (C# `AppointmentDialog`): a new event or meeting, or an event, meeting or series being changed.
//! The fields in Outlook's order and groups: what and who; when (all day, start and end, availability); where and
//! repeating; reminder, free/busy and description. The form scrolls inside the dialog; the title and buttons stay.

use super::availability::AvailabilityView;
use super::fields::{DateBox, TimeSelect};
use super::grid::status_class;
use crate::bind::use_model;
use crate::compose::recipient_box::{source_of, RecipientBox};
use crate::contacts::card::use_card_host;
use crate::pages::Shared;
use chrono::{NaiveDate, NaiveDateTime, NaiveTime};
use dioxus::prelude::*;
use postaci_core::calendar::availability::{self, AvailabilityRow};
use postaci_core::calendar::entry::CalendarDetail;
use postaci_core::compose::recipients::RecipientField;
use postaci_core::format::recipients::parse;
use postaci_core::calendar::form::{suggested_start, AppointmentForm, SHOW_AS};
use postaci_core::calendar::format::StatusKind;
use postaci_core::calendar::view_model::{CalendarState, CalendarViewModel};
use postaci_core::strings::{fmt, text, S};
use postaci_ews::model::{FreeBusyStatus, MailboxAddress};
use std::collections::HashMap;
use std::time::Duration;

/// What the dialog opens on.
#[derive(Debug, Clone, PartialEq)]
pub enum EditorRequest {
    /// A new event, suggested to start here (rounded up to the half hour); from a person card ("Toplantı ayarla")
    /// with that person invited ("Ad <adres>; ").
    New { start: NaiveDateTime, attendees: Option<String> },
    Edit(Box<CalendarDetail>),
}

impl EditorRequest {
    /// What the dialog is for: the new event's start or the edited event's id.
    pub fn key(&self) -> String {
        match self {
            EditorRequest::New { start, attendees } => format!("new-{start}-{}", attendees.as_deref().unwrap_or_default()),
            EditorRequest::Edit(detail) => format!("edit-{}", detail.event().item_id.id),
        }
    }
}

/// The calendar page's dialog: setting it opens the dialog on that request.
#[derive(Clone, Copy)]
pub struct Editor(pub Signal<Option<EditorRequest>>);

impl Editor {
    /// Opens the dialog on the request; one already open stays as it is (a late edit, its details slow to come, does
    /// not turn an open dialog into another event's).
    pub fn open(mut self, request: EditorRequest) {
        if self.0.peek().is_some() {
            return;
        }
        self.0.set(Some(request));
    }

    /// "Yeni etkinlik" and Ctrl+N: now on the agenda's day when it is today, else 09:00 that day.
    pub fn open_new(self, calendar: &CalendarViewModel) {
        let now = calendar.session().clock.now().naive_local();
        let anchor = calendar.state().read(|s| s.anchor);
        self.open(EditorRequest::New { start: suggested_start(anchor, now), attendees: None });
    }

    /// Edit on the details: the event, or for a recurring one this occurrence or the series, as asked.
    pub async fn edit_selected(self, calendar: CalendarViewModel) {
        if let Some(detail) = calendar.begin_edit().await {
            self.open(EditorRequest::Edit(Box::new(detail)));
        }
    }

    /// A double click on a block (C# `EditWhenLoadedAsync`): selects it and opens the editor once its details are in,
    /// waiting at most 5 seconds; another selection meanwhile gives up, and an event that can't be changed stays
    /// selected only.
    pub async fn edit_when_loaded(self, calendar: CalendarViewModel, id: String) {
        // The 5 seconds count from the double click: a slow selection gives up too.
        let started = tokio::time::Instant::now();
        if tokio::time::timeout(Duration::from_secs(5), calendar.select(Some(&id))).await.is_err() {
            return;
        }
        let loaded = |s: &CalendarState| s.selected.as_deref() != Some(id.as_str()) || (!s.is_loading_detail && s.detail.as_ref().is_some_and(|d| d.event().item_id.id == id));
        let mut changes = calendar.state().subscribe();
        let wait = async {
            while !calendar.state().read(loaded) {
                if changes.changed().await.is_err() {
                    break;
                }
            }
        };
        if tokio::time::timeout(Duration::from_secs(5).saturating_sub(started.elapsed()), wait).await.is_err() {
            return;
        }
        let ready = calendar.state().read(|s| s.selected.as_deref() == Some(id.as_str()) && s.detail.as_ref().is_some_and(|d| d.event().item_id.id == id));
        if ready {
            self.edit_selected(calendar).await;
        }
    }
}

/// The shell's editor: the calendar's grid and details open it, and so does a person card on any page.
pub fn use_editor() -> Option<Editor> {
    try_use_context::<Editor>()
}

/// The event dialog over whatever page is shown, while the shell's [`Editor`] has a request.
#[component]
pub fn EditorLayer(calendar: Shared<CalendarViewModel>) -> Element {
    let Some(editor) = use_editor() else { return rsx! {} };
    let Some(request) = editor.0() else { return rsx! {} };
    rsx! {
        // Keyed by its request: the form is made from the request it was opened on, never another's.
        AppointmentDialog { key: "{request.key()}", calendar, request, on_close: move |_| editor.0.clone().set(None) }
    }
}

/// The availability under the times: none shown until asked for.
#[derive(Debug, Clone, Default)]
struct Availability {
    /// Each read counts up; an older read arriving late is dropped.
    generation: u64,
    loading: bool,
    /// The day and attendees the latest read is for.
    asked: Option<(NaiveDate, String)>,
    /// The day the rows are for.
    day: Option<NaiveDate>,
    rows: Option<Vec<AvailabilityRow>>,
    /// "{day} · 07:00–20:00" once read, or why it could not be.
    hint: Option<String>,
    /// The latest read failed: the rows are an earlier one's.
    stale: bool,
}

/// The free/busy choice's name (C# `ShowAsChoice`).
fn show_as_text(status: FreeBusyStatus) -> &'static str {
    text(match status {
        FreeBusyStatus::Free => S::FreeBusy_Free,
        FreeBusyStatus::Tentative => S::Response_Tentative,
        FreeBusyStatus::OOF => S::FreeBusy_Away,
        _ => S::FreeBusy_Busy,
    })
}

const REMINDER_TEXTS: [S; 6] = [
    S::Appointment_ReminderNone,
    S::Appointment_Reminder5,
    S::Appointment_Reminder15,
    S::Appointment_Reminder30,
    S::Appointment_Reminder60,
    S::Appointment_Reminder1440,
];

/// Keeps Tab inside the dialog: focusing the edge before the first field goes to the last, and the other way round.
const TAB_WRAP: &str = "const d = document.getElementById('appt'); if (d) { const f = [...d.querySelectorAll('input,select,textarea,button')].filter(e => !e.disabled && e.tabIndex >= 0 && e.offsetParent !== null); const t = f[__AT__]; if (t) t.focus(); }";

fn wrap_focus(last: bool) {
    document::eval(&TAB_WRAP.replace("__AT__", if last { "f.length - 1" } else { "0" }));
}

/// `show_availability` and `error` open it as it would look after "Uygunluğu göster" or a failed save (the preview's
/// looks); the app opens it plain.
#[component]
pub fn AppointmentDialog(
    calendar: Shared<CalendarViewModel>,
    request: EditorRequest,
    on_close: EventHandler<()>,
    #[props(default)] show_availability: bool,
    #[props(default)] error: Option<String>,
) -> Element {
    let state = use_model(calendar.state());
    let zone = calendar.session().clock.now().timezone();
    let mut form = use_signal(|| {
        let mut f = match &request {
            EditorRequest::New { start, attendees } => AppointmentForm::new(*start, attendees.as_deref()),
            EditorRequest::Edit(detail) => AppointmentForm::for_edit(detail, zone),
        };
        f.error = error.clone();
        f
    });
    let source = use_hook(|| source_of(calendar.0.as_ref().clone()));
    // An attendee's name opens the card, without its buttons (C# `AppointmentDialog`).
    let on_pill_open = use_card_host().map(|host| EventHandler::new(move |(person, anchor): (MailboxAddress, String)| host.open(person, anchor, false)));
    // Its own save under way: the dialog stays until it is over (closing would drop the write half-sent).
    let mut in_flight = use_signal(|| false);
    let mut saving = {
        let calendar = calendar.clone();
        let request = request.clone();
        move || {
            if *in_flight.peek() {
                return;
            }
            form.write().error = None;
            let f = form.peek().clone();
            let built = match f.build(zone) {
                Ok(built) => built,
                Err(error) => {
                    form.write().error = Some(error);
                    return;
                }
            };
            let c = calendar.0.as_ref().clone();
            let request = request.clone();
            in_flight.set(true);
            spawn(async move {
                let saved = match &request {
                    EditorRequest::New { .. } => c.create(built).await,
                    EditorRequest::Edit(original) => {
                        let times = f.times_changed(&built);
                        c.update(original, built, f.body_changed(), f.attendees_changed(), times).await
                    }
                };
                in_flight.set(false);
                match saved {
                    Ok(()) => on_close.call(()),
                    // Its own error, also on the page behind; said here, where the work is (not one the page had).
                    Err(Some(error)) => form.write().error = Some(error),
                    Err(None) => {}
                }
            });
        }
    };
    let mut save_key = saving.clone();

    // The availability: read for the start day and the attendees; once shown it follows the form.
    let mut av = use_signal(Availability::default);
    let load_availability = {
        let calendar = calendar.0.as_ref().clone();
        move |into_view: bool| {
            let f = form.peek().clone();
            let Some(day) = f.start_date else { return };
            let asked = (day, f.attendees.clone());
            let generation = {
                let mut a = av.write();
                a.generation += 1;
                a.loading = true;
                a.asked = Some(asked.clone());
                a.generation
            };
            let c = calendar.clone();
            spawn(async move {
                let (attendees, _) = parse(&asked.1);
                let me = c.account_email();
                // The names the attendees were picked with; the directory names the rest and the user.
                let mut names: HashMap<String, String> = HashMap::new();
                for pill in RecipientField::from_value(&asked.1).pills {
                    if let Some(name) = pill.address.name.filter(|n| !n.trim().is_empty() && !n.eq_ignore_ascii_case(&pill.address.address))
                        && !names.keys().any(|a| a.eq_ignore_ascii_case(&pill.address.address))
                    {
                        names.insert(pill.address.address, name);
                    }
                }
                let unnamed: Vec<String> = std::iter::once(me.clone())
                    .chain(attendees.iter().cloned())
                    .filter(|a| !names.keys().any(|n| n.eq_ignore_ascii_case(a)))
                    .collect();
                let (people, found) = tokio::join!(c.availability(&attendees, day), c.find_names(&unnamed));
                if av.peek().generation != generation {
                    return; // a newer read has started
                }
                let mut a = av.write();
                a.loading = false;
                match people {
                    Ok(people) => {
                        for (address, name) in found {
                            names.entry(address).or_insert(name);
                        }
                        a.rows = Some(availability::rows(&people, day, zone, &me, &names));
                        a.day = Some(day);
                        a.hint = Some(availability::hint(day));
                        a.stale = false;
                        if into_view {
                            // It opens at the bottom of the form.
                            document::eval("setTimeout(() => document.getElementById('appt-av')?.scrollIntoView({block: 'nearest', behavior: 'smooth'}), 0);");
                        }
                    }
                    Err(error) => {
                        a.hint = Some(fmt(S::Appointment_AvailabilityFailed, &[&error]));
                        a.stale = true;
                    }
                }
            });
        }
    };
    let mut open_availability = load_availability.clone();
    use_hook(move || {
        if show_availability {
            open_availability(false);
        }
    });
    let mut show_availability = load_availability.clone();
    let mut follow = load_availability;
    use_effect(move || {
        let f = form.read();
        let a = av.peek();
        let shown = a.rows.is_some();
        let asked = a.asked.clone();
        drop(a);
        if let (true, Some((day, attendees)), Some(start)) = (shown, asked, f.start_date)
            && (day != start || attendees != f.attendees)
        {
            drop(f);
            follow(false);
        }
    });

    let acting = state.is_acting;
    let f = form.read().clone();
    let times = f.time_options();
    let show_as = SHOW_AS[f.show_as.min(SHOW_AS.len() - 1)];
    let a = av.read().clone();
    // The band moves with the times without reading again.
    let band = a.day.and_then(|day| availability::band(f.selected_times(zone), day, zone));
    rsx! {
        div { class: "scrim",
            div { id: "appt", class: "dialog appt", role: "dialog", "aria-modal": "true", "aria-labelledby": "appt-title",
                // Nothing reaches the page while the dialog is open (F6, Ctrl+Z, Ctrl+N, F5).
                onkeydown: move |e: KeyboardEvent| {
                    e.stop_propagation();
                    match e.key() {
                        Key::Escape if !in_flight() => on_close.call(()),
                        Key::Enter if !acting && !in_flight() => {
                            e.prevent_default();
                            save_key();
                        }
                        _ => {}
                    }
                },
                div { tabindex: "0", class: "tab-edge", onfocus: move |_| wrap_focus(true) }
                h2 { id: "appt-title", {f.title()} }
                div { class: "appt-body",
                    if f.shows_series_hint() {
                        div { class: "bar info", role: "status", {text(S::Appointment_SeriesHint)} }
                    }
                    label { class: "field",
                        span { class: "field-label", {text(S::Common_Subject)} }
                        input { id: "appt-subject", r#type: "text", value: "{f.subject}", autocomplete: "off",
                            onmounted: move |e| async move { let _ = e.set_focus(true).await; },
                            oninput: move |e| form.write().subject = e.value() }
                    }
                    RecipientBox { source: source.clone(), value: f.attendees.clone(), marks: HashMap::new(), id: "attendees",
                        on_change: move |v: String| form.write().attendees = v,
                        label: text(S::Appointment_Attendees), placeholder: Some(text(S::Compose_RecipientsPlaceholder).to_owned()), on_pill_open }

                    label { class: "check group",
                        input { r#type: "checkbox", checked: f.all_day, onchange: move |e| form.write().all_day = e.checked() }
                        span { {text(S::Calendar_AllDay)} }
                    }
                    div { class: "appt-times",
                        span { {text(S::Common_Start)} }
                        DateBox { value: f.start_date, label: text(S::Appointment_StartDate), disabled: f.dates_locked(), placeholder: None,
                            on_change: move |d| form.write().start_date = d }
                        if f.shows_times() {
                            TimeSelect { value: f.start_time, options: times.clone(), label: text(S::Appointment_StartTime),
                                on_change: move |t: NaiveTime| form.write().start_time = t }
                        } else { span {} }
                        span {}
                        span { {text(S::Common_End)} }
                        DateBox { value: f.end_date, label: text(S::Appointment_EndDate), disabled: f.dates_locked(), placeholder: None,
                            on_change: move |d| form.write().end_date = d }
                        if f.shows_times() {
                            TimeSelect { value: f.end_time, options: times.clone(), label: text(S::Appointment_EndTime),
                                on_change: move |t: NaiveTime| form.write().end_time = t }
                        } else { span {} }
                        span { class: "appt-duration", "aria-live": "polite", {f.duration_text()} }
                    }
                    div { class: "appt-av-section",
                        div { class: "appt-availability",
                            button { class: "btn", onclick: move |_| show_availability(true),
                                onkeydown: move |e: KeyboardEvent| if e.key() == Key::Enter { e.stop_propagation() },
                                {text(S::Appointment_ShowAvailability)} }
                            // The ring takes room only while reading, so the hint sits right by the button.
                            if a.loading { span { class: "spinner", role: "progressbar", "aria-label": text(S::Appointment_ShowAvailability) } }
                            span { class: "appt-hint", "aria-live": "polite",
                                {a.hint.clone().unwrap_or_else(|| text(S::Appointment_AvailabilityHint).to_owned())} }
                        }
                        if let Some(rows) = a.rows.clone() {
                            AvailabilityView { rows, band: band.clone(), stale: a.stale }
                        }
                    }

                    label { class: "field group",
                        span { class: "field-label", {text(S::Appointment_Location)} }
                        input { r#type: "text", value: "{f.location}", placeholder: text(S::Appointment_LocationPlaceholder), autocomplete: "off",
                            oninput: move |e| form.write().location = e.value() }
                    }
                    if f.shows_repeat() {
                        div { class: "appt-pair",
                            label { class: "field",
                                span { class: "field-label", {text(S::Appointment_Repeat)} }
                                select { class: "timeselect",
                                    onchange: move |e| if let Ok(i) = e.value().parse::<usize>() { form.write().repeat = i },
                                    for (i, name) in f.repeat_options().into_iter().enumerate() {
                                        option { key: "{i}", value: "{i}", selected: i == f.repeat, "{name}" }
                                    }
                                }
                            }
                            if f.shows_repeat_until() {
                                div { class: "field",
                                    span { class: "field-label", {text(S::Appointment_RepeatUntil)} }
                                    DateBox { value: f.repeat_until, label: text(S::Appointment_RepeatUntil), disabled: false,
                                        placeholder: Some(text(S::Appointment_RepeatUntilPlaceholder).to_owned()),
                                        on_change: move |d| form.write().repeat_until = d }
                                }
                            }
                        }
                    }

                    div { class: "appt-pair group",
                        label { class: "field",
                            span { class: "field-label", {text(S::Appointment_Reminder)} }
                            select { class: "timeselect",
                                onchange: move |e| if let Ok(i) = e.value().parse::<usize>() { form.write().reminder = i },
                                for (i, s) in REMINDER_TEXTS.iter().enumerate() {
                                    option { key: "{i}", value: "{i}", selected: i == f.reminder, {text(*s)} }
                                }
                            }
                        }
                        label { class: "field",
                            span { class: "field-label", {text(S::Appointment_ShowAs)} }
                            div { class: "appt-showas",
                                // The chosen status's color, as its events get in the week view.
                                span { class: "status-swatch {status_class(StatusKind::of(show_as, false))}", "aria-hidden": "true" }
                                select { class: "timeselect",
                                    onchange: move |e| if let Ok(i) = e.value().parse::<usize>() { form.write().show_as = i },
                                    for (i, s) in SHOW_AS.iter().enumerate() {
                                        option { key: "{i}", value: "{i}", selected: i == f.show_as, {show_as_text(*s)} }
                                    }
                                }
                            }
                        }
                    }
                    label { class: "field",
                        span { class: "field-label", {text(S::Appointment_Description)} }
                        // Enter is a new line here, not Save.
                        textarea { class: "appt-description", value: "{f.body}",
                            onkeydown: move |e: KeyboardEvent| if e.key() == Key::Enter { e.stop_propagation() },
                            oninput: move |e| form.write().body = e.value() }
                    }
                    if let Some(error) = &f.error {
                        // At the foot of the form, as in Windows; brought into view when it comes.
                        div { class: "bar error", role: "alert",
                            onmounted: move |e| async move { let _ = e.scroll_to(ScrollBehavior::Smooth).await; },
                            "{error}" }
                    }
                }
                div { class: "dialog-buttons",
                    button { class: "btn accent", disabled: acting || in_flight(), onclick: move |_| saving(), {f.primary_label()} }
                    button { class: "btn", disabled: in_flight(), onclick: move |_| on_close.call(()),
                        onkeydown: move |e: KeyboardEvent| if e.key() == Key::Enter { e.stop_propagation() }, {text(S::Common_Cancel)} }
                }
                div { tabindex: "0", class: "tab-edge", onfocus: move |_| wrap_focus(false) }
            }
        }
    }
}
