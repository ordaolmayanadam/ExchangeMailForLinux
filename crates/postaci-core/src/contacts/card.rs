//! The small card shown for a sender or recipient (C# `PersonCardViewModel`): the directory entry, the chain of
//! managers above it (top first) and its direct reports; for a person also today's free/busy, their automatic reply and
//! their latest messages, for a distribution list its members; for someone outside the company what your contacts have.
//! Everything comes from the user's own Exchange server.

use super::day_strip::DayStrip;
use super::text::organization;
use crate::calendar::day_start;
use crate::calendar::format::AttendanceKind;
use crate::diagnostics;
use crate::error_text::{describe, kind};
use crate::format::culture;
use crate::format::mail_format::{date_time, short_time};
use crate::mail::search;
use crate::message_html::html_to_plain_text;
use crate::model::Model;
use crate::session::MailSession;
use crate::strings::{fmt, text, S};
use postaci_ews::model::{
    AutomaticReply, BusyInterval, ContactInfo, DirectoryPerson, DistributionListMember, DistributionListMembers, FreeBusyStatus,
    MailSummary, MailboxAddress, Time,
};
use chrono::NaiveDateTime;
use std::collections::HashSet;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

/// Stops at the top of the organization, or after this many levels if the directory has a loop.
pub const MAX_MANAGER_LEVELS: usize = 10;

/// A distribution list's card lists this many members; a line counts the rest.
pub const SHOWN_MEMBERS: usize = 100;

/// The card shows this many of the person's latest messages.
pub const RECENT_MAIL: usize = 3;

/// What a card looks for besides the person, by where it opens.
#[derive(Debug, Clone, PartialEq)]
pub struct CardOptions {
    /// The folders the person's latest messages are looked for in; without any the card shows no messages.
    pub mail_folders: Vec<String>,
    /// The message the card opens from, left out of the latest ones.
    pub except_message: Option<String>,
    /// Someone not in the directory is looked for in your contacts (not where those are shown already).
    pub looks_in_contacts: bool,
}

impl Default for CardOptions {
    fn default() -> CardOptions {
        CardOptions { mail_folders: Vec::new(), except_message: None, looks_in_contacts: true }
    }
}

/// What the card shows.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PersonCardState {
    /// The address that was clicked, shown while loading and when it is not in the directory.
    pub address: Option<MailboxAddress>,
    pub person: Option<DirectoryPerson>,
    /// Your own contact for someone who is not in the directory.
    pub contact: Option<ContactInfo>,
    /// Managers from the top of the organization down to the person's own manager.
    pub managers: Vec<DirectoryPerson>,
    /// "Busy now · free after 15:00" and its color, from today's free/busy; none when unknown.
    pub today: Option<(AttendanceKind, String)>,
    /// The same day as a strip; none when unknown or the day is over.
    pub today_strip: Option<DayStrip>,
    /// The automatic reply a message would get now.
    pub automatic_reply: Option<AutomaticReply>,
    /// When it stops, on the session's clock.
    pub automatic_reply_until: Option<NaiveDateTime>,
    /// A distribution list's members, once loaded.
    pub members: Option<DistributionListMembers>,
    /// The person's latest messages, newest first.
    pub recent_mail: Vec<MailSummary>,
    /// They are on their way; the card does not wait for them.
    pub is_loading_recent_mail: bool,
    pub is_loading: bool,
    pub is_loading_managers: bool,
    /// Today's free/busy is on its way: the card keeps its status line's place meanwhile.
    pub is_loading_today: bool,
    pub is_loading_members: bool,
    /// The automatic reply is on its way.
    pub is_loading_reply: bool,
    pub error_message: Option<String>,
}

impl PersonCardState {
    /// Every part is in (or failed): the window shows the card then, or after a moment at most, so it does not grow
    /// and move as its parts come in one by one. The latest messages are not waited for: a search may take long.
    pub fn is_settled(&self) -> bool {
        !(self.is_loading || self.is_loading_managers || self.is_loading_today || self.is_loading_reply || self.is_loading_members)
    }

    pub fn is_in_directory(&self) -> bool {
        self.person.is_some()
    }

    /// The job title, the card's second line.
    pub fn title(&self) -> String {
        match (&self.person, &self.contact) {
            (Some(p), _) => p.job_title.clone(),
            (None, Some(c)) => c.job_title.clone(),
            _ => None,
        }
        .unwrap_or_default()
    }

    /// "Department · Company", whichever are known: the line under the title.
    pub fn organization(&self) -> String {
        match (&self.person, &self.contact) {
            (Some(p), _) => organization(p.department.as_deref(), p.company.as_deref()),
            (None, Some(c)) => organization(c.department.as_deref(), c.company.as_deref()),
            _ => String::new(),
        }
    }

    /// "Otomatik yanıt · 5.12.2026 20:00 tarihine kadar", or without an end "Otomatik yanıt".
    pub fn automatic_reply_title(&self) -> String {
        match self.automatic_reply_until {
            Some(end) => fmt(S::Person_AutomaticReplyUntil, &[&date_time(end)]),
            None => text(S::Person_AutomaticReply).to_owned(),
        }
    }

    /// The reply as plain text (Exchange gives the HTML the person wrote).
    pub fn automatic_reply_text(&self) -> String {
        self.automatic_reply.as_ref().map(|r| html_to_plain_text(&r.message)).unwrap_or_default()
    }

    /// Looked up, and the directory has no entry: someone outside the company.
    pub fn shows_not_in_directory(&self) -> bool {
        self.address.is_some() && !self.is_loading && self.error_message.is_none() && self.person.is_none()
    }

