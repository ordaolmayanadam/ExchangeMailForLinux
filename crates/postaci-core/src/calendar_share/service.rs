//! Answers what other programs ask of the open mailbox's calendar.

use super::{content, range, ShareError};
use crate::calendar::link::parse_hosts;
use crate::calendar::view_model::CalendarViewModel;
use crate::diagnostics;
use crate::error_text::kind;
use crate::preferences::UserPreferences;
use crate::session::MailSession;
use postaci_ews::model::{ItemId, MailboxEvent, Time};
use postaci_ews::EwsError;
use chrono::NaiveDate;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;
use tokio::sync::Semaphore;
use tokio::time::Instant;

/// How long an answer holds; a change Exchange tells of ends it at once ([`CalendarShare::forget`]).
const KEPT: Duration = Duration::from_secs(60);
/// The longest a caller waits, its turn included.
const WAIT: Duration = Duration::from_secs(20);
/// How often the panel is told to ask again, in case Exchange's own notices do not come.
const REFRESH: Duration = Duration::from_secs(5 * 60);

/// What the panel asks to be shown in the app.
#[derive(Clone, Debug, PartialEq)]
pub enum Shown {
    Event { id: String, start: Time },
    Day(NaiveDate),
}

/// Whom an answer is for: a program cannot be told from another on the bus, so a list is for whoever may read.
type Allowed = fn(&UserPreferences) -> bool;

/// The open mailbox's calendar for other programs. Cloning shares it; it goes with the session.
#[derive(Clone)]
pub struct CalendarShare(Arc<Inner>);

struct Inner {
    session: Arc<MailSession>,
    kept: Mutex<Kept>,
    /// One request at a time, so a program that keeps asking does not hold up the app's own.
    turn: Semaphore,
}

struct Kept {
    answers: Vec<Answer>,
    /// When the answers were last dropped.
    dropped: Instant,
    /// Goes up when the answers are dropped: one still under way is then too old to keep.
    generation: u64,
    /// The events given in lists, with their start. Only these can be asked for one by one: any other id (a message's)
    /// would read something that is not the calendar.
    listed: HashMap<String, Time>,
}

struct Answer {
    range: (Time, Time),
    at: Instant,
    json: String,
    count: usize,
}

impl CalendarShare {
    pub fn new(session: Arc<MailSession>) -> CalendarShare {
        let kept = Kept { answers: Vec::new(), dropped: Instant::now(), generation: 0, listed: HashMap::new() };
        CalendarShare(Arc::new(Inner { session, kept: Mutex::new(kept), turn: Semaphore::new(1) }))
    }

    fn allowed(&self, whom: Allowed) -> bool {
        self.0.session.preferences.read(whom)
    }

    /// Drops what is kept (the calendar changed).
    pub fn forget(&self) {
        let mut kept = self.kept();
        kept.answers.clear();
        kept.dropped = Instant::now();
        kept.generation += 1;
    }

    /// From the app's own poll: every [`REFRESH`], while the panel shows the calendar, drops what is kept. Whether the
    /// panel is to be told. Agents ask when they want to know; nothing is read for them ahead.
    pub fn refresh_due(&self) -> bool {
        let due = self.allowed(|p| p.share_calendar_panel) && self.kept().dropped.elapsed() >= REFRESH;
        if due {
            self.forget();
        }
        due
    }

    /// What to show for a listed event (the panel's click).
    pub fn shown_event(&self, id: &str) -> Result<Shown, ShareError> {
        self.panel()?;
        let start = self.kept().listed.get(id).copied().ok_or(ShareError::NotFound)?;
        Ok(Shown::Event { id: id.to_owned(), start })
    }

    /// What to show for a day.
    pub fn shown_day(&self, day: &str) -> Result<Shown, ShareError> {
        self.panel()?;
        range::day(day).map(Shown::Day)
    }

    fn panel(&self) -> Result<(), ShareError> {
        if self.allowed(|p| p.share_calendar_panel) { Ok(()) } else { Err(ShareError::Disabled) }
    }

    /// Exchange told of changes in the mailbox: drops what is kept when they are in the calendar. Whether the others are
    /// to be told.
    pub async fn mailbox_changed(&self, calendar: &CalendarViewModel, events: &[MailboxEvent]) -> bool {
        if !self.allowed(UserPreferences::shares_calendar) {
            // Not asked which folder it was; turned on again, the old answers must not come back.
            self.forget();
            return false;
        }
        let touched = calendar.touches_calendar_folder(events).await;
        if touched {
            self.forget();
        }
        touched
    }

