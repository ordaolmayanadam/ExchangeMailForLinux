//! The calendar page (C# `CalendarViewModel`): the range shown, its events, the selected one's details, the small
//! month's busy days, and keeping up with changes made elsewhere.

use super::entry::{CalendarDetail, CalendarEntry};
use super::format::{busy_days, TimeStatus};
use super::link::{find_meeting_link, parse_hosts};
use super::month::{first_day_of_week, range_of, CalendarRange};
use super::{at_local, day_start, local};
use crate::clock::Zone;
use crate::diagnostics;
use crate::error_text::{describe, kind};
use crate::compose::recipients;
use crate::format::mail_format::{date_time, day_range, long_day, month_year, time_of_day};
use crate::mail::main::{Confirmation, ConfirmFn};
use crate::mail::undo::{UndoOffer, UNDO_LASTS};
use crate::model::Model;
use crate::session::MailSession;
use crate::strings::{count, fmt, text, S};
use chrono::{DateTime, Datelike, Days, Months, NaiveDate, NaiveDateTime, Weekday};
use postaci_ews::model::{
    AttachmentContent, AttachmentInfo, AttendeeAvailability, CalendarEvent, CalendarEventDetail, MailboxAddress, MailboxEvent, MeetingResponse,
    NewAppointment, ResponseType, Time,
};
use postaci_ews::EwsError;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex, MutexGuard};
use tokio::sync::broadcast;
use tokio::task::{AbortHandle, JoinSet};

/// What a change to an occurrence of a recurring event applies to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecurrenceScope {
    Occurrence,
    Series,
}

/// Asks whether a change applies to one occurrence or the whole series (title, question); none is cancelling.
pub type ScopeFn = Arc<dyn Fn(String, String) -> Pin<Box<dyn Future<Output = Option<RecurrenceScope>> + Send>> + Send + Sync>;

/// What the calendar tells the rest of the app.
#[derive(Debug, Clone, PartialEq)]
pub enum CalendarNotice {
    /// The server refused the password: nothing more is sent; the app asks for it again. Sent once.
    PasswordRefused,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct CalendarState {
    pub anchor: NaiveDate,
    pub range: CalendarRange,
    pub events: Vec<CalendarEntry>,
    /// The selected event's item id.
    pub selected: Option<String>,
    pub detail: Option<CalendarDetail>,
    pub is_loading: bool,
    pub is_loading_detail: bool,
    /// An answer or a delete is under way: their buttons wait (C# `AsyncRelayCommand` runs one at a time).
    pub is_acting: bool,
    pub error_message: Option<String>,
    pub status_text: String,
    pub undo: Option<UndoOffer>,
    /// The small month's year and month.
    pub shown_month: (i32, u32),
    /// The days with events, for the small month's dots.
    pub busy_days: BTreeSet<NaiveDate>,
    /// Counts the times the range was shown anew: the grid redraws when it changes (C# `EventsReloaded`).
    pub redraws: u64,
}

impl CalendarState {
    /// The days shown, the end left out.
    pub fn range_bounds(&self, first_day: Weekday) -> (NaiveDate, NaiveDate) {
        range_of(self.anchor, self.range, first_day)
    }

    /// "16 Aralık 2026 Çarşamba", "14–20 Aralık 2026", "Aralık 2026".
    pub fn range_text(&self, first_day: Weekday) -> String {
        let (start, end) = self.range_bounds(first_day);
        match self.range {
            CalendarRange::Day => long_day(start),
            CalendarRange::Week => day_range(start, end - Days::new(1)),
            CalendarRange::Month => month_year(start.year(), start.month()),
        }
    }

    /// Day and week show as an hour grid, month as an agenda list.
    pub fn is_grid_mode(&self) -> bool {
        self.range != CalendarRange::Month
    }

    pub fn day_count(&self) -> usize {
        if self.range == CalendarRange::Day { 1 } else { 7 }
    }

    pub fn is_empty(&self) -> bool {
        self.events.is_empty() && !self.is_loading
    }

    pub fn selected_entry(&self) -> Option<&CalendarEntry> {
        let id = self.selected.as_deref()?;
        self.events.iter().find(|e| e.event.item_id.id == id)
    }

    /// The events by day, for the list (month) view: each day's header and its events' indices.
    pub fn days(&self, today: NaiveDate) -> Vec<(String, Vec<usize>)> {
        let mut days: Vec<(NaiveDate, Vec<usize>)> = Vec::new();
        for (i, e) in self.events.iter().enumerate() {
            match days.iter_mut().find(|(d, _)| *d == e.day) {
                Some((_, rows)) => rows.push(i),
                None => days.push((e.day, vec![i])),
            }
        }
        days.into_iter().map(|(_, rows)| (self.events[rows[0]].day_header(today), rows)).collect()
    }
}

/// The calendar page. Cloning shares it; its work runs on the tokio runtime and lands in [`CalendarState`].
#[derive(Clone)]
pub struct CalendarViewModel {
    inner: Arc<Inner>,
}

struct Inner {
    session: Arc<MailSession>,
    state: Model<CalendarState>,
    notices: broadcast::Sender<CalendarNotice>,
    work: Mutex<Work>,
    confirm: Mutex<Option<ConfirmFn>>,
    ask_scope: Mutex<Option<ScopeFn>>,
}

/// What the page keeps for itself: the work in flight (newest wins) and what it has read.
#[derive(Default)]
struct Work {
    initialized: bool,
    load_gen: u64,
    detail_gen: u64,
    background_running: bool,
    background_again: bool,
    calendar_folder_id: Option<String>,
    /// Months whose busy days are read or being read.
    months: HashSet<(i32, u32)>,
    /// The small month is on screen: it follows the agenda, and each month it moves to is read.
    small_month_shown: bool,
    undo_id: u64,
    undo: Option<(u64, Undo)>,
    undo_close: Option<AbortHandle>,
    password_told: bool,
    /// An answer, a delete or a write is under way.
    acting: bool,
    /// An event is being dragged in the grid.
    dragging: bool,
}

/// Holds the page's one action (an answer, a delete or a write) while it runs; dropping it lets the next one start.
struct Acting(Arc<Inner>);

impl Drop for Acting {
    fn drop(&mut self) {
        self.0.work.lock().unwrap_or_else(|e| e.into_inner()).acting = false;
        self.0.state.update(|s| s.is_acting = false);
    }
}

/// What Undo puts back: an event moved to Deleted Items, by its id there.
#[derive(Debug, Clone)]
struct Undo {
    deleted_id: postaci_ews::model::ItemId,
}

impl CalendarViewModel {
    /// Shows this week (not loaded until [`initialize`](Self::initialize)).
    pub fn new(session: Arc<MailSession>) -> CalendarViewModel {
        let today = session.clock.now().date_naive();
        let state = CalendarState { anchor: today, shown_month: (today.year(), today.month()), ..CalendarState::default() };
        CalendarViewModel {
            inner: Arc::new(Inner {
                session,
                state: Model::new(state),
                notices: broadcast::channel(4).0,
                work: Mutex::default(),
                confirm: Mutex::default(),
                ask_scope: Mutex::default(),
            }),
        }
    }

    pub fn state(&self) -> &Model<CalendarState> {
        &self.inner.state
    }

    pub fn session(&self) -> &Arc<MailSession> {
        &self.inner.session
    }

    pub fn notices(&self) -> broadcast::Receiver<CalendarNotice> {
        self.inner.notices.subscribe()
    }

    /// How the page asks before cancelling a meeting; without it, nothing is asked.
    pub fn set_confirm(&self, f: ConfirmFn) {
        *self.inner.confirm.lock().unwrap() = Some(f);
    }

    /// How the page asks whether a change is for one occurrence or the series; without it, the occurrence.
    pub fn set_ask_scope(&self, f: ScopeFn) {
        *self.inner.ask_scope.lock().unwrap() = Some(f);
    }

    fn work(&self) -> MutexGuard<'_, Work> {
        self.inner.work.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn now(&self) -> DateTime<Zone> {
        self.inner.session.clock.now()
    }

    fn zone(&self) -> Zone {
        self.now().timezone()
    }

    /// The range shown and its first and last moments, in the session's zone.
    fn bounds(&self) -> (NaiveDate, NaiveDate, Time, Time) {
        let (start, end) = self.inner.state.read(|s| s.range_bounds(first_day_of_week()));
        let zone = self.zone();
        (start, end, day_start(start, zone), day_start(end, zone))
    }

    /// Opens the calendar: loads the range the first time only.
    pub async fn initialize(&self) {
        if std::mem::replace(&mut self.work().initialized, true) {
            return;
        }
        self.load().await;
    }

    /// Loads the range shown; a later load wins over an earlier one still under way.
    pub async fn load(&self) {
        let generation = {
            let mut w = self.work();
            w.load_gen += 1;
            w.load_gen
        };
        let (start, _, from, to) = self.bounds();
        self.inner.state.update(|s| {
            s.is_loading = true;
            s.error_message = None;
        });
        let result = self.inner.session.client.find_appointments(from, to).await;
        if self.work().load_gen != generation {
            return; // another range was asked for meanwhile
        }
        let reload = match result {
            Ok(events) => self.show(events, start),
            Err(e) => {
                match e {
                    EwsError::PasswordRefused => self.password_refused(),
                    _ => self.inner.state.update(|s| s.error_message = Some(fmt(S::Calendar_LoadFailed, &[&describe(&e)]))),
                }
                None
            }
        };
        self.inner.state.update(|s| s.is_loading = false);
        if let Some(id) = reload {
            self.load_detail(&id).await;
        }
    }