    /// The members the card lists: groups first, then by name, at most [`SHOWN_MEMBERS`].
    pub fn shown_members(&self) -> Vec<&DistributionListMember> {
        let Some(list) = &self.members else { return Vec::new() };
        let culture = culture();
        let mut members: Vec<&DistributionListMember> = list.members.iter().collect();
        members.sort_by(|a, b| b.is_group.cmp(&a.is_group).then_with(|| culture.compare_text(a.address.display(), b.address.display())));
        members.truncate(SHOWN_MEMBERS);
        members
    }

    /// "ve 150 üye daha" under the list when it has more members than it shows.
    pub fn more_members(&self) -> Option<String> {
        let list = self.members.as_ref()?;
        let hidden = i64::from(list.total_count) - list.members.len().min(SHOWN_MEMBERS) as i64;
        (hidden > 0).then(|| fmt(S::Person_MoreMembers, &[&hidden.to_string()]))
    }
}

/// The person card: loads a sender's or recipient's directory entry and what goes with it.
#[derive(Clone)]
pub struct PersonCardViewModel {
    inner: Arc<Inner>,
}

struct Inner {
    session: Arc<MailSession>,
    state: Model<PersonCardState>,
    /// The newest load; an older one's answers are dropped.
    generation: AtomicU64,
}

impl PersonCardViewModel {
    pub fn new(session: Arc<MailSession>) -> PersonCardViewModel {
        PersonCardViewModel {
            inner: Arc::new(Inner { session, state: Model::new(PersonCardState::default()), generation: AtomicU64::new(0) }),
        }
    }

    pub fn state(&self) -> &Model<PersonCardState> {
        &self.inner.state
    }

    pub fn session(&self) -> &Arc<MailSession> {
        &self.inner.session
    }

    /// The card closed: nothing of it shows when it opens again, even for the same person.
    pub fn clear(&self) {
        self.inner.generation.fetch_add(1, Ordering::SeqCst);
        self.inner.state.update(|s| *s = PersonCardState::default());
    }

    fn is_current(&self, generation: u64) -> bool {
        self.inner.generation.load(Ordering::SeqCst) == generation
    }

    /// Writes to the card unless a newer load has started since.
    fn update(&self, generation: u64, f: impl FnOnce(&mut PersonCardState)) {
        self.inner.state.update(|s| {
            if self.is_current(generation) {
                f(s);
            }
        });
    }

    /// [`load_with`](Self::load_with) without messages, for the windows that only show who it is.
    pub async fn load(&self, address: MailboxAddress) {
        self.load_with(address, CardOptions::default()).await;
    }

    /// Shows `address`: its directory entry first, then (alongside each other) the manager chain, today and the
    /// automatic reply; for a distribution list its members; for someone outside the company your own contact. The
    /// latest messages are looked for meanwhile.
    pub async fn load_with(&self, address: MailboxAddress, options: CardOptions) {
        let generation = self.inner.generation.fetch_add(1, Ordering::SeqCst) + 1;
        let me = self.inner.session.account.email.trim();
        let own = address.address.trim().eq_ignore_ascii_case(me);
        let query = search::from(&address.address).filter(|_| !own && !options.mail_folders.is_empty());
        self.inner.state.update(|s| {
            *s = PersonCardState {
                address: Some(address.clone()),
                is_loading: true,
                is_loading_recent_mail: query.is_some(),
                ..PersonCardState::default()
            };
        });
        tokio::join!(self.load_person(generation, &address, options.looks_in_contacts), async {
            if let Some(query) = query {
                self.load_recent_mail(generation, &query, &options).await;
            }
        });
    }

    async fn load_person(&self, generation: u64, address: &MailboxAddress, looks_in_contacts: bool) {
        let key = if address.address.trim().is_empty() { address.display().to_owned() } else { address.address.clone() };
        let person = match self.inner.session.client.get_directory_person(&key).await {
            Ok(person) => person,
            Err(e) => {
                diagnostics::log("Person card", &kind(&e));
                self.update(generation, |s| {
                    s.is_loading = false;
                    s.error_message = Some(fmt(S::Person_LoadFailed, &[&describe(&e)]));
                });
                return;
            }
        };
        let Some(person) = person else {
            // Outside the company: the directory, free/busy and MailTips know nothing; your contacts may.
            let contact = if looks_in_contacts && self.is_current(generation) { self.find_contact(&address.address).await } else { None };
            self.update(generation, |s| {
                s.contact = contact;
                s.is_loading = false;
            });
            return;
        };
        let list = person.is_distribution_list.then(|| person.email.clone()).flatten();
        let is_list = person.is_distribution_list;
        let email = person.email.clone();
        self.update(generation, |s| {
            s.is_loading = false;
            s.is_loading_members = list.is_some();
            s.is_loading_managers = !is_list;
            s.is_loading_today = !is_list && email.is_some();
            s.is_loading_reply = !is_list && email.is_some();
            s.person = Some(person.clone());
        });
        if is_list {
            if let Some(list) = list {
                self.load_members(generation, &list).await;
            }
            return;
        }
        tokio::join!(self.load_managers(generation, &person), self.load_today(generation, &person), self.load_automatic_reply(generation, &person));
    }

    async fn find_contact(&self, address: &str) -> Option<ContactInfo> {
        if !address.contains('@') {
            return None;
        }
        self.inner.session.client.find_contact_by_address(address).await.unwrap_or_else(|e| {
            diagnostics::log("Person card contact", &kind(&e)); // the card still shows the address
            None
        })
    }