    /// The events overlapping `[start, end)` as [`content::list`] gives them; `start` and `end` as [`range::parse`]
    /// reads them.
    pub async fn list(&self, start: &str, end: &str) -> Result<String, ShareError> {
        let answer = self.answer(UserPreferences::shares_calendar, self.listing(start, end)).await;
        let detail = match &answer {
            Ok((_, count)) => format!("list, {count} events"),
            Err(e) => format!("list, {}", e.name()),
        };
        diagnostics::log("Calendar shared", &detail);
        answer.map(|(json, _)| json)
    }

    /// A listed event's details as [`content::detail`] gives them; only for agents.
    pub async fn detail(&self, id: &str) -> Result<String, ShareError> {
        let answer = self.answer(|p| p.share_calendar_agents, self.details(id)).await;
        diagnostics::log("Calendar shared", &answer.as_ref().map_or_else(|e| format!("detail, {}", e.name()), |_| "detail".to_owned()));
        answer
    }

    fn kept(&self) -> MutexGuard<'_, Kept> {
        self.0.kept.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Runs the question while `whom` is allowed, for at most [`WAIT`]; turned off meanwhile, its answer is not given.
    async fn answer<T>(&self, whom: Allowed, question: impl Future<Output = Result<T, ShareError>>) -> Result<T, ShareError> {
        if !self.allowed(whom) {
            return Err(ShareError::Disabled);
        }
        let answer = tokio::time::timeout(WAIT, question).await.unwrap_or(Err(ShareError::Offline));
        if self.allowed(whom) { answer } else { Err(ShareError::Disabled) }
    }

    async fn listing(&self, start: &str, end: &str) -> Result<(String, usize), ShareError> {
        let zone = self.0.session.clock.now().timezone();
        let range = range::parse(start, end, zone)?;
        if let Some(answer) = self.kept_answer(range) {
            return Ok(answer);
        }
        let _turn = self.0.turn.acquire().await.map_err(|_| ShareError::Offline)?;
        // The one before may have asked the same.
        if let Some(answer) = self.kept_answer(range) {
            return Ok(answer);
        }
        let generation = self.kept().generation;
        let events = self.0.session.client.find_appointments(range.0, range.1).await.map_err(|e| self.refused("list", &e))?;
        let json = content::list(&events, zone);
        let mut kept = self.kept();
        kept.listed.extend(events.iter().map(|e| (e.item_id.id.clone(), e.start)));
        if kept.generation == generation {
            kept.answers.retain(|a| a.at.elapsed() < KEPT);
            kept.answers.push(Answer { range, at: Instant::now(), json: json.clone(), count: events.len() });
        }
        Ok((json, events.len()))
    }

    fn kept_answer(&self, range: (Time, Time)) -> Option<(String, usize)> {
        self.kept().answers.iter().find(|a| a.range == range && a.at.elapsed() < KEPT).map(|a| (a.json.clone(), a.count))
    }

    async fn details(&self, id: &str) -> Result<String, ShareError> {
        if !self.kept().listed.contains_key(id) {
            return Err(ShareError::NotFound);
        }
        let _turn = self.0.turn.acquire().await.map_err(|_| ShareError::Offline)?;
        let session = &self.0.session;
        let detail = session.client.get_appointment(&ItemId::new(id, None)).await.map_err(|e| self.refused("detail", &e))?;
        let hosts = parse_hosts(&session.preferences.read(|p| p.meeting_hosts.clone()));
        Ok(content::detail(&detail, &hosts, session.clock.now().timezone()))
    }