    pub async fn refresh(&self) {
        self.load().await;
    }

    async fn move_to(&self, anchor: NaiveDate) {
        self.inner.state.update(|s| {
            s.anchor = anchor;
            s.shown_month = (anchor.year(), anchor.month());
        });
        self.load().await;
        if self.work().small_month_shown {
            self.read_month(anchor.year(), anchor.month()).await;
        }
    }

    pub async fn go_to_today(&self) {
        self.move_to(self.now().date_naive()).await;
    }

    pub async fn previous(&self) {
        let anchor = self.inner.state.read(|s| match s.range {
            CalendarRange::Day => s.anchor - Days::new(1),
            CalendarRange::Week => s.anchor - Days::new(7),
            CalendarRange::Month => s.anchor - Months::new(1),
        });
        self.move_to(anchor).await;
    }

    pub async fn next(&self) {
        let anchor = self.inner.state.read(|s| match s.range {
            CalendarRange::Day => s.anchor + Days::new(1),
            CalendarRange::Week => s.anchor + Days::new(7),
            CalendarRange::Month => s.anchor + Months::new(1),
        });
        self.move_to(anchor).await;
    }

    pub async fn set_range(&self, range: CalendarRange) {
        if self.inner.state.update(|s| std::mem::replace(&mut s.range, range)) != range {
            self.load().await;
        }
    }

    /// Shows the range holding `day` (a day picked in the small month).
    pub async fn go_to_day(&self, day: NaiveDate) {
        self.move_to(day).await;
    }

    /// Shows the events of the range starting at `start`, keeping the selected event selected. Gives the selected
    /// event's id when its details are to be read again (it changed).
    fn show(&self, events: Vec<CalendarEvent>, start: NaiveDate) -> Option<String> {
        let zone = self.zone();
        let (_, end, _, _) = self.bounds();
        let busy = busy_days(&events, start, end, zone);
        let shown = events.len();
        let entries: Vec<CalendarEntry> = events
            .into_iter()
            .map(|e| {
                // Events that started before the range are listed under its first day.
                let day = local(&e.start, zone).date().max(start);
                CalendarEntry { event: e, day }
            })
            .collect();
        self.inner.state.update(|s| {
            let before = s.selected_entry().map(|e| e.event.clone());
            s.events = entries;
            let again = s.selected_entry().map(|e| e.event.clone());
            let reload = match (&before, &again) {
                (_, None) => {
                    s.selected = None;
                    s.detail = None;
                    None
                }
                // Unchanged (same change key) and still shown: its details hold.
                (Some(b), Some(a)) if a == b && s.detail.as_ref().is_some_and(|d| d.event().item_id.id == a.item_id.id) => None,
                (_, Some(a)) => Some(a.item_id.id.clone()),
            };
            s.status_text = if shown == 0 { String::new() } else { count(shown as i64, S::Calendar_EventCount_One, S::Calendar_EventCount) };
            s.busy_days.retain(|d| *d < start || *d >= end);
            s.busy_days.extend(busy);
            s.redraws += 1;
            reload
        })
    }

    /// Selects an event and reads its details; none closes them. The latest selection wins.
    pub async fn select(&self, id: Option<&str>) {
        self.inner.state.update(|s| {
            s.selected = id.map(str::to_owned);
            if id.is_none() {
                s.detail = None;
                s.is_loading_detail = false;
            }
        });
        match id {
            Some(id) => self.load_detail(id).await,
            None => self.work().detail_gen += 1,
        }
    }

    /// Closes the details (Esc, ✕).
    pub fn close_detail(&self) {
        self.work().detail_gen += 1;
        self.inner.state.update(|s| {
            s.selected = None;
            s.detail = None;
            s.is_loading_detail = false;
        });
    }

    async fn load_detail(&self, id: &str) {
        let generation = {
            let mut w = self.work();
            w.detail_gen += 1;
            w.detail_gen
        };
        let Some(entry) = self.inner.state.read(|s| s.events.iter().find(|e| e.event.item_id.id == id).cloned()) else { return };
        self.inner.state.update(|s| s.is_loading_detail = true);
        let result = self.inner.session.client.get_appointment(&entry.event.item_id).await;
        if self.work().detail_gen != generation {
            return;
        }
        match result {
            Ok(detail) => {
                let detail = self.detail_of(detail, false);
                self.inner.state.update(|s| {
                    s.detail = Some(detail);
                    s.is_loading_detail = false;
                });
            }
            Err(e) => {
                self.inner.state.update(|s| {
                    s.detail = None;
                    s.is_loading_detail = false;
                });
                match e {
                    EwsError::PasswordRefused => self.password_refused(),
                    _ => self.show_error(fmt(S::Calendar_OpenFailed, &[&describe(&e)])),
                }
            }
        }
    }

    fn detail_of(&self, detail: CalendarEventDetail, is_series: bool) -> CalendarDetail {
        let (allow_remote, hosts) = self.inner.session.preferences.read(|p| (p.always_show_remote_images, parse_hosts(&p.meeting_hosts)));
        let join_url = find_meeting_link(detail.join_url.as_deref(), Some(&detail.event.location), Some(&detail.body), &hosts);
        // From the events already listed: the selected one is among them, and so is whatever overlaps it.
        let is_over = detail.event.end <= self.inner.session.clock.now();
        let status = (!is_series).then(|| {
            if is_over {
                return TimeStatus::over();
            }
            self.inner.state.read(|s| {
                let listed: Vec<CalendarEvent> = s.events.iter().map(|e| e.event.clone()).collect();
                TimeStatus::of(&listed, &detail.event.start, &detail.event.end, Some(&detail.event))
            })
        });
        let me = self.inner.session.account.email.trim();
        CalendarDetail::new(detail, allow_remote, is_series, join_url, (!me.is_empty()).then(|| me.to_owned()), status)
    }

    /// Shows a meeting (from the mail page's "Takvimde göster"): goes to its day and selects it.
    pub async fn show_event(&self, item_id: &str, start: Time) {
        let day = local(&start, self.zone()).date();
        if self.inner.state.read(|s| s.anchor) != day {
            self.go_to_day(day).await;
        } else {
            self.load().await;
        }
        let pick = self.inner.state.read(|s| {
            s.events
                .iter()
                .find(|e| e.event.item_id.id == item_id)
                .or_else(|| s.events.iter().find(|e| e.event.start == start))
                .map(|e| e.event.item_id.id.clone())
        });
        if let Some(id) = pick {
            self.select(Some(&id)).await;
        }
    }

    /// Shows a month in the small month and reads its busy days, once per month: from the week before its first day
    /// to two weeks after it, as the small month shows those days too. A month that could not be read is tried
    /// again when shown again.
    pub async fn show_month(&self, year: i32, month: u32) {
        if NaiveDate::from_ymd_opt(year, month, 1).is_none() {
            return;
        }
        self.inner.state.update(|s| s.shown_month = (year, month));
        self.work().small_month_shown = true;
        self.read_month(year, month).await;
    }

    /// Reads a month's busy days for the small month unless they are read or being read.
    async fn read_month(&self, year: i32, month: u32) {
        let Some(first) = NaiveDate::from_ymd_opt(year, month, 1) else { return };
        if !self.work().months.insert((year, month)) {
            return;
        }
        let (from, to) = (first - Days::new(7), first + Months::new(1) + Days::new(14));
        let zone = self.zone();
        match self.inner.session.client.find_appointments(day_start(from, zone), day_start(to, zone)).await {
            Ok(events) => {
                let busy = busy_days(&events, from, to, zone);
                self.inner.state.update(|s| {
                    s.busy_days.retain(|d| *d < from || *d >= to);
                    s.busy_days.extend(busy);
                });
            }
            Err(e) => {
                self.work().months.remove(&(year, month));
                match e {
                    EwsError::PasswordRefused => self.password_refused(),
                    _ => diagnostics::log("Reading the small month's busy days", &kind(&e)),
                }
            }
        }
    }

    pub async fn previous_month(&self) {
        let (y, m) = self.inner.state.read(|s| s.shown_month);
        let (y, m) = if m == 1 { (y - 1, 12) } else { (y, m - 1) };
        self.show_month(y, m).await;
    }

    pub async fn next_month(&self) {
        let (y, m) = self.inner.state.read(|s| s.shown_month);
        let (y, m) = if m == 12 { (y + 1, 1) } else { (y, m + 1) };
        self.show_month(y, m).await;
    }

    /// Checks the range for changes made elsewhere (Outlook, a phone, an invitation that arrived) and shows them;
    /// nothing is redrawn when nothing changed. Called by the regular poll and when Exchange reports a calendar
    /// change. Does nothing before the calendar was first opened; failures wait for the next check.
    pub async fn background_refresh(&self) {
        {
            let mut w = self.work();
            if !w.initialized {
                return;
            }
            if w.background_running {
                w.background_again = true; // reported while a check is under way, which may have missed it
                return;
            }
            w.background_running = true;
        }
        loop {
            self.check_once().await;
            let again = {
                let mut w = self.work();
                let again = std::mem::take(&mut w.background_again);
                if !again {
                    w.background_running = false;
                }
                again
            };
            if !again {
                break;
            }
        }
    }