    async fn load_recent_mail(&self, generation: u64, query: &str, options: &CardOptions) {
        let client = &self.inner.session.client;
        // One more than shown, for the open message left out.
        let size = RECENT_MAIL as i32 + 1;
        let mut searches = tokio::task::JoinSet::new();
        for folder in &options.mail_folders {
            let (client, folder, query) = (client.clone(), folder.clone(), query.to_owned());
            searches.spawn(async move { client.find_items(&folder, 0, size, Some(&query)).await });
        }
        let mut mail: Vec<MailSummary> = Vec::new();
        while let Some(found) = searches.join_next().await {
            match found {
                Ok(Ok(page)) => mail.extend(page.items),
                Ok(Err(e)) => diagnostics::log("Person card messages", &kind(&e)), // the other folder's still show
                Err(_) => {}
            }
        }
        mail.retain(|m| options.except_message.as_deref() != Some(m.item_id.id.as_str()));
        mail.sort_by_key(|m| std::cmp::Reverse(m.received));
        mail.truncate(RECENT_MAIL);
        self.update(generation, |s| {
            s.recent_mail = mail;
            s.is_loading_recent_mail = false;
        });
    }

    async fn load_members(&self, generation: u64, list: &str) {
        let result = self.inner.session.client.expand_distribution_list(list).await;
        if let Err(e) = &result {
            diagnostics::log("Distribution list members", &kind(e)); // the card still shows the list itself
        }
        self.update(generation, |s| {
            s.is_loading_members = false;
            s.members = result.ok();
        });
    }

    async fn load_managers(&self, generation: u64, person: &DirectoryPerson) {
        let mut chain: Vec<DirectoryPerson> = Vec::new();
        let mut seen: HashSet<String> = HashSet::from([person.email.clone().unwrap_or_else(|| person.display_name.clone()).to_lowercase()]);
        let mut current = person.clone();
        while chain.len() < MAX_MANAGER_LEVELS
            && let Some(key) = manager_key(&current)
            && seen.insert(key.to_lowercase())
        {
            match self.inner.session.client.get_directory_person(&key).await {
                Ok(Some(manager)) if self.is_current(generation) => {
                    chain.insert(0, manager.clone());
                    current = manager;
                }
                Ok(_) => break,
                Err(e) => {
                    diagnostics::log("Person card managers", &kind(&e));
                    break;
                }
            }
        }
        // The whole chain at once: shown level by level, it grew a row at a time and pushed the card down each time.
        self.update(generation, |s| {
            s.managers = chain;
            s.is_loading_managers = false;
        });
    }

    async fn load_today(&self, generation: u64, person: &DirectoryPerson) {
        let Some(email) = person.email.clone() else { return };
        let now = self.inner.session.clock.now();
        let zone = now.timezone();
        let start = day_start(now.date_naive(), zone);
        let end = day_start(now.date_naive() + chrono::Days::new(1), zone);
        let today = match self.inner.session.client.get_availability(&[email], start, end).await {
            Ok(answers) => match answers.into_iter().next() {
                Some(a) if a.error.is_none() => {
                    let now = now.fixed_offset();
                    Some((today_status_kind(&a.busy, now), today_status_text(&a.busy, now, end), DayStrip::of(&a.busy, now)))
                }
                Some(_) => {
                    // The server answered for the request but not for this person (no access, unknown mailbox).
                    diagnostics::log("Person card free/busy", "no answer for the person");
                    None
                }
                None => None,
            },
            Err(e) => {
                diagnostics::log("Person card free/busy", &kind(&e));
                None
            }
        };
        self.update(generation, |s| {
            if let Some((kind, status, strip)) = today {
                s.today = Some((kind, status));
                s.today_strip = strip;
            }
            s.is_loading_today = false;
        });
    }

    async fn load_automatic_reply(&self, generation: u64, person: &DirectoryPerson) {
        let me = self.inner.session.account.email.trim().to_owned();
        let Some(email) = person.email.as_deref() else { return };
        if me.is_empty() {
            self.update(generation, |s| s.is_loading_reply = false);
            return;
        }
        match self.inner.session.client.get_automatic_reply(&me, email).await {
            Ok(reply) => {
                let zone = self.inner.session.clock.now().timezone();
                let until = reply.as_ref().and_then(|r| r.end).map(|end| end.with_timezone(&zone).naive_local());
                self.update(generation, |s| {
                    s.automatic_reply = reply;
                    s.automatic_reply_until = until;
                    s.is_loading_reply = false;
                });
            }
            Err(e) => {
                diagnostics::log("Person card automatic reply", &kind(&e));
                self.update(generation, |s| s.is_loading_reply = false);
            }
        }
    }
}

/// The manager's SMTP address when known (exact), otherwise the name the directory gives.
fn manager_key(p: &DirectoryPerson) -> Option<String> {
    match &p.manager_email {
        Some(email) if email.contains('@') => Some(email.clone()),
        _ => p.manager_name.clone().filter(|n| !n.trim().is_empty()),
    }
}

fn counts(status: FreeBusyStatus) -> bool {
    matches!(status, FreeBusyStatus::Busy | FreeBusyStatus::Tentative | FreeBusyStatus::OOF)
}

/// Today at a glance from the free/busy blocks: busy or out of office now and until when (back-to-back blocks count
/// as one stretch), otherwise the next meeting or absence today. Tentative counts as busy; working elsewhere as
/// available. Times are on `now`'s clock.
pub fn today_status_text(busy: &[BusyInterval], now: Time, day_end: Time) -> String {
    let time = |t: Time| short_time(culture(), t.with_timezone(now.offset()).naive_local());
    let mut ahead: Vec<&BusyInterval> = busy.iter().filter(|b| b.end > now && b.start < day_end && counts(b.status)).collect();
    ahead.sort_by_key(|b| b.start);
    let current: Vec<&&BusyInterval> = ahead.iter().filter(|b| b.start <= now).collect();
    if let Some(mut end) = current.iter().map(|b| b.end).max() {
        let away = current.iter().any(|b| b.status == FreeBusyStatus::OOF);
        for b in &ahead {
            if b.start <= end && b.end > end {
                end = b.end;
            }
        }
        if end >= day_end {
            return text(if away { S::Person_OofToday } else { S::Person_BusyRestOfDay }).to_owned();
        }
        return fmt(if away { S::Person_OofUntil } else { S::Person_BusyUntil }, &[&time(end)]);
    }
    match ahead.first() {
        Some(next) => {
            fmt(if next.status == FreeBusyStatus::OOF { S::Person_FreeThenOof } else { S::Person_FreeThenMeeting }, &[&time(next.start)])
        }
        None => text(S::Person_FreeRestOfDay).to_owned(),
    }
}