    /// What the caller is told of an Exchange error; the log has its kind.
    fn refused(&self, operation: &str, e: &EwsError) -> ShareError {
        if e.response_code() == Some("ErrorItemNotFound") {
            return ShareError::NotFound;
        }
        diagnostics::log(&format!("Calendar shared: {operation}"), &kind(e));
        match e {
            // The mailbox is no longer open to us: nor is what was read of it.
            EwsError::PasswordRefused => {
                self.forget();
                ShareError::SignedOut
            }
            _ => ShareError::Offline,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calendar::fixtures::{appointment, at, calendar_view, event};
    use crate::clock::Clock;
    use crate::settings::AccountSettings;
    use postaci_ews::model::MailboxEventKind;
    use postaci_ews::fake::{FakeEwsServer, FakeReply};

    fn share(server: &FakeEwsServer) -> (CalendarShare, Arc<MailSession>) {
        let preferences = UserPreferences { share_calendar_agents: true, ..UserPreferences::default() };
        let session = Arc::new(MailSession::new(server.client(), AccountSettings::default(), preferences, Clock::fixed(at(2026, 12, 22, 9, 0))));
        (CalendarShare::new(session.clone()), session)
    }

    fn planning() -> postaci_ews::model::CalendarEvent {
        event("E1", "Planlama", at(2026, 12, 22, 14, 0), at(2026, 12, 22, 15, 0))
    }

    const DAY: (&str, &str) = ("2026-12-22", "2026-12-23");

    #[tokio::test]
    async fn nothing_is_given_or_asked_while_it_is_off() {
        let server = FakeEwsServer::new();
        server.on("FindItem", &calendar_view(&[planning()]));
        let (share, session) = share(&server);
        session.preferences.update(|p| p.share_calendar_agents = false);
        assert_eq!(share.list(DAY.0, DAY.1).await, Err(ShareError::Disabled));
        assert_eq!(share.detail("E1").await, Err(ShareError::Disabled));
        assert!(server.operations().is_empty());

        // Turned off with an answer at hand: not given either.
        session.preferences.update(|p| p.share_calendar_agents = true);
        assert!(share.list(DAY.0, DAY.1).await.unwrap().contains("Planlama"));
        session.preferences.update(|p| p.share_calendar_agents = false);
        assert_eq!(share.list(DAY.0, DAY.1).await, Err(ShareError::Disabled));
    }

    #[tokio::test]
    async fn the_list_is_for_agents_and_the_panel_and_details_only_for_agents() {
        for (agents, panel) in [(false, false), (true, false), (false, true), (true, true)] {
            let server = FakeEwsServer::new();
            server.on("FindItem", &calendar_view(&[planning()]));
            server.on("GetItem", &appointment(&planning(), ""));
            let (share, session) = share(&server);
            session.preferences.update(|p| (p.share_calendar_agents, p.share_calendar_panel) = (agents, panel));
            assert_eq!(share.list(DAY.0, DAY.1).await.is_ok(), agents || panel, "{agents} {panel}");
            assert_eq!(share.detail("E1").await.is_ok(), agents, "{agents} {panel}");
        }
    }

    #[tokio::test]
    async fn the_panel_shows_listed_events_and_days_in_the_app() {
        let server = FakeEwsServer::new();
        server.on("FindItem", &calendar_view(&[planning()]));
        let (share, session) = share(&server);
        share.list(DAY.0, DAY.1).await.unwrap();
        assert_eq!(share.shown_event("E1"), Err(ShareError::Disabled), "only agents are allowed");
        assert_eq!(share.shown_day("2026-12-22"), Err(ShareError::Disabled));
        session.preferences.update(|p| p.share_calendar_panel = true);
        assert_eq!(share.shown_event("E1"), Ok(Shown::Event { id: "E1".into(), start: at(2026, 12, 22, 14, 0) }));
        assert_eq!(share.shown_event("AN-EMAIL"), Err(ShareError::NotFound));
        assert_eq!(share.shown_day("2026-12-22"), Ok(Shown::Day(NaiveDate::from_ymd_opt(2026, 12, 22).unwrap())));
        assert_eq!(share.shown_day("22 Aralık"), Err(ShareError::InvalidRange));
    }

    #[tokio::test(start_paused = true)]
    async fn the_poll_refreshes_the_panel_every_five_minutes_and_never_for_agents() {
        let server = FakeEwsServer::new();
        let (share, session) = share(&server);
        tokio::time::advance(REFRESH).await;
        assert!(!share.refresh_due(), "agents ask by themselves");
        session.preferences.update(|p| p.share_calendar_panel = true);
        assert!(share.refresh_due());
        tokio::time::advance(Duration::from_secs(60)).await;
        assert!(!share.refresh_due(), "told a minute ago");
        tokio::time::advance(Duration::from_secs(200)).await;
        share.forget(); // Exchange told of a change
        tokio::time::advance(Duration::from_secs(100)).await;
        assert!(!share.refresh_due());
        tokio::time::advance(REFRESH).await;
        assert!(share.refresh_due());
    }

    #[tokio::test(start_paused = true)]
    async fn an_answer_under_way_is_not_given_once_it_is_turned_off() {
        let server = FakeEwsServer::new();
        let body = postaci_ews::fake::envelope(&calendar_view(&[planning()]));
        server.on_reply("FindItem", FakeReply::After(Duration::from_secs(5), Box::new(FakeReply::Status(200, body))));
        let (share, session) = share(&server);
        let asked = tokio::spawn(async move { share.list(DAY.0, DAY.1).await });
        tokio::time::sleep(Duration::from_secs(1)).await;
        session.preferences.update(|p| p.share_calendar_agents = false);
        assert_eq!(asked.await.unwrap(), Err(ShareError::Disabled));
    }

    #[tokio::test(start_paused = true)]
    async fn an_answer_holds_for_a_minute_or_until_the_calendar_changes() {
        let server = FakeEwsServer::new();
        for _ in 0..4 {
            server.on("FindItem", &calendar_view(&[planning()]));
        }
        let (share, _) = share(&server);
        let asked = || server.operations().len();
        share.list(DAY.0, DAY.1).await.unwrap();
        share.list(" 2026-12-22", "2026-12-23T00:00:00+03:00").await.unwrap();
        assert_eq!(asked(), 1, "the same range, however it is written");
        share.list("2026-12-22", "2026-12-24").await.unwrap();
        assert_eq!(asked(), 2, "another range");
        share.forget();
        share.list(DAY.0, DAY.1).await.unwrap();
        assert_eq!(asked(), 3, "the calendar changed");
        tokio::time::advance(KEPT + Duration::from_secs(1)).await;
        share.list(DAY.0, DAY.1).await.unwrap();
        assert_eq!(asked(), 4, "a minute later");
    }

    #[tokio::test(start_paused = true)]
    async fn an_answer_read_before_a_change_is_not_kept() {
        let server = FakeEwsServer::new();
        let body = postaci_ews::fake::envelope(&calendar_view(&[planning()]));
        server.on_reply("FindItem", FakeReply::After(Duration::from_secs(5), Box::new(FakeReply::Status(200, body))));
        server.on("FindItem", &calendar_view(&[]));
        let (share, _) = share(&server);
        let first = share.clone();
        let asked = tokio::spawn(async move { first.list(DAY.0, DAY.1).await });
        tokio::time::sleep(Duration::from_secs(1)).await;
        share.forget();
        assert!(asked.await.unwrap().is_ok());
        assert!(!share.list(DAY.0, DAY.1).await.unwrap().contains("Planlama"));
    }

    #[tokio::test]
    async fn the_same_question_twice_at_once_is_asked_once() {
        let server = FakeEwsServer::new();
        server.on("FindItem", &calendar_view(&[planning()]));
        let (share, _) = share(&server);
        let (a, b) = tokio::join!(share.list(DAY.0, DAY.1), share.list(DAY.0, DAY.1));
        assert_eq!(a, b);
        assert!(a.unwrap().contains("Planlama"));
        assert_eq!(server.operations().len(), 1);
    }

    #[tokio::test]
    async fn only_a_listed_events_details_are_read() {
        let server = FakeEwsServer::new();
        server.on("FindItem", &calendar_view(&[planning()]));
        server.on("GetItem", &appointment(&planning(), "<t:Body BodyType=\"Text\">Gündem</t:Body>"));
        let (share, _) = share(&server);
        assert_eq!(share.detail("E1").await, Err(ShareError::NotFound), "not listed yet");
        assert!(server.operations().is_empty());
        share.list(DAY.0, DAY.1).await.unwrap();
        assert_eq!(share.detail("AN-EMAIL").await, Err(ShareError::NotFound));
        // Still known after the calendar changed.
        share.forget();
        assert!(share.detail("E1").await.unwrap().contains("Gündem"));
        assert_eq!(server.operations(), ["FindItem", "GetItem"]);
    }

    #[tokio::test]
    async fn an_event_deleted_meanwhile_is_not_found() {
        let server = FakeEwsServer::new();
        server.on("FindItem", &calendar_view(&[planning()]));
        server.on(
            "GetItem",
            r#"<m:GetItemResponse><m:ResponseMessages><m:GetItemResponseMessage ResponseClass="Error"><m:MessageText>gone</m:MessageText><m:ResponseCode>ErrorItemNotFound</m:ResponseCode></m:GetItemResponseMessage></m:ResponseMessages></m:GetItemResponse>"#,
        );
        let (share, _) = share(&server);
        share.list(DAY.0, DAY.1).await.unwrap();
        assert_eq!(share.detail("E1").await, Err(ShareError::NotFound));
    }

    #[tokio::test]
    async fn a_bad_range_is_refused_without_asking() {
        let server = FakeEwsServer::new();
        let (share, _) = share(&server);
        assert_eq!(share.list("2026-12-22", "2026-12-21").await, Err(ShareError::InvalidRange));
        assert!(server.operations().is_empty());
    }

    #[tokio::test]
    async fn after_a_refused_password_nothing_is_sent() {
        let server = FakeEwsServer::new();
        server.on_reply("FindItem", FakeReply::Status(401, String::new()));
        let (share, _) = share(&server);
        assert_eq!(share.list(DAY.0, DAY.1).await, Err(ShareError::SignedOut));
        let sent = server.operations().len();
        assert_eq!(share.list(DAY.0, DAY.1).await, Err(ShareError::SignedOut));
        assert_eq!(server.operations().len(), sent);
    }

    #[tokio::test]
    async fn a_refused_password_ends_what_is_kept_too() {
        let server = FakeEwsServer::new();
        server.on("FindItem", &calendar_view(&[planning()]));
        server.on_reply("FindItem", FakeReply::Status(401, String::new()));
        let (share, _) = share(&server);
        share.list(DAY.0, DAY.1).await.unwrap();
        assert_eq!(share.list("2026-12-23", "2026-12-24").await, Err(ShareError::SignedOut));
        assert_eq!(share.list(DAY.0, DAY.1).await, Err(ShareError::SignedOut));
    }

    #[tokio::test]
    async fn a_change_in_the_calendar_ends_what_is_kept_also_while_it_is_off() {
        let server = FakeEwsServer::new();
        for _ in 0..3 {
            server.on("FindItem", &calendar_view(&[planning()]));
        }
        server.on(
            "GetFolder",
            r#"<m:GetFolderResponse><m:ResponseMessages><m:GetFolderResponseMessage ResponseClass="Success"><m:ResponseCode>NoError</m:ResponseCode><m:Folders><t:CalendarFolder><t:FolderId Id="CAL" /></t:CalendarFolder></m:Folders></m:GetFolderResponseMessage></m:ResponseMessages></m:GetFolderResponse>"#,
        );
        let (share, session) = share(&server);
        let calendar = CalendarViewModel::new(session.clone());
        let change = |parent: &str| {
            [MailboxEvent { kind: MailboxEventKind::Created, folder_id: None, parent_folder_id: Some(parent.into()), old_parent_folder_id: None }]
        };
        let reads = || server.operations().iter().filter(|o| *o == "FindItem").count();
        share.list(DAY.0, DAY.1).await.unwrap();
        assert!(!share.mailbox_changed(&calendar, &change("INBOX")).await);
        share.list(DAY.0, DAY.1).await.unwrap();
        assert_eq!(reads(), 1, "mail does not concern it");
        assert!(share.mailbox_changed(&calendar, &change("CAL")).await, "others are told");
        share.list(DAY.0, DAY.1).await.unwrap();
        assert_eq!(reads(), 2);

        session.preferences.update(|p| p.share_calendar_agents = false);
        assert!(!share.mailbox_changed(&calendar, &change("CAL")).await, "nothing to tell while it is off");
        session.preferences.update(|p| p.share_calendar_agents = true);
        share.list(DAY.0, DAY.1).await.unwrap();
        assert_eq!(reads(), 3, "turned on again, not the answer from before the change");
    }

    #[tokio::test(start_paused = true)]
    async fn a_server_that_does_not_answer_is_not_waited_for_long() {
        let server = FakeEwsServer::new();
        server.on_reply("FindItem", FakeReply::Never);
        server.on("FindItem", &calendar_view(&[planning()]));
        let (share, _) = share(&server);
        let started = Instant::now();
        assert_eq!(share.list(DAY.0, DAY.1).await, Err(ShareError::Offline));
        assert_eq!(started.elapsed().as_secs(), WAIT.as_secs());
        assert!(share.list(DAY.0, DAY.1).await.is_ok(), "the next one gets its turn");
    }

    #[tokio::test]
    async fn the_log_has_counts_and_no_content() {
        let server = FakeEwsServer::new();
        server.on("FindItem", &calendar_view(&[planning()]));
        server.on("GetItem", &appointment(&planning(), ""));
        let (share, _) = share(&server);
        diagnostics::take_test_lines();
        share.list(DAY.0, DAY.1).await.unwrap();
        share.detail("E1").await.unwrap();
        let _ = share.detail("AN-EMAIL").await;
        assert_eq!(
            diagnostics::take_test_lines(),
            ["Calendar shared: list, 1 events", "Calendar shared: detail", "Calendar shared: detail, NotFound"]
        );
    }
}