    async fn check_once(&self) {
        if self.work().dragging || self.inner.state.read(|s| s.is_loading) {
            return;
        }
        let range = self.inner.state.read(|s| (s.anchor, s.range));
        let generation = self.work().load_gen;
        let (start, _, from, to) = self.bounds();
        let events = match self.inner.session.client.find_appointments(from, to).await {
            Ok(events) => events,
            Err(EwsError::PasswordRefused) => return self.password_refused(),
            Err(e) => return diagnostics::log("Calendar background refresh", &kind(&e)),
        };
        // The user moved on (another week, a reload) or started dragging meanwhile: theirs wins.
        let moved_on = {
            let w = self.work();
            w.load_gen != generation || w.dragging
        };
        if moved_on || self.inner.state.read(|s| s.is_loading || (s.anchor, s.range) != range) {
            return;
        }
        if self.inner.state.read(|s| s.events.iter().map(|e| &e.event).eq(events.iter())) {
            return;
        }
        if let Some(id) = self.show(events, start) {
            self.load_detail(&id).await;
        }
    }

    /// Whether streamed changes concern the calendar folder. An empty batch (after a reconnect) always does; so does
    /// any batch while the folder's id can't be read.
    pub async fn concerns_calendar(&self, events: &[MailboxEvent]) -> bool {
        self.work().initialized && self.touches_calendar_folder(events).await
    }

    /// The same, also before the calendar page was ever opened (what other programs were given of it changes too).
    pub async fn touches_calendar_folder(&self, events: &[MailboxEvent]) -> bool {
        if events.is_empty() {
            return true;
        }
        let known = self.work().calendar_folder_id.clone();
        let id = match known {
            Some(id) => id,
            None => match self.inner.session.client.get_folder_id("calendar").await {
                Ok(id) => {
                    self.work().calendar_folder_id = Some(id.clone());
                    id
                }
                Err(e) => {
                    diagnostics::log("Calendar folder id", &kind(&e));
                    return true;
                }
            },
        };
        let is = |f: &Option<String>| f.as_deref() == Some(id.as_str());
        events.iter().any(|e| is(&e.parent_folder_id) || is(&e.old_parent_folder_id) || is(&e.folder_id))
    }

    /// The password was refused: the page says so, and the app hears it once.
    fn password_refused(&self) {
        self.inner.state.update(|s| s.error_message = Some(text(S::Mail_PasswordRefused).to_owned()));
        if !std::mem::replace(&mut self.work().password_told, true) {
            let _ = self.inner.notices.send(CalendarNotice::PasswordRefused);
        }
    }

    pub fn dismiss_error(&self) {
        self.inner.state.update(|s| s.error_message = None);
    }

    pub fn show_status(&self, text: String) {
        self.inner.state.update(|s| s.status_text = text);
    }

    pub fn show_error(&self, text: String) {
        self.inner.state.update(|s| s.error_message = Some(text));
    }

    /// Deletes the selected event (C# `DeleteAsync`). An own event or a meeting you attend goes without a question,
    /// with Undo; cancelling a meeting tells the attendees, and a recurring event is asked about (this occurrence or
    /// the series), so neither can be undone.
    pub async fn delete(&self) {
        let Some(detail) = self.inner.state.read(|s| s.detail.clone()) else { return };
        if !detail.can_delete() {
            return;
        }
        let Some(_acting) = self.begin_action() else { return };
        let event = detail.event().clone();
        let cancel_meeting = detail.is_organizer() && event.is_meeting && !event.is_cancelled;
        let undoable = !cancel_meeting && !event.is_recurring;
        let mut scope = RecurrenceScope::Occurrence;
        let ask_scope = self.inner.ask_scope.lock().unwrap().clone();
        let confirm = self.inner.confirm.lock().unwrap().clone();
        if let (true, Some(ask)) = (event.is_recurring, ask_scope) {
            // The choice between this occurrence and the series is also the confirmation.
            let (title, question) = if cancel_meeting {
                (S::Calendar_RecurringCancelTitle, S::Calendar_RecurringCancelQuestion)
            } else {
                (S::Calendar_RecurringDeleteTitle, S::Calendar_RecurringDeleteQuestion)
            };
            match ask(text(title).to_owned(), text(question).to_owned()).await {
                Some(chosen) => scope = chosen,
                None => return,
            }
        } else if let (true, Some(confirm)) = (cancel_meeting, confirm) {
            let asked = Confirmation {
                title: text(S::Calendar_CancelMeetingTitle).to_owned(),
                question: text(S::Calendar_CancelMeetingQuestion).to_owned(),
                confirm: text(S::Calendar_CancelMeetingTitle).to_owned(),
            };
            if !confirm(asked).await {
                return;
            }
        }

        let client = &self.inner.session.client;
        let result = if undoable {
            // To Deleted Items as a move: the move gives the event the id Undo moves back.
            match client.move_items_to(std::slice::from_ref(&event.item_id), "deleteditems").await {
                Ok(moved) => {
                    self.close_detail();
                    self.load().await;
                    if let Some(deleted) = moved.into_iter().next().flatten() {
                        self.offer_undo(fmt(S::Mail_UndoDeleted, &[&detail.subject()]), Undo { deleted_id: deleted });
                    }
                    Ok(())
                }
                Err(e) => Err(e),
            }
        } else {
            let id = match scope {
                RecurrenceScope::Series => client.get_recurring_master(&event.item_id).await.map(|m| m.event.item_id),
                RecurrenceScope::Occurrence => Ok(event.item_id.clone()),
            };
            match id {
                Ok(id) => match client.delete_appointment(&id, cancel_meeting).await {
                    Ok(()) => {
                        self.close_detail();
                        self.load().await;
                        Ok(())
                    }
                    Err(e) => Err(e),
                },
                Err(e) => Err(e),
            }
        };
        if let Err(e) = result {
            diagnostics::log("calendar.delete", &kind(&e));
            match e {
                EwsError::PasswordRefused => self.password_refused(),
                _ => self.show_error(fmt(S::Common_DeleteFailed, &[&describe(&e)])),
            }
        }
    }

    fn offer_undo(&self, text: String, undo: Undo) {
        let id = {
            let mut w = self.work();
            if let Some(close) = w.undo_close.take() {
                close.abort();
            }
            w.undo_id += 1;
            let id = w.undo_id;
            w.undo = Some((id, undo));
            id
        };
        self.inner.state.update(|s| s.undo = Some(UndoOffer { text }));
        let me = self.clone();
        let close = tokio::spawn(async move {
            tokio::time::sleep(UNDO_LASTS).await;
            let ours = {
                let mut w = me.work();
                let ours = w.undo.as_ref().is_some_and(|(i, _)| *i == id);
                if ours {
                    w.undo = None;
                }
                ours
            };
            if ours {
                me.inner.state.update(|s| s.undo = None);
            }
        });
        self.work().undo_close = Some(close.abort_handle());
    }

    /// The undo offer goes.
    pub fn dismiss_undo(&self) {
        {
            let mut w = self.work();
            w.undo = None;
            if let Some(close) = w.undo_close.take() {
                close.abort();
            }
        }
        self.inner.state.update(|s| s.undo = None);
    }

    /// Moves the deleted event back to the calendar (C# `RestoreAsync`).
    pub async fn undo(&self) {
        let undo = self.work().undo.take().map(|(_, u)| u);
        self.dismiss_undo();
        let Some(undo) = undo else { return };
        if let Err(e) = self.inner.session.client.move_items_to(std::slice::from_ref(&undo.deleted_id), "calendar").await {
            diagnostics::log("calendar.undo", &kind(&e));
            match e {
                EwsError::PasswordRefused => self.password_refused(),
                _ => self.show_error(describe(&e)), // as the mail list's Undo
            }
        }
        self.load().await;
    }

    /// Answers the selected meeting (C# `RespondAsync`). The answer already given is not sent again.
    pub async fn respond(&self, response: MeetingResponse) {
        let Some(detail) = self.inner.state.read(|s| s.detail.clone()) else { return };
        if !detail.can_respond() {
            return;
        }
        let Some(_acting) = self.begin_action() else { return };
        if answered(detail.event().my_response) == Some(response) {
            // Its button stays pressed: the page draws the buttons again from the answer that holds.
            self.inner.state.update(|_| ());
            return;
        }
        match self.inner.session.client.respond_to_meeting(&detail.event().item_id, response, true).await {
            Ok(()) => {
                self.load().await;
                let sent = match response {
                    MeetingResponse::Accept => S::Meeting_Accepted,
                    MeetingResponse::Tentative => S::Meeting_TentativeSent,
                    MeetingResponse::Decline => S::Meeting_Declined,
                };
                self.show_status(text(sent).to_owned());
            }
            Err(e) => {
                diagnostics::log("calendar.respond", &kind(&e));
                match e {
                    EwsError::PasswordRefused => self.password_refused(),
                    // The buttons show the answer that still holds.
                    _ => self.show_error(fmt(S::Meeting_ResponseFailed, &[&describe(&e)])),
                }
            }
        }
    }

    /// Creates an event or meeting from the editor (C# `CreateAsync`) and shows its day. When it did not, the error
    /// it showed, for the editor to say too; none when another write is under way or the password was refused.
    pub async fn create(&self, appointment: NewAppointment) -> Result<(), Option<String>> {
        let Some(_acting) = self.begin_action() else { return Err(None) };
        match self.inner.session.client.create_appointment(&appointment).await {
            Ok(_) => {
                self.move_to(local(&appointment.start, self.zone()).date()).await;
                // After reloading, which shows the event count there.
                let invited = !appointment.required_attendees.is_empty() || !appointment.optional_attendees.is_empty();
                self.show_status(text(if invited { S::Calendar_MeetingCreated } else { S::Calendar_EventCreated }).to_owned());
                Ok(())
            }
            Err(e) => Err(self.write_failed("calendar.create", e, S::Calendar_CreateFailed)),
        }
    }