/// How [`today_status_text`] is colored: by what the person is doing now. Away (out of office) is gray, a tentative
/// block yellow, any other block red; free now is green, even with a meeting later.
pub fn today_status_kind(busy: &[BusyInterval], now: Time) -> AttendanceKind {
    let current: Vec<&BusyInterval> = busy.iter().filter(|b| b.start <= now && b.end > now && counts(b.status)).collect();
    if current.is_empty() {
        AttendanceKind::Accepted
    } else if current.iter().any(|b| b.status == FreeBusyStatus::OOF) {
        AttendanceKind::NoResponse
    } else if current.iter().all(|b| b.status == FreeBusyStatus::Tentative) {
        AttendanceKind::Tentative
    } else {
        AttendanceKind::Declined
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mail::fixtures::{clock, no_person, ME};
    use crate::preferences::UserPreferences;
    use crate::settings::AccountSettings;
    use chrono::{Duration as Span, FixedOffset, TimeZone};
    use postaci_ews::fake::{envelope, ok_body, FakeEwsServer, FakeReply};
    use postaci_ews::model::{BusyInterval, FreeBusyStatus};
    use std::time::Duration;

    fn view(server: &FakeEwsServer) -> PersonCardViewModel {
        let account = AccountSettings { email: ME.into(), ..AccountSettings::default() };
        PersonCardViewModel::new(Arc::new(MailSession::new(server.client(), account, UserPreferences::default(), clock())))
    }

    /// A directory entry; `manager` is its manager's name and, when the directory knows it, their address.
    fn person(name: &str, address: &str, mailbox_type: &str, manager: Option<(&str, Option<&str>)>) -> String {
        let manager = match manager {
            None => String::new(),
            Some((name, None)) => format!("<t:Manager>{name}</t:Manager>"),
            Some((name, Some(email))) => format!(
                "<t:Manager>{name}</t:Manager><t:ManagerMailbox><t:Mailbox><t:Name>{name}</t:Name><t:EmailAddress>{email}</t:EmailAddress></t:Mailbox></t:ManagerMailbox>"
            ),
        };
        ok_body(
            "ResolveNames",
            &format!(
                r#"<m:ResolutionSet TotalItemsInView="1" IncludesLastItemInRange="true"><t:Resolution>
                  <t:Mailbox><t:Name>{name}</t:Name><t:EmailAddress>{address}</t:EmailAddress><t:RoutingType>SMTP</t:RoutingType><t:MailboxType>{mailbox_type}</t:MailboxType></t:Mailbox>
                  <t:Contact><t:DisplayName>{name}</t:DisplayName><t:CompanyName>Şirket</t:CompanyName><t:Department>Bilgi Teknolojileri</t:Department><t:JobTitle>Uzman</t:JobTitle>{manager}</t:Contact>
                </t:Resolution></m:ResolutionSet>"#
            ),
        )
    }

    const NO_FREE_BUSY: &str = "<m:GetUserAvailabilityResponse />";

    fn mail_tips(out_of_office: &str) -> String {
        format!(
            r#"<m:GetMailTipsResponse ResponseClass="Success"><m:ResponseCode>NoError</m:ResponseCode><m:ResponseMessages>
              <m:MailTipsResponseMessageType ResponseClass="Success"><m:ResponseCode>NoError</m:ResponseCode>
                <m:MailTips>
                  <t:RecipientAddress><t:Name /><t:EmailAddress>ayse@sirket.com</t:EmailAddress><t:RoutingType>SMTP</t:RoutingType></t:RecipientAddress>
                  <t:PendingMailTips />
                  {out_of_office}
                </m:MailTips>
              </m:MailTipsResponseMessageType>
            </m:ResponseMessages></m:GetMailTipsResponse>"#
        )
    }

    const MEMBERS: &str = r#"<m:ExpandDLResponse><m:ResponseMessages><m:ExpandDLResponseMessage ResponseClass="Success"><m:ResponseCode>NoError</m:ResponseCode>
          <m:DLExpansion TotalItemsInView="3" IncludesLastItemInRange="true">
            <t:Mailbox><t:Name>Mert Can</t:Name><t:EmailAddress>mert@sirket.com</t:EmailAddress><t:RoutingType>SMTP</t:RoutingType><t:MailboxType>Mailbox</t:MailboxType></t:Mailbox>
            <t:Mailbox><t:Name>Ayşe Kaya</t:Name><t:EmailAddress>ayse@sirket.com</t:EmailAddress><t:RoutingType>SMTP</t:RoutingType><t:MailboxType>Mailbox</t:MailboxType></t:Mailbox>
            <t:Mailbox><t:Name>Saha Ekibi</t:Name><t:EmailAddress>saha@sirket.com</t:EmailAddress><t:RoutingType>SMTP</t:RoutingType><t:MailboxType>PublicDL</t:MailboxType></t:Mailbox>
          </m:DLExpansion>
        </m:ExpandDLResponseMessage></m:ResponseMessages></m:ExpandDLResponse>"#;

    fn lookups(server: &FakeEwsServer) -> Vec<String> {
        server
            .requests()
            .into_iter()
            .filter(|r| r.local() == "ResolveNames")
            .map(|r| r.elements().find(|e| e.local() == "UnresolvedEntry").map(|e| e.value()).unwrap_or_default())
            .collect()
    }

    fn mailbox(name: &str, address: &str) -> MailboxAddress {
        MailboxAddress { name: Some(name.to_owned()), address: address.to_owned() }
    }

    #[tokio::test]
    async fn card_walks_the_manager_chain_to_the_top() {
        let server = FakeEwsServer::new();
        server
            .on("ResolveNames", &person("Ayşe Kaya", "ayse@sirket.com", "Mailbox", Some(("Ali Veli", Some("ali@sirket.com")))))
            .on("ResolveNames", &person("Ali Veli", "ali@sirket.com", "Mailbox", Some(("Genel Müdür", None))))
            .on("ResolveNames", &person("Genel Müdür", "gm@sirket.com", "Mailbox", None))
            .on("GetUserAvailabilityRequest", NO_FREE_BUSY);
        let card = view(&server);
        card.load(mailbox("Ayşe Kaya", "ayse@sirket.com")).await;
        card.state().read(|s| {
            assert_eq!(s.title(), "Uzman");
            assert!(s.organization().starts_with("Bilgi Teknolojileri"));
            assert_eq!(s.managers.iter().map(|m| m.display_name.as_str()).collect::<Vec<_>>(), ["Genel Müdür", "Ali Veli"]);
            assert!(!s.is_loading && !s.is_loading_managers && !s.is_loading_today);
            assert!(s.is_in_directory() && !s.shows_not_in_directory());
        });
        // The manager without a mailbox in the entry is looked up by name.
        assert_eq!(lookups(&server), ["smtp:ayse@sirket.com", "smtp:ali@sirket.com", "Genel Müdür"]);
    }

    #[tokio::test]
    async fn card_stops_when_the_directory_loops() {
        let server = FakeEwsServer::new();
        server
            .on("ResolveNames", &person("A", "a@sirket.com", "Mailbox", Some(("B", Some("b@sirket.com")))))
            .on("ResolveNames", &person("B", "b@sirket.com", "Mailbox", Some(("A", Some("a@sirket.com")))))
            .on("GetUserAvailabilityRequest", NO_FREE_BUSY);
        let card = view(&server);
        card.load(mailbox("A", "a@sirket.com")).await;
        assert_eq!(card.state().read(|s| s.managers.iter().map(|m| m.display_name.clone()).collect::<Vec<_>>()), ["B"]);
        assert_eq!(lookups(&server).len(), 2);
    }

    #[tokio::test]
    async fn an_outside_address_says_it_is_not_in_the_directory() {
        let server = FakeEwsServer::new();
        server.on("ResolveNames", &no_person());
        let card = view(&server);
        card.load(mailbox("Biri", "biri@disari.com")).await;
        card.state().read(|s| {
            assert!(!s.is_in_directory());
            assert!(s.shows_not_in_directory());
            assert_eq!(s.address.as_ref().map(|a| a.address.as_str()), Some("biri@disari.com"));
            assert_eq!(s.today, None);
        });
        // Free/busy and MailTips know nothing of outsiders; your contacts may.
        assert_eq!(server.operations(), ["ResolveNames", "FindItem"]);
        assert!(card.state().read(|s| s.contact.is_none() && s.is_settled()));
    }

    /// Kemal in your contacts, by his second address.
    fn saved_contact() -> String {
        ok_body(
            "FindItem",
            r#"<m:RootFolder TotalItemsInView="1" IncludesLastItemInRange="true"><t:Items><t:Contact><t:ItemId Id="C1" ChangeKey="k" />
              <t:DisplayName>Kemal Aksoy</t:DisplayName><t:CompanyName>Denizyolu</t:CompanyName>
              <t:EmailAddresses><t:Entry Key="EmailAddress1">kemal@ev.example</t:Entry><t:Entry Key="EmailAddress2">Kemal@disari.com</t:Entry></t:EmailAddresses>
              <t:PhoneNumbers><t:Entry Key="MobilePhone">+90 555 000 00 00</t:Entry></t:PhoneNumbers>
              <t:JobTitle>Satın Alma Müdürü</t:JobTitle></t:Contact></t:Items></m:RootFolder>"#,
        )
    }

    #[tokio::test]
    async fn someone_outside_the_company_is_filled_in_from_your_contacts() {
        let server = FakeEwsServer::new();
        server.on("ResolveNames", &no_person()).on("FindItem", &saved_contact()).on("ResolveNames", &no_person());
        let card = view(&server);
        card.load(mailbox("Kemal", "kemal@disari.com")).await;
        card.state().read(|s| {
            assert!(!s.is_in_directory() && s.shows_not_in_directory());
            assert_eq!((s.title().as_str(), s.organization().as_str()), ("Satın Alma Müdürü", "Denizyolu"));
            assert_eq!(s.contact.as_ref().and_then(|c| c.mobile_phone.as_deref()), Some("+90 555 000 00 00"));
        });
        // The Contacts page shows them itself: not looked for there.
        card.load_with(mailbox("Kemal", "kemal@disari.com"), CardOptions { looks_in_contacts: false, ..CardOptions::default() }).await;
        assert!(card.state().read(|s| s.contact.is_none() && s.title().is_empty()));
        assert_eq!(server.operations(), ["ResolveNames", "FindItem", "ResolveNames"]);
    }

    /// Messages (id, day, hour) of October 2026.
    fn mail(list: &[(&str, u32, u32)]) -> String {
        let items: String = list
            .iter()
            .map(|(id, day, hour)| {
                format!(
                    r#"<t:Message><t:ItemId Id="{id}" ChangeKey="k" /><t:Subject>{id}</t:Subject><t:DateTimeReceived>2026-10-{day:02}T{hour:02}:00:00Z</t:DateTimeReceived></t:Message>"#
                )
            })
            .collect();
        ok_body("FindItem", &format!(r#"<m:RootFolder TotalItemsInView="9" IncludesLastItemInRange="false"><t:Items>{items}</t:Items></m:RootFolder>"#))
    }

    #[tokio::test]
    async fn the_last_three_messages_come_from_every_folder_without_the_open_one() {
        let server = FakeEwsServer::new();
        server
            .on("ResolveNames", &person("Ayşe Kaya", "ayse@sirket.com", "Mailbox", None))
            .on("GetUserAvailabilityRequest", NO_FREE_BUSY)
            .on("FindItem", &mail(&[("I1", 20, 9), ("I2", 18, 9), ("I3", 12, 9), ("I4", 11, 9)]))
            .on("FindItem", &mail(&[("P1", 19, 9), ("P2", 10, 9)]));
        let card = view(&server);
        let options = CardOptions { mail_folders: vec!["inbox".into(), "projects".into()], except_message: Some("I1".into()), ..CardOptions::default() };
        card.load_with(mailbox("Ayşe Kaya", "ayse@sirket.com"), options).await;
        card.state().read(|s| {
            assert_eq!(s.recent_mail.iter().map(|m| m.item_id.id.as_str()).collect::<Vec<_>>(), ["P1", "I2", "I3"]);
            assert!(!s.is_loading_recent_mail);
        });
        let searches: Vec<_> = server.requests().into_iter().filter(|r| r.local() == "FindItem").collect();
        assert_eq!(searches.len(), 2);
        for r in searches {
            assert_eq!(r.elements().find(|e| e.local() == "QueryString").map(|q| q.value()).as_deref(), Some("from:ayse@sirket.com"));
        }
    }

    #[tokio::test]
    async fn no_messages_are_looked_for_without_folders_nor_from_yourself() {
        let server = FakeEwsServer::new();
        for _ in 0..2 {
            server.on("ResolveNames", &person("Ben", ME, "Mailbox", None)).on("GetUserAvailabilityRequest", NO_FREE_BUSY);
        }
        let card = view(&server);
        card.load(mailbox("Ayşe Kaya", "ayse@sirket.com")).await;
        let options = CardOptions { mail_folders: vec!["inbox".into()], ..CardOptions::default() };
        card.load_with(mailbox("Ben", &ME.to_uppercase()), options).await;
        assert!(!server.operations().iter().any(|o| o == "FindItem"));
        assert!(!card.state().read(|s| s.is_loading_recent_mail));
    }

    #[tokio::test(start_paused = true)]
    async fn the_card_does_not_wait_for_the_messages() {
        let server = FakeEwsServer::new();
        server
            .on("ResolveNames", &person("Ayşe Kaya", "ayse@sirket.com", "Mailbox", None))
            .on("GetUserAvailabilityRequest", NO_FREE_BUSY)
            .on("GetMailTips", &mail_tips(""))
            .on_reply("FindItem", FakeReply::After(Duration::from_secs(5), Box::new(FakeReply::Status(200, envelope(&mail(&[("I1", 20, 9)]))))));
        let card = view(&server);
        let slow = card.clone();
        let options = CardOptions { mail_folders: vec!["inbox".into()], ..CardOptions::default() };
        let load = tokio::spawn(async move { slow.load_with(mailbox("Ayşe Kaya", "ayse@sirket.com"), options).await });
        tokio::time::sleep(Duration::from_secs(1)).await;
        assert!(card.state().read(|s| s.is_settled() && s.is_in_directory() && s.is_loading_recent_mail));
        load.await.unwrap();
        assert_eq!(card.state().read(|s| s.recent_mail.len()), 1);
    }

    #[tokio::test]
    async fn a_group_card_shows_its_members_instead_of_a_day_or_an_organization() {
        let server = FakeEwsServer::new();
        server.on("ResolveNames", &person("Ekip", "ekip@sirket.com", "PublicDL", None)).on("ExpandDL", MEMBERS);
        let card = view(&server);
        card.load(mailbox("Ekip", "ekip@sirket.com")).await;
        card.state().read(|s| {
            assert!(s.person.as_ref().unwrap().is_distribution_list);
            assert_eq!(s.members.as_ref().unwrap().members.len(), 3);
            // Groups first, then by name.
            assert_eq!(
                s.shown_members().iter().map(|m| m.address.display()).collect::<Vec<_>>(),
                ["Saha Ekibi", "Ayşe Kaya", "Mert Can"]
            );
            assert_eq!(s.more_members(), None);
            assert!(!s.is_loading_members);
        });
        assert_eq!(server.operations(), ["ResolveNames", "ExpandDL"]);
    }

    #[test]
    fn the_card_is_settled_only_once_every_part_is_in() {
        // The window shows the card once it is settled (or after a moment): parts coming in one by one moved it.
        assert!(PersonCardState::default().is_settled());
        for part in [
            PersonCardState { is_loading: true, ..Default::default() },
            PersonCardState { is_loading_managers: true, ..Default::default() },
            PersonCardState { is_loading_today: true, ..Default::default() },
            PersonCardState { is_loading_reply: true, ..Default::default() },
            PersonCardState { is_loading_members: true, ..Default::default() },
        ] {
            assert!(!part.is_settled(), "{part:?}");
        }
    }

    #[tokio::test]
    async fn the_automatic_reply_is_waited_for_like_the_other_parts() {
        let server = FakeEwsServer::new();
        server
            .on("ResolveNames", &person("Ayşe Kaya", "ayse@sirket.com", "Mailbox", None))
            .on("GetUserAvailabilityRequest", NO_FREE_BUSY)
            .on("GetMailTips", &mail_tips(""));
        let card = view(&server);
        card.load(mailbox("Ayşe Kaya", "ayse@sirket.com")).await;
        assert!(!card.state().read(|s| s.is_loading_reply));
        assert!(card.state().read(|s| s.is_settled()));
    }

    #[tokio::test]
    async fn a_person_card_shows_the_automatic_reply() {
        let server = FakeEwsServer::new();
        server
            .on("ResolveNames", &person("Ayşe Kaya", "ayse@sirket.com", "Mailbox", None))
            .on("GetUserAvailabilityRequest", NO_FREE_BUSY) // no free/busy: no status line
            .on(
                "GetMailTips",
                &mail_tips(
                    r#"<t:OutOfOffice><t:ReplyBody><t:Message>&lt;p&gt;5 Aralık'a kadar izindeyim.&lt;/p&gt;</t:Message></t:ReplyBody>
                      <t:Duration><t:StartTime>2026-11-30T08:00:00Z</t:StartTime><t:EndTime>2026-12-05T17:00:00Z</t:EndTime></t:Duration></t:OutOfOffice>"#,
                ),
            );
        let card = view(&server);
        card.load(mailbox("Ayşe Kaya", "ayse@sirket.com")).await;
        card.state().read(|s| {
            assert_eq!(s.automatic_reply_text(), "5 Aralık'a kadar izindeyim.");
            assert_eq!(s.automatic_reply_title(), "Otomatik yanıt · 5.12.2026 20:00 tarihine kadar");
            assert_eq!(s.members, None);
            assert_eq!(s.today, None);
        });
        let tips = server.request("GetMailTips");
        let sending_as = tips.elements().find(|e| e.local() == "SendingAs").unwrap();
        assert_eq!(sending_as.elements().find(|e| e.local() == "EmailAddress").unwrap().value(), ME);
    }

    #[tokio::test]
    async fn the_day_is_asked_from_local_midnight_and_shown_as_a_pill() {
        let server = FakeEwsServer::new();
        server.on("ResolveNames", &person("Ayşe Kaya", "ayse@sirket.com", "Mailbox", None)).on(
            "GetUserAvailabilityRequest",
            r#"<m:GetUserAvailabilityResponse><m:FreeBusyResponseArray><m:FreeBusyResponse>
                <m:ResponseMessage ResponseClass="Success"><m:ResponseCode>NoError</m:ResponseCode></m:ResponseMessage>
                <m:FreeBusyView><t:FreeBusyViewType>Detailed</t:FreeBusyViewType><t:CalendarEventArray>
                  <t:CalendarEvent><t:StartTime>2026-10-20T10:00:00</t:StartTime><t:EndTime>2026-10-20T12:30:00</t:EndTime><t:BusyType>Busy</t:BusyType></t:CalendarEvent>
                </t:CalendarEventArray></m:FreeBusyView></m:FreeBusyResponse></m:FreeBusyResponseArray></m:GetUserAvailabilityResponse>"#,
        );
        let card = view(&server);
        card.load(mailbox("Ayşe Kaya", "ayse@sirket.com")).await;
        let window = server.request("GetUserAvailabilityRequest");
        let start = window.descendants().into_iter().find(|d| d.local() == "StartTime").unwrap().value();
        assert!(start.starts_with("2026-10-19T21:00:00"), "{start}"); // midnight in Istanbul
        let (kind, text) = card.state().read(|s| s.today.clone()).unwrap();
        assert_eq!(kind, AttendanceKind::Declined);
        assert_eq!(text, "Şu an meşgul · 15:30 sonrası müsait");
        // The strip is drawn from the same answer: 13:00 to 15:30.
        let strip = card.state().read(|s| s.today_strip.clone()).unwrap();
        assert_eq!(strip.blocks.iter().map(|b| (b.from, b.to)).collect::<Vec<_>>(), [(0.5, 0.75)]);
        assert_eq!(server.operations().iter().filter(|o| *o == "GetUserAvailabilityRequest").count(), 1);
    }

    #[tokio::test(start_paused = true)]
    async fn a_newer_card_is_not_overwritten_by_an_older_one() {
        let server = FakeEwsServer::new();
        server
            .on("ResolveNames", &person("Ayşe Kaya", "ayse@sirket.com", "Mailbox", Some(("Ali Veli", Some("ali@sirket.com")))))
            .on_reply(
                "ResolveNames",
                FakeReply::After(
                    Duration::from_secs(1),
                    Box::new(FakeReply::Status(200, envelope(&person("Ali Veli", "ali@sirket.com", "Mailbox", None)))),
                ),
            )
            .on("ResolveNames", &person("Can Er", "can@sirket.com", "Mailbox", None));
        let card = view(&server);
        let first = card.clone();
        let older = tokio::spawn(async move { first.load(mailbox("Ayşe Kaya", "ayse@sirket.com")).await });
        tokio::time::sleep(Duration::from_millis(100)).await; // Ayşe's manager is on its way
        card.load(mailbox("Ali Veli", "can@sirket.com")).await;
        older.await.unwrap();
        card.state().read(|s| {
            assert_eq!(s.person.as_ref().unwrap().display_name, "Can Er");
            assert!(s.managers.is_empty());
            assert_eq!(s.address.as_ref().unwrap().address, "can@sirket.com");
            assert!(!s.is_loading_managers);
        });
    }

    #[tokio::test(start_paused = true)]
    async fn a_closed_card_keeps_nothing_for_the_next_time() {
        // Opened again for the same person, it showed the old parts for a moment, then emptied and filled again.
        let server = FakeEwsServer::new();
        server
            .on("ResolveNames", &no_person())
            .on_reply("FindItem", FakeReply::After(Duration::from_secs(1), Box::new(FakeReply::Status(200, envelope(&saved_contact())))));
        let card = view(&server);
        let loading = card.clone();
        let load = tokio::spawn(async move { loading.load(mailbox("Kemal", "kemal@disari.com")).await });
        tokio::time::sleep(Duration::from_millis(100)).await;
        card.clear();
        assert_eq!(card.state().snapshot(), PersonCardState::default());
        load.await.unwrap(); // an answer still on its way is dropped
        assert_eq!(card.state().snapshot(), PersonCardState::default());
    }

    #[tokio::test]
    async fn a_failed_lookup_says_why() {
        let server = FakeEwsServer::new(); // nothing queued: the server fails
        let card = view(&server);
        card.load(mailbox("Ayşe Kaya", "ayse@sirket.com")).await;
        card.state().read(|s| {
            assert!(s.error_message.as_deref().unwrap().starts_with("Kişi bilgileri alınamadı: "));
            assert!(!s.shows_not_in_directory());
            assert!(!s.is_loading);
        });
    }

    #[test]
    fn many_members_end_in_a_count_of_the_rest() {
        let member = |i: usize| postaci_ews::model::DistributionListMember {
            address: MailboxAddress { name: Some(format!("Üye {i:03}")), address: format!("u{i}@sirket.com") },
            is_group: false,
        };
        let state = PersonCardState {
            members: Some(DistributionListMembers { members: (0..120).map(member).collect(), total_count: 250 }),
            ..PersonCardState::default()
        };
        assert_eq!(state.shown_members().len(), 100);
        assert_eq!(state.more_members().as_deref(), Some("ve 150 üye daha"));
    }

    // ---- Today ----

    fn at(day: u32, hour: u32, minute: u32) -> Time {
        FixedOffset::east_opt(3 * 3600).unwrap().with_ymd_and_hms(2026, 11, day, hour, minute, 0).unwrap()
    }

    fn block(from: Time, to: Time, status: FreeBusyStatus) -> BusyInterval {
        BusyInterval { start: from, end: to, status }
    }

    fn hours(from: u32, to: u32, status: FreeBusyStatus) -> BusyInterval {
        let to = if to == 24 { at(30, 0, 0) + Span::days(1) } else { at(30, to, 0) };
        block(at(30, from, 0), to, status)
    }

    #[test]
    fn today_reads_as_busy_away_or_free_with_the_time_that_matters() {
        use FreeBusyStatus::*;
        let end = at(30, 0, 0) + Span::days(1);
        // Back-to-back meetings are one stretch.
        assert_eq!(
            today_status_text(&[hours(13, 15, Busy), block(at(30, 15, 0), at(30, 15, 30), Busy)], at(30, 14, 0), end),
            "Şu an meşgul · 15:30 sonrası müsait"
        );
        assert_eq!(today_status_text(&[hours(0, 24, OOF)], at(30, 9, 0), end), "Bugün ofis dışında");
        assert_eq!(
            today_status_text(&[hours(9, 10, Busy), hours(16, 17, Tentative)], at(30, 11, 0), end),
            "Şu an müsait · sıradaki toplantı 16:00"
        );
        // Working elsewhere is not busy; a meeting already over doesn't count.
        assert_eq!(
            today_status_text(&[hours(9, 10, Busy), hours(11, 18, WorkingElsewhere)], at(30, 12, 0), end),
            "Gün sonuna kadar müsait"
        );
        assert_eq!(today_status_text(&[hours(12, 24, Busy)], at(30, 13, 0), end), "Gün sonuna kadar meşgul");
        assert_eq!(today_status_text(&[hours(13, 15, OOF)], at(30, 14, 0), end), "Ofis dışında · 15:00 sonrası müsait");
        assert_eq!(today_status_text(&[hours(16, 18, OOF)], at(30, 14, 0), end), "Şu an müsait · 16:00 sonrası ofis dışında");
    }

    #[test]
    fn today_ignores_what_is_not_today() {
        use FreeBusyStatus::*;
        let end = at(30, 0, 0) + Span::days(1);
        // Since last night, until ten.
        assert_eq!(
            today_status_text(&[block(at(29, 22, 0), at(30, 10, 0), Busy)], at(30, 9, 0), end),
            "Şu an meşgul · 10:00 sonrası müsait"
        );
        // Tomorrow's meeting is not today's.
        let tomorrow = block(end + Span::hours(9), end + Span::hours(10), Busy);
        assert_eq!(today_status_text(std::slice::from_ref(&tomorrow), at(30, 11, 0), end), "Gün sonuna kadar müsait");
        assert_eq!(today_status_kind(&[tomorrow], at(30, 11, 0)), AttendanceKind::Accepted);
    }

    #[test]
    fn today_is_colored_by_what_the_person_is_doing_now() {
        use FreeBusyStatus::*;
        let now = at(30, 11, 0);
        assert_eq!(today_status_kind(&[hours(16, 17, Busy)], now), AttendanceKind::Accepted); // free now, meeting later
        assert_eq!(today_status_kind(&[hours(10, 12, Busy)], now), AttendanceKind::Declined);
        assert_eq!(today_status_kind(&[hours(10, 12, Tentative)], now), AttendanceKind::Tentative);
        assert_eq!(today_status_kind(&[hours(0, 24, OOF), hours(10, 12, Busy)], now), AttendanceKind::NoResponse);
        assert_eq!(today_status_kind(&[hours(9, 18, WorkingElsewhere)], now), AttendanceKind::Accepted);
    }
}
