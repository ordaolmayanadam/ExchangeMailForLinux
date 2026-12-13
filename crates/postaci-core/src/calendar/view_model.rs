//! The calendar page (C# `CalendarViewModel`): the range shown, its events, the selected one's details, the small
//! month's busy days, and keeping up with changes made elsewhere.

use super::entry::{CalendarDetail, CalendarEntry};
use super::format::{busy_days, TimeStatus};
use super::link::{find_meeting_link, parse_hosts};
use super::month::{first_day_of_week, range_of, CalendarRange};
use super::{day_start, local};
use crate::clock::Zone;
use crate::diagnostics;
use crate::error_text::{describe, kind};
use crate::format::mail_format::{day_range, long_day, month_year};
use crate::mail::main::ConfirmFn;
use crate::mail::undo::UndoOffer;
use crate::model::Model;
use crate::session::MailSession;
use crate::strings::{count, fmt, text, S};
use chrono::{DateTime, Datelike, Days, Months, NaiveDate, Weekday};
use postaci_ews::model::{AttachmentContent, AttachmentInfo, CalendarEvent, CalendarEventDetail, MailboxEvent, Time};
use postaci_ews::EwsError;
use std::collections::{BTreeSet, HashSet};
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex, MutexGuard};
use tokio::sync::broadcast;
use tokio::task::AbortHandle;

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
#[allow(dead_code)] // The undo fields are read by delete and undo (Task 7).
struct Work {
    initialized: bool,
    load_gen: u64,
    detail_gen: u64,
    background_running: bool,
    background_again: bool,
    calendar_folder_id: Option<String>,
    /// Months whose busy days are read or being read.
    months: HashSet<(i32, u32)>,
    undo_id: u64,
    undo: Option<(u64, Undo)>,
    undo_close: Option<AbortHandle>,
    password_told: bool,
}

/// What Undo puts back: an event moved to Deleted Items, by its id there.
#[derive(Debug, Clone)]
#[allow(dead_code)] // Read by `undo` (Task 7).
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
        let reload = self.inner.state.update(|s| {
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
        });
        reload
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
        let status = (!is_series).then(|| {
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
        let Some(first) = NaiveDate::from_ymd_opt(year, month, 1) else { return };
        self.inner.state.update(|s| s.shown_month = (year, month));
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
                    _ => diagnostics::log("Reading the small month's busy days", kind(&e)),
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
        if self.inner.state.read(|s| s.is_loading) {
            return;
        }
        let range = self.inner.state.read(|s| (s.anchor, s.range));
        let generation = self.work().load_gen;
        let (start, _, from, to) = self.bounds();
        let events = match self.inner.session.client.find_appointments(from, to).await {
            Ok(events) => events,
            Err(EwsError::PasswordRefused) => return self.password_refused(),
            Err(e) => return diagnostics::log("Calendar background refresh", kind(&e)),
        };
        // The user moved on (another week, a reload) meanwhile: theirs wins.
        if self.work().load_gen != generation || self.inner.state.read(|s| s.is_loading || (s.anchor, s.range) != range) {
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
        if !self.work().initialized {
            return false;
        }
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
                    diagnostics::log("Calendar folder id", kind(&e));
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

    /// Downloads a file of the meeting invitation.
    pub async fn download_attachment(&self, info: &AttachmentInfo) -> Result<AttachmentContent, EwsError> {
        self.inner.session.client.get_attachment(info).await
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
    use postaci_ews::model::{CalendarEvent, MailboxEventKind, MailboxAddress, ResponseType};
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
        let r = server.requests().into_iter().filter(|r| r.local() == "FindItem").next_back().unwrap();
        let view = r.descendants().into_iter().find(|e| e.local() == "CalendarView").unwrap();
        (view.attr_value("StartDate").unwrap().to_owned(), view.attr_value("EndDate").unwrap().to_owned())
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
}