    /// The details the editor opens on (C# `EditAsync`): for an occurrence of a recurring event, that occurrence or
    /// the whole series, as asked. None when the event can't be changed or the question was cancelled.
    pub async fn begin_edit(&self) -> Option<CalendarDetail> {
        let detail = self.inner.state.read(|s| s.detail.clone())?;
        if !detail.can_edit() {
            return None;
        }
        let ask_scope = self.inner.ask_scope.lock().unwrap().clone();
        if let (true, Some(ask)) = (detail.event().is_recurring, ask_scope) {
            let scope = ask(text(S::Calendar_RecurringEditTitle).to_owned(), text(S::Calendar_RecurringEditQuestion).to_owned()).await?;
            if scope == RecurrenceScope::Series {
                return match self.inner.session.client.get_recurring_master(&detail.event().item_id).await {
                    Ok(master) => Some(self.detail_of(master, true)),
                    Err(e) => {
                        self.write_failed("calendar.series", e, S::Calendar_SeriesLoadFailed);
                        None
                    }
                };
            }
        }
        Some(detail)
    }

    /// Saves the editor's changes (C# `UpdateAsync`), to the series when `original` is one. Attendees of a meeting
    /// receive the update; what did not change is not written, so the changed occurrences of a series keep their times.
    /// The error as for [`Self::create`].
    pub async fn update(&self, original: &CalendarDetail, changes: NewAppointment, body_changed: bool, attendees_changed: bool, times_changed: bool) -> Result<(), Option<String>> {
        let Some(_acting) = self.begin_action() else { return Err(None) };
        let notify = original.event().is_meeting || !changes.required_attendees.is_empty();
        let client = &self.inner.session.client;
        match client.update_appointment(&original.event().item_id, &changes, body_changed, attendees_changed, times_changed, notify).await {
            Ok(()) => {
                let read = self.work().detail_gen;
                self.load().await;
                // The load reads the selected event's details again when the list shows it changed; a change the list
                // does not show (the body, the attendees) needs them read here.
                let selected = self.inner.state.read(|s| s.selected.clone());
                if let Some(id) = selected
                    && self.work().detail_gen == read
                {
                    self.load_detail(&id).await;
                }
                self.show_status(text(if notify { S::Calendar_MeetingUpdated } else { S::Calendar_EventUpdated }).to_owned());
                Ok(())
            }
            Err(e) => Err(self.write_failed("calendar.update", e, S::Calendar_UpdateFailed)),
        }
    }

    /// Moves an event to a new local start, keeping its length (dragged in the grid; C# `MoveAsync`). A meeting is
    /// asked about first, as its attendees get the update; declining puts the block back.
    pub async fn move_event(&self, id: &str, new_start: NaiveDateTime) {
        let Some(e) = self.editable(id) else { return };
        let start = at_local(new_start, self.zone());
        if start == e.start {
            return;
        }
        let question = fmt(S::Calendar_MoveMeetingQuestion, &[&date_time(new_start)]);
        let Some(_acting) = self.ask_to_change(&e, S::Calendar_MoveMeetingTitle, question).await else { return };
        let result = self.inner.session.client.move_appointment(&e.item_id, start, start + (e.end - e.start), e.is_meeting).await;
        self.changed(result, "calendar.move", S::Calendar_MoveFailed, S::Calendar_EventMoved).await;
    }

    /// Gives an event a new local end, keeping its start (its lower edge dragged in the grid; C# `ResizeAsync`).
    pub async fn resize_event(&self, id: &str, new_end: NaiveDateTime) {
        let Some(e) = self.editable(id) else { return };
        let end = at_local(new_end, self.zone());
        if end == e.end || end <= e.start {
            return;
        }
        let question = fmt(S::Calendar_ResizeMeetingQuestion, &[&time_of_day(new_end)]);
        let Some(_acting) = self.ask_to_change(&e, S::Calendar_ResizeMeetingTitle, question).await else { return };
        let result = self.inner.session.client.move_appointment(&e.item_id, e.start, end, e.is_meeting).await;
        self.changed(result, "calendar.resize", S::Calendar_ResizeFailed, S::Calendar_EventResized).await;
    }

    /// The listed event by id when it can be changed.
    fn editable(&self, id: &str) -> Option<CalendarEvent> {
        self.inner.state.read(|s| s.events.iter().find(|e| e.event.item_id.id == id && e.can_edit()).map(|e| e.event.clone()))
    }

    /// Starts a move or resize: a meeting is asked about, with the update to send on the button. When it doesn't go
    /// ahead (declined, or another write under way) the grid redraws, which puts the dragged block back.
    async fn ask_to_change(&self, e: &CalendarEvent, title: S, question: String) -> Option<Acting> {
        let acting = self.begin_action();
        let confirm = self.inner.confirm.lock().unwrap().clone();
        let go = match (&acting, e.is_meeting, confirm) {
            (None, _, _) => false,
            (Some(_), true, Some(confirm)) => {
                confirm(Confirmation { title: text(title).to_owned(), question, confirm: text(S::Appointment_SendUpdate).to_owned() }).await
            }
            _ => true,
        };
        if !go {
            self.inner.state.update(|s| s.redraws += 1);
            return None;
        }
        acting
    }

    /// After a move or resize: the range is read again, and the status or the error says how it went.
    async fn changed(&self, result: Result<(), EwsError>, operation: &str, failed: S, done: S) {
        let ok = result.is_ok();
        if let Err(e) = result {
            self.write_failed(operation, e, failed);
        }
        self.load().await;
        if ok {
            self.show_status(text(done).to_owned());
        }
    }

    /// A write failed: the password question, or the error bar.
    /// The error shown for a failed write, if one is (a refused password asks for it again instead).
    fn write_failed(&self, operation: &str, e: EwsError, message: S) -> Option<String> {
        diagnostics::log(operation, &kind(&e));
        match e {
            EwsError::PasswordRefused => {
                self.password_refused();
                None
            }
            _ => {
                let error = fmt(message, &[&describe(&e)]);
                self.show_error(error.clone());
                Some(error)
            }
        }
    }

    /// Free/busy of the user and the attendees on `day` (C# `GetAvailabilityAsync`): the user first, each address
    /// once whatever its case. The error is the text to show.
    pub async fn availability(&self, attendees: &[String], day: NaiveDate) -> Result<Vec<AttendeeAvailability>, String> {
        let me = self.account_email();
        let mut addresses: Vec<String> = Vec::new();
        for a in std::iter::once(me.as_str()).chain(attendees.iter().map(String::as_str)).map(str::trim) {
            if !a.is_empty() && !addresses.iter().any(|x| x.eq_ignore_ascii_case(a)) {
                addresses.push(a.to_owned());
            }
        }
        let zone = self.zone();
        let (start, end) = (day_start(day, zone), day_start(day + Days::new(1), zone));
        self.inner.session.client.get_availability(&addresses, start, end).await.map_err(|e| {
            diagnostics::log("calendar.availability", &kind(&e));
            if matches!(e, EwsError::PasswordRefused) {
                self.password_refused();
            }
            describe(&e)
        })
    }

    /// Names from the directory for the addresses (attendees typed as plain addresses, and the user), for the
    /// availability rows, all asked at once; an address without a name there is left out (its row keeps the address).
    pub async fn find_names(&self, addresses: &[String]) -> HashMap<String, String> {
        let mut asked: Vec<&String> = Vec::new();
        for a in addresses {
            if !asked.iter().any(|x| x.eq_ignore_ascii_case(a)) {
                asked.push(a);
            }
        }
        let mut running = JoinSet::new();
        for address in asked {
            let (client, address) = (self.inner.session.client.clone(), address.clone());
            running.spawn(async move {
                let name = recipients::find_name(&client, &address).await;
                (address, name)
            });
        }
        let mut names = HashMap::new();
        while let Some(found) = running.join_next().await {
            if let Ok((address, Some(name))) = found {
                names.insert(address, name);
            }
        }
        names
    }

    /// People for the attendee name being typed, from the directory.
    pub async fn suggest_attendees(&self, field_text: &str) -> Vec<MailboxAddress> {
        recipients::suggest(&self.inner.session.client, field_text).await
    }

    /// The directory's name for an attendee typed as an address.
    pub async fn find_name(&self, address: &str) -> Option<String> {
        recipients::find_name(&self.inner.session.client, address).await
    }

    /// The signed-in user's address.
    pub fn account_email(&self) -> String {
        self.inner.session.account.email.trim().to_owned()
    }

    /// An event is being dragged in the grid: changes made elsewhere wait until it is dropped (C# `IsBusy`).
    pub fn set_dragging(&self, dragging: bool) {
        self.work().dragging = dragging;
    }

    /// Starts an answer or a delete unless one is under way (a double click sends one), as C#'s `AsyncRelayCommand`.
    fn begin_action(&self) -> Option<Acting> {
        {
            let mut work = self.work();
            if work.acting {
                return None;
            }
            work.acting = true;
        }
        self.inner.state.update(|s| s.is_acting = true);
        Some(Acting(self.inner.clone()))
    }

    /// Downloads a file of the meeting invitation.
    pub async fn download_attachment(&self, info: &AttachmentInfo) -> Result<AttachmentContent, EwsError> {
        self.inner.session.client.get_attachment(info).await
    }
}

/// The answer a meeting already has, as the answer buttons name it.
fn answered(response: ResponseType) -> Option<MeetingResponse> {
    match response {
        ResponseType::Accept => Some(MeetingResponse::Accept),
        ResponseType::Tentative => Some(MeetingResponse::Tentative),
        ResponseType::Decline => Some(MeetingResponse::Decline),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calendar::fixtures::{appointment, at, calendar_view, event};
    use crate::clock::Clock;
    use crate::preferences::UserPreferences;
    use crate::settings::AccountSettings;
    use postaci_ews::fake::{envelope, FakeEwsServer, FakeReply};
    use postaci_ews::model::{CalendarEvent, MailboxEventKind, MailboxAddress, MeetingResponse, ResponseType};
    use std::time::Duration;

    const CALENDAR_FOLDER: &str = r#"<m:GetFolderResponse><m:ResponseMessages><m:GetFolderResponseMessage ResponseClass="Success"><m:ResponseCode>NoError</m:ResponseCode><m:Folders><t:CalendarFolder><t:FolderId Id="CAL" /></t:CalendarFolder></m:Folders></m:GetFolderResponseMessage></m:ResponseMessages></m:GetFolderResponse>"#;

    fn calendar(server: &FakeEwsServer) -> CalendarViewModel {
        let account = AccountSettings { email: "ben@sirket.com".into(), ..AccountSettings::default() };
        let session = MailSession::new(server.client(), account, UserPreferences::default(), Clock::fixed(at(2026, 12, 16, 10, 0)));
        CalendarViewModel::new(Arc::new(session))
    }

    fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).unwrap()
    }

    fn planning() -> CalendarEvent {
        event("A", "Planlama", at(2026, 12, 15, 10, 0), at(2026, 12, 15, 11, 0))
    }

    fn budget() -> CalendarEvent {
        event("B", "Bütçe", at(2026, 12, 16, 14, 0), at(2026, 12, 16, 15, 0))
    }

    fn subjects(vm: &CalendarViewModel) -> Vec<String> {
        vm.state().read(|s| s.events.iter().map(|e| e.event.subject.clone()).collect())
    }

    fn count(server: &FakeEwsServer, op: &str) -> usize {
        server.operations().iter().filter(|o| *o == op).count()
    }

    fn view_bounds(server: &FakeEwsServer) -> (String, String) {
        let r = server.requests().into_iter().rfind(|r| r.local() == "FindItem").unwrap();
        let view = r.descendants().into_iter().find(|e| e.local() == "CalendarView").unwrap();
        (view.attr_value("StartDate").unwrap().to_owned(), view.attr_value("EndDate").unwrap().to_owned())
    }

    const DELETED: &str = r#"<m:DeleteItemResponse><m:ResponseMessages><m:DeleteItemResponseMessage ResponseClass="Success"><m:ResponseCode>NoError</m:ResponseCode></m:DeleteItemResponseMessage></m:ResponseMessages></m:DeleteItemResponse>"#;
    const ANSWERED: &str = r#"<m:CreateItemResponse><m:ResponseMessages><m:CreateItemResponseMessage ResponseClass="Success"><m:ResponseCode>NoError</m:ResponseCode><m:Items /></m:CreateItemResponseMessage></m:ResponseMessages></m:CreateItemResponse>"#;
    const NOT_ANSWERED: &str = r#"<m:CreateItemResponse><m:ResponseMessages><m:CreateItemResponseMessage ResponseClass="Error"><m:MessageText>Sunucu meşgul</m:MessageText><m:ResponseCode>ErrorServerBusy</m:ResponseCode></m:CreateItemResponseMessage></m:ResponseMessages></m:CreateItemResponse>"#;

    fn moved(id: &str) -> String {
        format!(
            r#"<m:MoveItemResponse><m:ResponseMessages><m:MoveItemResponseMessage ResponseClass="Success"><m:ResponseCode>NoError</m:ResponseCode><m:Items><t:CalendarItem><t:ItemId Id="{id}" ChangeKey="ck" /></t:CalendarItem></m:Items></m:MoveItemResponseMessage></m:ResponseMessages></m:MoveItemResponse>"#
        )
    }

    /// A weekly meeting I organize, as an occurrence.
    fn wrap_up() -> CalendarEvent {
        CalendarEvent { is_meeting: true, is_recurring: true, ..event("W2", "Haftalık özet", at(2026, 12, 18, 15, 0), at(2026, 12, 18, 16, 0)) }
    }

    /// A meeting someone else organizes, which I accepted.
    fn review() -> CalendarEvent {
        CalendarEvent {
            is_meeting: true,
            my_response: ResponseType::Accept,
            organizer: Some(MailboxAddress { name: Some("Elif".into()), address: "elif@sirket.com".into() }),
            ..event("R", "Değerlendirme", at(2026, 12, 17, 10, 0), at(2026, 12, 17, 11, 0))
        }
    }

    fn scope_answer(answer: Option<RecurrenceScope>, asked: Arc<Mutex<Vec<String>>>) -> ScopeFn {
        Arc::new(move |title, _| {
            asked.lock().unwrap().push(title);
            Box::pin(async move { answer })
        })
    }

    async fn selected(server: &FakeEwsServer, events: &[CalendarEvent], id: &str) -> CalendarViewModel {
        let vm = opened(server, events).await;
        let e = events.iter().find(|e| e.item_id.id == id).unwrap();
        server.on("GetItem", &appointment(e, ""));
        vm.select(Some(id)).await;
        assert!(vm.state().read(|s| s.detail.is_some()));
        vm
    }

    #[tokio::test]
    async fn an_unanswered_meeting_that_has_ended_says_so() {
        // The clock stands at 10:00 on the 16th: one ends at that minute, the other an hour later.
        for (end, key) in [(at(2026, 12, 16, 10, 0), S::Invite_Over), (at(2026, 12, 16, 11, 0), S::Invite_Free)] {
            let server = FakeEwsServer::new();
            let waiting = CalendarEvent { my_response: ResponseType::NoResponseReceived, start: at(2026, 12, 16, 9, 0), end, ..review() };
            let vm = selected(&server, &[waiting], "R").await;
            assert_eq!(vm.state().read(|s| s.detail.as_ref().and_then(|d| d.status()).map(TimeStatus::status_text)), Some(text(key)));
        }
    }

    #[tokio::test]
    async fn cancelling_a_recurring_meeting_series_removes_every_occurrence() {
        let server = FakeEwsServer::new();
        let vm = selected(&server, &[planning(), wrap_up()], "W2").await;
        let asked = Arc::new(Mutex::new(Vec::new()));
        vm.set_ask_scope(scope_answer(Some(RecurrenceScope::Series), asked.clone()));
        let master = CalendarEvent { item_id: postaci_ews::model::ItemId::new("MASTER", Some("ck".into())), ..wrap_up() };
        server.on("GetItem", &appointment(&master, "")).on("DeleteItem", DELETED).on("FindItem", &calendar_view(&[planning()]));
        vm.delete().await;
        // I organize it, so the question is about cancelling, and it is the confirmation as well.
        assert_eq!(*asked.lock().unwrap(), vec![text(S::Calendar_RecurringCancelTitle).to_owned()]);
        let master_asked = server.requests().into_iter().rfind(|r| r.local() == "GetItem").unwrap();
        assert!(master_asked.descendants().iter().any(|e| e.local() == "RecurringMasterItemId" && e.attr_value("OccurrenceId") == Some("W2")));
        let delete = server.request("DeleteItem");
        assert_eq!(delete.attr_value("SendMeetingCancellations"), Some("SendToAllAndSaveCopy"));
        assert!(delete.descendants().iter().any(|e| e.local() == "ItemId" && e.attr_value("Id") == Some("MASTER")));
        assert_eq!(count(&server, "MoveItem"), 0);
        vm.state().read(|s| {
            assert!(s.selected.is_none() && s.detail.is_none());
            assert!(s.undo.is_none());
        });
        assert_eq!(subjects(&vm), vec!["Planlama"]);
    }

    #[tokio::test]
    async fn cancelling_the_scope_question_deletes_nothing() {
        let server = FakeEwsServer::new();
        let vm = selected(&server, &[wrap_up()], "W2").await;
        let asked = Arc::new(Mutex::new(Vec::new()));
        vm.set_ask_scope(scope_answer(None, asked.clone()));
        vm.delete().await;
        assert_eq!(asked.lock().unwrap().len(), 1);
        assert_eq!(count(&server, "DeleteItem") + count(&server, "MoveItem"), 0);
        assert_eq!(vm.state().read(|s| s.selected.clone()).as_deref(), Some("W2"));
    }

    #[tokio::test]
    async fn choosing_the_occurrence_deletes_only_that_occurrence() {
        let server = FakeEwsServer::new();
        let own = CalendarEvent { is_meeting: false, ..wrap_up() };
        let vm = selected(&server, &[own], "W2").await;
        let asked = Arc::new(Mutex::new(Vec::new()));
        vm.set_ask_scope(scope_answer(Some(RecurrenceScope::Occurrence), asked.clone()));
        server.on("DeleteItem", DELETED).on("FindItem", &calendar_view(&[]));
        vm.delete().await;
        assert_eq!(*asked.lock().unwrap(), vec![text(S::Calendar_RecurringDeleteTitle).to_owned()]);
        let delete = server.request("DeleteItem");
        assert_eq!(delete.attr_value("SendMeetingCancellations"), Some("SendToNone"));
        assert!(delete.descendants().iter().any(|e| e.local() == "ItemId" && e.attr_value("Id") == Some("W2")));
        assert_eq!(count(&server, "GetItem"), 1); // the details only: no master asked for
    }

    #[tokio::test]
    async fn a_failed_delete_is_shown() {
        let server = FakeEwsServer::new();
        let vm = selected(&server, &[planning()], "A").await;
        vm.delete().await; // MoveItem has no answer: the fake fails
        let error = vm.state().read(|s| s.error_message.clone()).unwrap();
        assert!(error.starts_with(fmt(S::Common_DeleteFailed, &[&""]).trim_end()), "{error}");
        assert_eq!(vm.state().read(|s| s.selected.clone()).as_deref(), Some("A"));
    }

    #[tokio::test]
    async fn an_answer_already_given_is_not_sent_again() {
        let server = FakeEwsServer::new();
        let vm = selected(&server, &[review()], "R").await;
        let mut changes = vm.state().subscribe();
        changes.mark_unchanged();
        vm.respond(MeetingResponse::Accept).await;
        assert_eq!(count(&server, "CreateItem"), 0);
        // The state is touched once, so a toggled button shows the answer that holds again.
        assert!(changes.has_changed().unwrap());
        vm.state().read(|s| assert!(s.detail.as_ref().unwrap().is_accepted()));
    }

    #[tokio::test]
    async fn answering_reloads_and_says_what_was_sent() {
        let server = FakeEwsServer::new();
        let vm = selected(&server, &[review()], "R").await;
        let tentative = CalendarEvent { my_response: ResponseType::Tentative, free_busy: postaci_ews::model::FreeBusyStatus::Tentative, ..review() };
        server
            .on("GetItem", &appointment(&review(), ""))
            .on("CreateItem", ANSWERED)
            .on("FindItem", &calendar_view(std::slice::from_ref(&tentative)))
            .on("GetItem", &appointment(&tentative, ""));
        vm.respond(MeetingResponse::Tentative).await;
        let answer = server.request("CreateItem");
        assert!(answer.descendants().iter().any(|e| e.local() == "TentativelyAcceptItem"));
        vm.state().read(|s| {
            assert_eq!(s.status_text, text(S::Meeting_TentativeSent));
            assert!(s.error_message.is_none());
            assert!(s.detail.as_ref().unwrap().is_tentative());
        });
    }

    #[tokio::test]
    async fn a_double_click_on_an_answer_sends_one_answer() {
        let server = FakeEwsServer::new();
        let vm = selected(&server, &[review()], "R").await;
        let tentative = CalendarEvent { my_response: ResponseType::Tentative, free_busy: postaci_ews::model::FreeBusyStatus::Tentative, ..review() };
        server
            .on("GetItem", &appointment(&review(), ""))
            .on_reply("CreateItem", FakeReply::After(Duration::from_millis(100), Box::new(FakeReply::Status(200, envelope(ANSWERED)))))
            .on("FindItem", &calendar_view(std::slice::from_ref(&tentative)))
            .on("GetItem", &appointment(&tentative, ""));
        tokio::join!(vm.respond(MeetingResponse::Tentative), vm.respond(MeetingResponse::Tentative));
        assert_eq!(count(&server, "CreateItem"), 1);
        vm.state().read(|s| assert!(!s.is_acting));
    }

    #[tokio::test]
    async fn a_double_click_on_delete_deletes_once_and_shows_no_error() {
        let server = FakeEwsServer::new();
        let vm = selected(&server, &[planning(), budget()], "A").await;
        server.on_reply("MoveItem", FakeReply::After(Duration::from_millis(100), Box::new(FakeReply::Status(200, envelope(&moved("A-DEL")))))).on("FindItem", &calendar_view(&[budget()]));
        tokio::join!(vm.delete(), vm.delete());
        assert_eq!(count(&server, "MoveItem"), 1);
        vm.state().read(|s| assert!(s.error_message.is_none() && !s.is_acting));
    }

    #[tokio::test]
    async fn a_failed_answer_shows_and_the_buttons_keep_the_answer_that_holds() {
        let server = FakeEwsServer::new();
        let vm = selected(&server, &[review()], "R").await;
        server.on("GetItem", &appointment(&review(), "")).on("CreateItem", NOT_ANSWERED);
        let mut changes = vm.state().subscribe();
        changes.mark_unchanged();
        vm.respond(MeetingResponse::Decline).await;
        vm.state().read(|s| {
            let error = s.error_message.clone().unwrap();
            assert!(error.contains("Sunucu meşgul"), "{error}");
            assert!(s.detail.as_ref().unwrap().is_accepted());
            assert_ne!(s.status_text, text(S::Meeting_Declined));
        });
        assert!(changes.has_changed().unwrap());
        assert_eq!(count(&server, "FindItem"), 1);
    }

    #[tokio::test(start_paused = true)]
    async fn the_undo_offer_closes_by_itself() {
        let server = FakeEwsServer::new();
        let vm = selected(&server, &[planning(), budget()], "A").await;
        server.on("MoveItem", &moved("A-DEL")).on("FindItem", &calendar_view(&[budget()]));
        vm.delete().await;
        assert_eq!(vm.state().read(|s| s.undo.clone()).map(|u| u.text), Some(fmt(S::Mail_UndoDeleted, &[&"Planlama"])));
        let to = server.request("MoveItem");
        assert!(to.descendants().iter().any(|e| e.local() == "DistinguishedFolderId" && e.attr_value("Id") == Some("deleteditems")));
        tokio::time::sleep(crate::mail::undo::UNDO_LASTS + Duration::from_millis(10)).await;
        assert!(vm.state().read(|s| s.undo.is_none()));
        vm.undo().await; // nothing left to put back
        assert_eq!(count(&server, "MoveItem"), 1);
    }

    #[tokio::test]
    async fn undo_moves_the_event_back_by_its_new_id() {
        let server = FakeEwsServer::new();
        let vm = selected(&server, &[planning(), budget()], "A").await;
        server.on("MoveItem", &moved("A-DEL")).on("FindItem", &calendar_view(&[budget()]));
        vm.delete().await;
        server.on("MoveItem", &moved("A2")).on("FindItem", &calendar_view(&[planning(), budget()]));
        vm.undo().await;
        let back = server.requests().into_iter().rfind(|r| r.local() == "MoveItem").unwrap();
        assert!(back.descendants().iter().any(|e| e.local() == "ItemId" && e.attr_value("Id") == Some("A-DEL")));
        assert!(back.descendants().iter().any(|e| e.local() == "DistinguishedFolderId" && e.attr_value("Id") == Some("calendar")));
        assert!(vm.state().read(|s| s.undo.is_none()));
        assert_eq!(subjects(&vm), vec!["Planlama", "Bütçe"]);
    }

    async fn opened(server: &FakeEwsServer, events: &[CalendarEvent]) -> CalendarViewModel {
        server.on("FindItem", &calendar_view(events));
        let vm = calendar(server);
        vm.initialize().await;
        vm
    }

    #[tokio::test]
    async fn the_first_open_loads_this_week_once() {
        let server = FakeEwsServer::new();
        let vm = opened(&server, &[planning(), budget()]).await;
        vm.initialize().await;
        assert_eq!(count(&server, "FindItem"), 1);
        assert_eq!(view_bounds(&server), ("2026-12-13T21:00:00Z".to_owned(), "2026-12-20T21:00:00Z".to_owned()));
        assert_eq!(subjects(&vm), ["Planlama", "Bütçe"]);
        vm.state().read(|s| {
            assert_eq!(s.status_text, "2 etkinlik");
            assert!(!s.is_loading);
            assert_eq!(s.redraws, 1);
            assert_eq!(s.days(d(2026, 12, 16)).iter().map(|(h, _)| h.as_str()).collect::<Vec<_>>(), ["Salı, 15 Aralık", "Bugün · Çarşamba, 16 Aralık"]);
        });
    }

    #[tokio::test]
    async fn previous_next_and_today_move_by_the_range() {
        let server = FakeEwsServer::new();
        let vm = opened(&server, &[]).await;
        assert_eq!(vm.state().read(|s| s.status_text.clone()), "");
        let anchor = || vm.state().read(|s| s.anchor);
        for _ in 0..6 {
            server.on("FindItem", &calendar_view(&[]));
        }
        vm.next().await;
        assert_eq!(anchor(), d(2026, 12, 23));
        vm.set_range(CalendarRange::Day).await;
        vm.previous().await;
        assert_eq!(anchor(), d(2026, 12, 22));
        vm.set_range(CalendarRange::Month).await;
        vm.next().await;
        assert_eq!(anchor(), d(2027, 1, 22));
        assert_eq!(view_bounds(&server), ("2026-12-31T21:00:00Z".to_owned(), "2027-01-31T21:00:00Z".to_owned()));
        vm.go_to_today().await;
        assert_eq!(anchor(), d(2026, 12, 16));
        assert_eq!(count(&server, "FindItem"), 7);
    }

    #[tokio::test(start_paused = true)]
    async fn the_last_week_asked_for_wins() {
        let server = FakeEwsServer::new();
        let vm = opened(&server, &[]).await;
        let old = calendar_view(&[event("OLD", "Eski hafta", at(2026, 12, 22, 9, 0), at(2026, 12, 22, 10, 0))]);
        server.on_reply("FindItem", FakeReply::After(Duration::from_millis(200), Box::new(FakeReply::Status(200, envelope(&old)))));
        server.on("FindItem", &calendar_view(&[event("NEW", "Yeni hafta", at(2026, 12, 29, 9, 0), at(2026, 12, 29, 10, 0))]));
        tokio::join!(vm.next(), vm.next());
        assert_eq!(subjects(&vm), ["Yeni hafta"]);
        assert!(!vm.state().read(|s| s.is_loading));
        assert_eq!(vm.state().read(|s| s.anchor), d(2026, 12, 30));
    }

    #[tokio::test]
    async fn the_range_text_names_the_day_the_week_or_the_month() {
        let server = FakeEwsServer::new();
        let vm = calendar(&server);
        let text = |r| vm.state().read(|s| CalendarState { range: r, ..s.clone() }.range_text(Weekday::Mon));
        assert_eq!(text(CalendarRange::Day), "16 Aralık 2026 Çarşamba");
        assert_eq!(text(CalendarRange::Week), "14–20 Aralık 2026");
        assert_eq!(text(CalendarRange::Month), "Aralık 2026");
        vm.state().read(|s| {
            assert!(s.is_grid_mode());
            assert_eq!(s.day_count(), 7);
        });
    }

    #[tokio::test(start_paused = true)]
    async fn selecting_reads_the_details_and_the_newest_selection_wins() {
        let server = FakeEwsServer::new();
        let vm = opened(&server, &[planning(), budget()]).await;
        server.on_reply("GetItem", FakeReply::After(Duration::from_millis(200), Box::new(FakeReply::Status(200, envelope(&appointment(&planning(), ""))))));
        server.on("GetItem", &appointment(&budget(), ""));
        tokio::join!(vm.select(Some("A")), vm.select(Some("B")));
        vm.state().read(|s| {
            assert_eq!(s.selected.as_deref(), Some("B"));
            assert_eq!(s.detail.as_ref().map(|d| d.subject()).as_deref(), Some("Bütçe"));
            assert!(!s.is_loading_detail);
        });
        vm.close_detail();
        vm.state().read(|s| assert!(s.selected.is_none() && s.detail.is_none()));
    }

    #[tokio::test]
    async fn a_failed_load_says_so_and_can_be_dismissed() {
        let server = FakeEwsServer::new();
        let vm = calendar(&server);
        vm.initialize().await; // no answer queued: the fake fails
        let error = vm.state().read(|s| s.error_message.clone()).unwrap();
        assert!(error.starts_with("Takvim yüklenemedi: "), "{error}");
        assert!(!vm.state().read(|s| s.is_loading));
        vm.dismiss_error();
        assert_eq!(vm.state().read(|s| s.error_message.clone()), None);
    }

    #[tokio::test]
    async fn the_small_month_reads_each_month_once_and_a_failure_is_tried_again() {
        let server = FakeEwsServer::new();
        let vm = calendar(&server);
        server.on("FindItem", &calendar_view(&[planning()]));
        vm.show_month(2026, 12).await;
        assert_eq!(view_bounds(&server), ("2026-11-23T21:00:00Z".to_owned(), "2027-01-14T21:00:00Z".to_owned()));
        assert!(vm.state().read(|s| s.busy_days.contains(&d(2026, 12, 15))));
        vm.show_month(2026, 12).await;
        assert_eq!(count(&server, "FindItem"), 1);
        vm.show_month(2027, 1).await; // no answer: fails
        assert_eq!(vm.state().read(|s| s.shown_month), (2027, 1));
        server.on("FindItem", &calendar_view(&[]));
        server.on("FindItem", &calendar_view(&[]));
        vm.next_month().await; // February
        vm.previous_month().await; // January again: tried again after the failure
        vm.next_month().await; // February is known
        assert_eq!(count(&server, "FindItem"), 4);
        assert_eq!(vm.state().read(|s| s.shown_month), (2027, 2));
    }

    #[tokio::test]
    async fn moving_the_agenda_into_another_month_reads_that_months_busy_days() {
        // C# reads every month the small month shows, and the small month follows the agenda.
        let server = FakeEwsServer::new();
        let vm = opened(&server, &[planning()]).await;
        server.on("FindItem", &calendar_view(&[planning()]));
        vm.show_month(2026, 12).await;
        let late = event("J", "Ocak toplantısı", at(2027, 1, 27, 10, 0), at(2027, 1, 27, 11, 0));
        server.on("FindItem", &calendar_view(&[])); // the week of 11 January
        server.on("FindItem", &calendar_view(std::slice::from_ref(&late))); // January in the small month
        vm.go_to_day(d(2027, 1, 13)).await;
        assert_eq!(view_bounds(&server), ("2026-12-24T21:00:00Z".to_owned(), "2027-02-14T21:00:00Z".to_owned()));
        assert!(vm.state().read(|s| s.busy_days.contains(&d(2027, 1, 27))));
        vm.go_to_day(d(2026, 12, 16)).await; // December is known: only its week is read
        assert_eq!(count(&server, "FindItem"), 5);
    }

    #[tokio::test]
    async fn the_loaded_range_refreshes_its_busy_days() {
        let server = FakeEwsServer::new();
        let vm = calendar(&server);
        server.on("FindItem", &calendar_view(&[planning()]));
        vm.show_month(2026, 12).await;
        vm.state().update(|s| {
            s.busy_days.insert(d(2026, 12, 17));
        });
        server.on("FindItem", &calendar_view(&[budget()]));
        vm.initialize().await;
        let days: Vec<_> = vm.state().read(|s| s.busy_days.iter().copied().collect());
        assert_eq!(days, [d(2026, 12, 16)]);
    }

    #[tokio::test]
    async fn showing_an_event_goes_to_its_day_and_selects_it() {
        let server = FakeEwsServer::new();
        let vm = opened(&server, &[]).await;
        let later = event("L", "Müşteri", at(2027, 1, 5, 10, 0), at(2027, 1, 5, 11, 0));
        server.on("FindItem", &calendar_view(std::slice::from_ref(&later)));
        server.on("GetItem", &appointment(&later, ""));
        vm.show_event("L", later.start).await;
        vm.state().read(|s| {
            assert_eq!(s.anchor, d(2027, 1, 5));
            assert_eq!(s.shown_month, (2027, 1));
            assert_eq!(s.selected.as_deref(), Some("L"));
            assert_eq!(s.detail.as_ref().map(|d| d.subject()).as_deref(), Some("Müşteri"));
        });
    }

    #[tokio::test]
    async fn a_refused_password_is_told_once_and_nothing_more_is_sent() {
        let server = FakeEwsServer::new();
        let vm = calendar(&server);
        let mut notices = vm.notices();
        server.on_reply("FindItem", FakeReply::Status(401, String::new()));
        vm.initialize().await;
        assert_eq!(notices.try_recv(), Ok(CalendarNotice::PasswordRefused));
        assert_eq!(vm.state().read(|s| s.error_message.clone()).as_deref(), Some(crate::strings::text(crate::strings::S::Mail_PasswordRefused)));
        let sent = server.operations().len();
        vm.background_refresh().await;
        vm.load().await;
        vm.show_month(2027, 1).await;
        assert_eq!(server.operations().len(), sent);
        assert!(notices.try_recv().is_err());
    }

    // C# CalendarSyncTests.

    #[tokio::test]
    async fn an_event_added_elsewhere_shows_up_at_the_next_check() {
        let server = FakeEwsServer::new();
        let vm = opened(&server, &[planning()]).await;
        let coffee = event("C", "Sabah kahvesi", at(2026, 12, 16, 7, 0), at(2026, 12, 16, 7, 30));
        server.on("FindItem", &calendar_view(&[planning(), coffee]));
        vm.background_refresh().await;
        assert_eq!(subjects(&vm), ["Planlama", "Sabah kahvesi"]);
        vm.state().read(|s| {
            assert!(s.days(d(2026, 12, 16)).iter().any(|(_, rows)| rows.contains(&1)));
            assert_eq!(s.redraws, 2); // the grid redraws once
        });
    }

    #[tokio::test]
    async fn nothing_is_redrawn_when_nothing_changed() {
        let server = FakeEwsServer::new();
        let vm = opened(&server, &[planning(), budget()]).await;
        let shown = vm.state().read(|s| s.events.clone());
        server.on("FindItem", &calendar_view(&[planning(), budget()]));
        vm.background_refresh().await;
        assert_eq!(vm.state().read(|s| s.redraws), 1);
        assert_eq!(vm.state().read(|s| s.events.clone()), shown);
    }

    #[tokio::test]
    async fn the_selected_event_stays_selected_with_its_details_when_another_changes() {
        let server = FakeEwsServer::new();
        let vm = opened(&server, &[planning(), budget()]).await;
        server.on("GetItem", &appointment(&planning(), ""));
        vm.select(Some("A")).await;
        let detail = vm.state().read(|s| s.detail.clone());
        assert!(detail.is_some());
        let renamed = CalendarEvent { subject: "Yeni ad".into(), ..budget() };
        server.on("FindItem", &calendar_view(&[planning(), renamed]));
        vm.background_refresh().await;
        assert_eq!(subjects(&vm), ["Planlama", "Yeni ad"]);
        vm.state().read(|s| {
            assert_eq!(s.selected.as_deref(), Some("A"));
            assert_eq!(s.detail, detail);
        });
        assert_eq!(count(&server, "GetItem"), 1); // not read again, so the pane doesn't flicker
    }

    #[tokio::test]
    async fn the_details_come_back_when_the_selected_event_changed() {
        // Windows reads them again when its list dropped the selection while reloading; here the selection stays,
        // and the details are read again when the selected event itself changed elsewhere.
        let server = FakeEwsServer::new();
        let vm = opened(&server, &[planning(), budget()]).await;
        server.on("GetItem", &appointment(&planning(), ""));
        vm.select(Some("A")).await;
        let moved = CalendarEvent { location: "Oda 4".into(), item_id: postaci_ews::model::ItemId::new("A", Some("ck2".into())), ..planning() };
        server.on("FindItem", &calendar_view(std::slice::from_ref(&moved)));
        server.on("GetItem", &appointment(&moved, ""));
        vm.background_refresh().await;
        assert_eq!(count(&server, "GetItem"), 2);
        vm.state().read(|s| {
            assert_eq!(s.selected.as_deref(), Some("A"));
            assert_eq!(s.detail.as_ref().map(|d| d.event().location.clone()).as_deref(), Some("Oda 4"));
        });
    }

    #[tokio::test]
    async fn a_selection_that_is_gone_after_a_reload_closes_the_details() {
        let server = FakeEwsServer::new();
        let vm = opened(&server, &[planning(), budget()]).await;
        server.on("GetItem", &appointment(&planning(), ""));
        vm.select(Some("A")).await;
        server.on("FindItem", &calendar_view(&[budget()]));
        vm.background_refresh().await;
        vm.state().read(|s| assert!(s.selected.is_none() && s.detail.is_none()));
    }

    #[tokio::test]
    async fn nothing_is_read_before_the_calendar_was_opened() {
        let server = FakeEwsServer::new();
        let vm = calendar(&server);
        vm.background_refresh().await;
        assert!(subjects(&vm).is_empty());
        assert!(!vm.concerns_calendar(&[]).await);
        assert!(server.operations().is_empty());
    }

    #[tokio::test]
    async fn a_change_touches_the_calendar_also_before_it_was_opened() {
        let server = FakeEwsServer::new();
        server.on("GetFolder", CALENDAR_FOLDER);
        let vm = calendar(&server);
        let created = |parent: &str| MailboxEvent {
            kind: MailboxEventKind::Created,
            folder_id: None,
            parent_folder_id: Some(parent.into()),
            old_parent_folder_id: None,
        };
        assert!(vm.touches_calendar_folder(&[created("CAL")]).await);
        assert!(!vm.touches_calendar_folder(&[created("INBOX")]).await);
        assert!(vm.touches_calendar_folder(&[]).await);
        assert!(!vm.concerns_calendar(&[created("CAL")]).await, "the page has nothing to refresh");
    }

    #[tokio::test]
    async fn only_changes_in_the_calendar_folder_concern_it() {
        let server = FakeEwsServer::new();
        server.on("GetFolder", CALENDAR_FOLDER);
        let vm = opened(&server, &[]).await;
        let change = |kind, parent: &str, old: Option<&str>| MailboxEvent {
            kind,
            folder_id: None,
            parent_folder_id: Some(parent.into()),
            old_parent_folder_id: old.map(str::to_owned),
        };
        assert!(vm.concerns_calendar(&[change(MailboxEventKind::Created, "CAL", None)]).await);
        assert!(vm.concerns_calendar(&[change(MailboxEventKind::Moved, "INBOX", Some("CAL"))]).await); // moved out of it
        assert!(!vm.concerns_calendar(&[change(MailboxEventKind::NewMail, "INBOX", None)]).await);
        assert!(vm.concerns_calendar(&[]).await); // after a reconnect anything may have changed
        assert_eq!(count(&server, "GetFolder"), 1); // the folder's id is read once
    }

    // C# RemindersTests.

    #[tokio::test]
    async fn the_calendar_offers_to_join_the_meeting_of_the_selected_event() {
        let server = FakeEwsServer::new();
        let sync = CalendarEvent {
            is_meeting: true,
            my_response: ResponseType::Accept,
            organizer: Some(MailboxAddress { name: Some("Elif".into()), address: "elif@sirket.com".into() }),
            ..event("Q", "Hızlı görüşme", at(2026, 12, 16, 11, 0), at(2026, 12, 16, 11, 30))
        };
        let vm = opened(&server, std::slice::from_ref(&sync)).await;
        let body = r#"<t:Body BodyType="HTML">&lt;p&gt;Katılım: &lt;a href="https://jitsi.kuzeylojistik.example/rota-planlama"&gt;bağlantı&lt;/a&gt;&lt;/p&gt;</t:Body>"#;
        server.on("GetItem", &appointment(&sync, body));
        vm.select(Some("Q")).await;
        vm.state().read(|s| {
            let detail = s.detail.as_ref().unwrap();
            assert!(detail.has_join_url());
            assert_eq!(detail.join_url(), Some("https://jitsi.kuzeylojistik.example/rota-planlama"));
        });
    }

    // Writing to the calendar (Stage 4b).

    const UPDATED: &str = r#"<m:UpdateItemResponse><m:ResponseMessages><m:UpdateItemResponseMessage ResponseClass="Success"><m:ResponseCode>NoError</m:ResponseCode><m:Items /></m:UpdateItemResponseMessage></m:ResponseMessages></m:UpdateItemResponse>"#;
    const CREATED: &str = r#"<m:CreateItemResponse><m:ResponseMessages><m:CreateItemResponseMessage ResponseClass="Success"><m:ResponseCode>NoError</m:ResponseCode><m:Items><t:CalendarItem><t:ItemId Id="NEW" ChangeKey="ck" /></t:CalendarItem></m:Items></m:CreateItemResponseMessage></m:ResponseMessages></m:CreateItemResponse>"#;

    fn names_in(request: &postaci_ews::xml::El) -> Vec<String> {
        request.descendants().into_iter().map(|e| e.local().to_owned()).collect()
    }

    #[tokio::test]
    async fn an_update_writes_only_what_changed() {
        let server = FakeEwsServer::new();
        let vm = selected(&server, &[planning()], "A").await;
        let original = vm.state().read(|s| s.detail.clone()).unwrap();
        server.on("UpdateItem", UPDATED);
        let changes = NewAppointment {
            subject: "Planlama (yeni)".into(),
            start: original.event().start,
            end: original.event().end,
            ..NewAppointment::default()
        };

        assert_eq!(vm.update(&original, changes, false, false, false).await, Ok(()));

        let names = names_in(&server.request("UpdateItem"));
        assert!(names.iter().any(|n| n == "Subject"));
        for absent in ["Body", "RequiredAttendees", "Start", "End", "IsAllDayEvent"] {
            assert!(!names.iter().any(|n| n == absent), "{absent}");
        }
        assert_eq!(vm.state().read(|s| s.status_text.clone()), text(S::Calendar_EventUpdated));
    }

    #[tokio::test]
    async fn a_write_waits_for_the_one_under_way() {
        let server = FakeEwsServer::new();
        let vm = opened(&server, &[planning()]).await;
        server.on_reply("CreateItem", FakeReply::After(Duration::from_millis(100), Box::new(FakeReply::Status(200, envelope(CREATED)))));
        server.on("FindItem", &calendar_view(&[planning()]));
        let new = NewAppointment { subject: "Kahve".into(), start: at(2026, 12, 17, 9, 0), end: at(2026, 12, 17, 9, 30), ..NewAppointment::default() };

        let (first, second) = tokio::join!(vm.create(new.clone()), vm.create(new));

        assert!(first.is_ok() != second.is_ok());
        assert_eq!(count(&server, "CreateItem"), 1);
    }

    #[tokio::test]
    async fn a_save_gives_only_its_own_error() {
        let server = FakeEwsServer::new();
        let vm = opened(&server, &[planning()]).await;
        let new = NewAppointment { subject: "Kahve".into(), start: at(2026, 12, 17, 9, 0), end: at(2026, 12, 17, 9, 30), ..NewAppointment::default() };
        // A failed save says its error, the one the page shows.
        server.on_reply("CreateItem", FakeReply::Status(500, String::new()));
        let failed = vm.create(new.clone()).await;
        let shown = vm.state().read(|s| s.error_message.clone());
        assert!(shown.is_some() && failed == Err(shown.clone()), "{failed:?}");

        // One that cannot start (another write under way) has none of its own: not the page's earlier one.
        server.on_reply("CreateItem", FakeReply::After(Duration::from_millis(100), Box::new(FakeReply::Status(200, envelope(CREATED)))));
        server.on("FindItem", &calendar_view(&[planning()]));
        let (first, second) = tokio::join!(vm.create(new.clone()), vm.create(new));
        assert_eq!(first, Ok(()));
        assert_eq!(second, Err(None));
    }

    #[tokio::test]
    async fn availability_asks_for_the_user_first_once() {
        let server = FakeEwsServer::new();
        let vm = calendar(&server);
        server.on(
            "GetUserAvailabilityRequest",
            r#"<m:GetUserAvailabilityResponse><m:FreeBusyResponseArray /></m:GetUserAvailabilityResponse>"#,
        );

        let people = vm.availability(&["Ben@sirket.com".into(), "elif@sirket.com".into()], d(2026, 12, 17)).await;

        assert!(people.is_ok());
        let request = server.request("GetUserAvailabilityRequest");
        let addresses: Vec<String> =
            request.descendants().into_iter().filter(|e| e.local() == "Address").map(|e| e.value()).collect();
        assert_eq!(addresses, ["ben@sirket.com", "elif@sirket.com"]);
    }
}
