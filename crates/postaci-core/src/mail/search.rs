//! The mail search (C# `SearchQuery`, `MergedSearch`, `MainViewModel.Search`): the words typed and the quick filters
//! as Exchange takes them, the words to mark in the results, and a search in several folders merged newest first.

use crate::mail::folders::FolderViewModel;
use crate::mail::list::{MailFilter, MailFilters};
use crate::strings::{text, S};
use postaci_ews::model::{MailPage, MailSummary, WellKnownFolder};
use postaci_ews::EwsError;
use std::collections::VecDeque;
use std::future::Future;
use std::pin::Pin;
use tokio::task::JoinSet;

/// Where a search looks; kept in the preferences for the next search.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SearchScope {
    #[default]
    CurrentFolder,
    AllFolders,
}

const FILTER_TERMS: [(MailFilter, &str); 3] = [
    (MailFilter::Unread, "isread:false"),
    (MailFilter::Attachments, "hasattachment:true"),
    (MailFilter::Important, "importance:high"),
];

/// What is sent to Exchange (AQS: the words typed, then the filters); none when there is nothing to search for and
/// the folder is simply listed.
pub fn build(words: Option<&str>, filters: MailFilters) -> Option<String> {
    let mut parts: Vec<&str> = Vec::new();
    if let Some(w) = words.map(str::trim).filter(|w| !w.is_empty()) {
        parts.push(w);
    }
    parts.extend(FILTER_TERMS.iter().filter(|(f, _)| filters.contains(*f)).map(|(_, aqs)| *aqs));
    (!parts.is_empty()).then(|| parts.join(" "))
}

/// The search for messages from `address`; none when it is not an e-mail address.
pub fn from(address: &str) -> Option<String> {
    let address = address.trim();
    (address.contains('@') && !address.contains(|c: char| c.is_whitespace() || c == '"')).then(|| format!("from:{address}"))
}

/// The names of the filters that are on, in the order of the buttons.
pub fn filter_names(filters: MailFilters) -> Vec<&'static str> {
    FILTER_TERMS
        .iter()
        .filter(|(f, _)| filters.contains(*f))
        .map(|(f, _)| {
            text(match f {
                MailFilter::Unread => S::Mail_FilterUnread,
                MailFilter::Attachments => S::Mail_FilterAttachments,
                MailFilter::Important => S::Mail_FilterImportant,
            })
        })
        .collect()
}

/// A letter as matching ignores case, Turkish capitals included (I is ı's capital, İ is i's).
fn fold(c: char) -> char {
    match c {
        'I' => 'ı',
        'İ' => 'i',
        _ => c.to_lowercase().next().unwrap_or(c),
    }
}

fn same_ignoring_case(a: &str, b: &str) -> bool {
    a.chars().map(fold).eq(b.chars().map(fold))
}

/// The plain words (and "quoted phrases") of a search, to mark in the results. Property terms (from:ali,
/// hasattachment:yes), excluded words (-word), the AND/OR/NOT operators and single letters are left out.
pub fn highlight_terms(words: Option<&str>) -> Vec<String> {
    let Some(s) = words else { return Vec::new() };
    let mut terms: Vec<String> = Vec::new();
    let mut i = 0;
    while i < s.len() {
        let rest = &s[i..];
        let c = rest.chars().next().unwrap_or(' ');
        if c.is_whitespace() {
            i += c.len_utf8();
            continue;
        }
        let token: String;
        if c == '"' {
            let body = &rest[1..];
            match body.find('"') {
                Some(end) => {
                    token = body[..end].trim().to_owned();
                    i += 1 + end + 1;
                }
                None => {
                    token = body.trim().to_owned();
                    i = s.len();
                }
            }
        } else {
            let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
            let raw = &rest[..end];
            i += end;
            // A property term, possibly with a quoted value (subject:"yıl sonu"): its value goes too.
            if raw.contains(':') {
                if raw.ends_with(":\"") || raw.matches('"').count() % 2 == 1 {
                    i = s[i..].find('"').map_or(s.len(), |close| i + close + 1);
                }
                continue;
            }
            if raw.starts_with('-') || matches!(raw, "AND" | "OR" | "NOT") {
                continue;
            }
            token = raw.trim_matches(['(', ')', '*', '"']).to_owned();
        }
        if token.chars().count() >= 2 && !terms.iter().any(|t| same_ignoring_case(t, &token)) {
            terms.push(token);
        }
    }
    terms
}

/// Where `terms` occur in `body` at the start of a word (as Exchange matches them: "rapor" finds "raporu"), ignoring
/// case; overlapping matches are joined. Byte ranges (start, length), sorted by start.
pub fn highlight_ranges(body: &str, terms: &[String]) -> Vec<(usize, usize)> {
    let mut found: Vec<(usize, usize)> = Vec::new();
    let starts: Vec<(usize, char)> = body.char_indices().collect();
    for term in terms {
        let wanted: Vec<char> = term.chars().map(fold).collect();
        if wanted.is_empty() {
            continue;
        }
        let mut k = 0;
        while k + wanted.len() <= starts.len() {
            let at_word_start = k == 0 || !starts[k - 1].1.is_alphanumeric();
            if at_word_start && (0..wanted.len()).all(|j| fold(starts[k + j].1) == wanted[j]) {
                let start = starts[k].0;
                let end = starts.get(k + wanted.len()).map_or(body.len(), |(b, _)| *b);
                found.push((start, end - start));
                k += wanted.len();
            } else {
                k += 1;
            }
        }
    }
    found.sort_unstable();
    let mut joined: Vec<(usize, usize)> = Vec::new();
    for (start, len) in found {
        match joined.last_mut() {
            Some(last) if start <= last.0 + last.1 => last.1 = (last.0 + last.1).max(start + len) - last.0,
            _ => joined.push((start, len)),
        }
    }
    joined
}

/// The folders a search in all folders looks in: not Deleted Items, Junk Email or the Outbox, nor what is inside them.
pub fn searched_folders(folders: &[FolderViewModel]) -> Vec<FolderViewModel> {
    let mut skip_below: Option<usize> = None;
    let mut out = Vec::new();
    for folder in folders {
        if skip_below.is_some_and(|depth| folder.depth > depth) {
            continue;
        }
        skip_below = None;
        if matches!(folder.well_known, WellKnownFolder::DeletedItems | WellKnownFolder::JunkEmail | WellKnownFolder::Outbox) {
            skip_below = Some(folder.depth);
            continue;
        }
        out.push(folder.clone());
    }
    out
}

/// One folder's search: folder id, offset, page size.
pub type FindPage = Box<dyn Fn(String, i32, i32) -> Pin<Box<dyn Future<Output = Result<MailPage, EwsError>> + Send>> + Send + Sync>;

struct Source {
    folder: FolderViewModel,
    waiting: VecDeque<MailSummary>,
    offset: i32,
    total: i32,
    done: bool,
}

impl Source {
    fn needs_more(&self) -> bool {
        self.waiting.is_empty() && !self.done
    }
}

/// A search in several folders, newest first across all of them, a page at a time. Exchange searches one folder per
/// request, so each folder is searched on its own and the results are merged: a folder's next results are fetched
/// only when its newest unshown one could come next.
pub struct MergedSearch {
    sources: Vec<Source>,
    find: std::sync::Arc<FindPage>,
}

impl MergedSearch {
    /// Results fetched from one folder per request.
    pub const FOLDER_PAGE_SIZE: i32 = 25;
    /// Folders searched at the same time.
    const PARALLEL: usize = 4;

    pub fn new<F>(folders: Vec<FolderViewModel>, find: F) -> MergedSearch
    where
        F: Fn(String, i32, i32) -> Pin<Box<dyn Future<Output = Result<MailPage, EwsError>> + Send>> + Send + Sync + 'static,
    {
        MergedSearch {
            sources: folders.into_iter().map(|folder| Source { folder, waiting: VecDeque::new(), offset: 0, total: 0, done: false }).collect(),
            find: std::sync::Arc::new(Box::new(find)),
        }
    }

    /// Results in all folders, as the folders searched so far report them (all of them after the first page).
    pub fn total_count(&self) -> i32 {
        self.sources.iter().map(|s| s.total).sum()
    }

    pub fn has_more(&self) -> bool {
        self.sources.iter().any(|s| !s.waiting.is_empty() || !s.done)
    }

    /// The folder's list grew (or shrank) by `by` above the results shown: its next page starts that much further.
    pub fn shift(&mut self, folder: &str, by: i32) {
        if let Some(source) = self.sources.iter_mut().find(|s| s.folder.id == folder) {
            source.offset = (source.offset + by).max(0);
        }
    }

    /// The next `count` results (fewer at the end), newest first, with their folders.
    pub async fn next(&mut self, count: usize) -> Result<Vec<(MailSummary, FolderViewModel)>, EwsError> {
        let mut page = Vec::new();
        while page.len() < count {
            self.fill().await?;
            let mut newest: Option<usize> = None;
            for (i, s) in self.sources.iter().enumerate() {
                let Some(front) = s.waiting.front() else { continue };
                if newest.is_none_or(|n| front.received > self.sources[n].waiting[0].received) {
                    newest = Some(i);
                }
            }
            let Some(n) = newest else { break };
            let source = &mut self.sources[n];
            if let Some(item) = source.waiting.pop_front() {
                page.push((item, source.folder.clone()));
            }
        }
        Ok(page)
    }

    /// Fetches the next results of every folder that has none waiting and may have more, four at a time.
    async fn fill(&mut self) -> Result<(), EwsError> {
        let mut empty = self.sources.iter().enumerate().filter(|(_, s)| s.needs_more()).map(|(i, _)| i).collect::<Vec<_>>().into_iter();
        let mut running: JoinSet<(usize, Result<MailPage, EwsError>)> = JoinSet::new();
        let find = self.find.clone();
        let start = |running: &mut JoinSet<(usize, Result<MailPage, EwsError>)>, i: usize, sources: &[Source]| {
            let fetch = (find)(sources[i].folder.id.clone(), sources[i].offset, Self::FOLDER_PAGE_SIZE);
            running.spawn(async move { (i, fetch.await) });
        };
        for i in empty.by_ref().take(Self::PARALLEL) {
            start(&mut running, i, &self.sources);
        }
        while let Some(joined) = running.join_next().await {
            let Ok((i, result)) = joined else { continue };
            let result = result?;
            let source = &mut self.sources[i];
            source.done = result.is_last_page || result.items.is_empty();
            source.waiting.extend(result.items);
            source.offset = result.next_offset;
            source.total = result.total_count;
            if let Some(next) = empty.next() {
                start(&mut running, next, &self.sources);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mail::fixtures::*;
    use crate::mail::folders::FolderViewModel;
    use crate::mail::list::{MailFilter, MailFilters};
    use crate::mail::main::MainViewModel;
    use crate::preferences::{MarkAsReadMode, UserPreferences};
    use chrono::{FixedOffset, TimeZone};
    use postaci_ews::fake::{envelope, FakeEwsServer, FakeReply};
    use postaci_ews::model::{ItemId, MailPage, MailSummary, WellKnownFolder};
    use std::collections::HashMap;
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    fn filters(list: &[MailFilter]) -> MailFilters {
        list.iter().fold(MailFilters::NONE, |f, x| f.with(*x, true))
    }

    #[test]
    fn filters_are_added_to_the_words_searched_for() {
        assert_eq!(
            build(Some(" report "), filters(&[MailFilter::Unread, MailFilter::Attachments])).as_deref(),
            Some("report isread:false hasattachment:true")
        );
        assert_eq!(build(Some(""), filters(&[MailFilter::Important])).as_deref(), Some("importance:high"));
        assert_eq!(build(Some("  "), MailFilters::NONE), None);
        assert_eq!(build(None, MailFilters::NONE), None);
        assert_eq!(filter_names(filters(&[MailFilter::Important, MailFilter::Unread])), ["Okunmamış", "Önemli"]);
    }

    #[test]
    fn only_plain_words_are_marked() {
        assert_eq!(highlight_terms(Some("rapor from:ali \"yıl sonu\" -taslak OR hasattachment:yes a")), ["rapor", "yıl sonu"]);
        assert_eq!(highlight_terms(Some("subject:\"bütçe planı\" ekim")), ["ekim"]);
        assert_eq!(highlight_terms(Some("Rapor rapor (bütçe*)")), ["Rapor", "bütçe"]);
        assert!(highlight_terms(None).is_empty());
    }

    #[test]
    fn words_are_marked_where_a_word_starts() {
        // Byte ranges: "ı" takes two bytes, so "raporu" starts at 17 (the C# test counts UTF-16 units: 16).
        assert_eq!(highlight_ranges("Ekim ayı masraf raporu", &["rapor".into()]), [(17, 5)]);
        assert_eq!(highlight_ranges("RAPOR", &["rapor".into()]), [(0, 5)]);
        assert!(highlight_ranges("Daporlar", &["por".into()]).is_empty());
        // Overlapping matches are joined into one mark.
        assert_eq!(highlight_ranges("operasyon", &["oper".into(), "operasyon".into()]), [(0, 9)]);
        assert_eq!(highlight_ranges("abc def abc", &["abc".into()]), [(0, 3), (8, 3)]);
        // Turkish letters match their own capitals.
        assert_eq!(highlight_ranges("İŞ PLANI", &["iş".into(), "planı".into()]), [(0, 4), (5, 5)]);
    }

    fn folder(id: &str) -> FolderViewModel {
        FolderViewModel { id: id.into(), name: id.into(), ..FolderViewModel::default() }
    }

    fn mail(id: &str, hour: u32) -> MailSummary {
        MailSummary {
            item_id: ItemId { id: id.into(), change_key: None },
            subject: id.into(),
            from: None,
            display_to: String::new(),
            received: FixedOffset::east_opt(0).unwrap().with_ymd_and_hms(2026, 12, 2, hour, 0, 0).unwrap(),
            is_read: true,
            has_attachments: false,
            importance: Default::default(),
            preview: String::new(),
            item_class: "IPM.Note".into(),
        }
    }

    #[tokio::test(start_paused = true)]
    async fn a_search_in_several_folders_is_merged_newest_first() {
        // Folder a: 10:00, 8:00, 6:00, 4:00; b: 9:00, 7:00 (pages of two, so more is fetched as needed).
        let items: HashMap<&str, Vec<MailSummary>> = HashMap::from([
            ("a", vec![mail("a10", 10), mail("a8", 8), mail("a6", 6), mail("a4", 4)]),
            ("b", vec![mail("b9", 9), mail("b7", 7)]),
        ]);
        let items = Arc::new(items);
        let requests = Arc::new(Mutex::new(0));
        let (seen, all) = (requests.clone(), items.clone());
        let mut search = MergedSearch::new(vec![folder("a"), folder("b")], move |id: String, offset: i32, _size: i32| {
            *seen.lock().unwrap() += 1;
            let list = &all[id.as_str()];
            let page: Vec<MailSummary> = list.iter().skip(offset as usize).take(2).cloned().collect();
            let next = offset + page.len() as i32;
            let result = MailPage { items: page, total_count: list.len() as i32, next_offset: next, is_last_page: next >= list.len() as i32 };
            Box::pin(async move { Ok(result) })
        });

        let first = search.next(3).await.unwrap();
        assert_eq!(first.iter().map(|(m, _)| m.item_id.id.as_str()).collect::<Vec<_>>(), ["a10", "b9", "a8"]);
        assert_eq!(first[1].1.id, "b");
        assert_eq!(search.total_count(), 6);
        assert!(search.has_more());

        let rest = search.next(10).await.unwrap();
        assert_eq!(rest.iter().map(|(m, _)| m.item_id.id.as_str()).collect::<Vec<_>>(), ["b7", "a6", "a4"]);
        assert!(!search.has_more());
        assert_eq!(*requests.lock().unwrap(), 3); // a folder is asked again only when its next result could come next
    }

    #[tokio::test]
    async fn results_added_above_do_not_come_again_with_the_next_page() {
        let all: Vec<MailSummary> = (0..40).map(|n| mail(&format!("M{n}"), 9)).collect();
        let mut search = MergedSearch::new(vec![folder("a")], move |_, offset, size| {
            // One more arrived after the first page.
            let shift = usize::from(offset > 0);
            let at = offset as usize - shift;
            let items: Vec<MailSummary> = all.iter().skip(at).take(size as usize).cloned().collect();
            let next = offset + items.len() as i32;
            let page = MailPage { is_last_page: at + items.len() == all.len(), total_count: 40, next_offset: next, items };
            Box::pin(async move { Ok(page) })
        });
        let first = search.next(25).await.unwrap();
        search.shift("a", 1);
        let second = search.next(25).await.unwrap();
        assert_eq!(first.len() + second.len(), 40);
        assert_eq!(second[0].0.item_id.id, "M25");
    }

    #[test]
    fn a_search_in_all_folders_skips_deleted_items_junk_and_the_outbox_with_their_subfolders() {
        let mut list = vec![folder("inbox"), folder("deleted"), folder("old"), folder("junk"), folder("projects"), folder("outbox")];
        list[0].well_known = WellKnownFolder::Inbox;
        list[1].well_known = WellKnownFolder::DeletedItems;
        list[2].depth = 1;
        list[3].well_known = WellKnownFolder::JunkEmail;
        list[5].well_known = WellKnownFolder::Outbox;
        assert_eq!(searched_folders(&list).iter().map(|f| f.id.as_str()).collect::<Vec<_>>(), ["inbox", "projects"]);
    }

    fn query_of(request: &postaci_ews::xml::El) -> Option<String> {
        request.descendants().into_iter().find(|d| d.local() == "QueryString").map(|q| q.value())
    }

    fn folder_of(request: &postaci_ews::xml::El) -> String {
        request
            .descendants()
            .into_iter()
            .find(|d| d.local() == "FolderId" || d.local() == "DistinguishedFolderId")
            .and_then(|d| d.attr_value("Id").map(str::to_owned))
            .unwrap_or_default()
    }

    async fn open(server: &FakeEwsServer, folders: &str) -> MainViewModel {
        server.on("GetFolder", &well_known()).on("FindFolder", folders).on("FindItem", &items(&[("B", false), ("A", true)]));
        let prefs = UserPreferences { mark_as_read: MarkAsReadMode::Never, conversation_view: false, ..UserPreferences::default() };
        let vm = page(server, prefs);
        vm.initialize().await;
        until(&vm, |s| s.messages.len() == 2 && !s.is_loading_list).await;
        vm
    }

    #[tokio::test(start_paused = true)]
    async fn quick_filters_narrow_the_list_and_the_title_says_so() {
        let server = FakeEwsServer::new();
        let vm = open(&server, &inbox_only()).await;
        server.on("FindItem", &items(&[("B", false)])).on("FindItem", &items(&[("B", false), ("A", true)]));

        vm.set_filter(MailFilter::Unread, true);
        until(&vm, |s| !s.is_loading_list && s.messages.len() == 1).await;

        assert_eq!(query_of(&server.requests().into_iter().rfind(|r| r.name == "FindItem").unwrap()).as_deref(), Some("isread:false"));
        vm.state().read(|s| {
            assert!(s.messages.iter().all(|m| !m.is_read));
            assert_eq!(s.list_title(), "Gelen Kutusu");
            assert_eq!(s.list_title_detail(), "· Okunmamış · 1 sonuç");
            assert!(!s.show_conversation_toggle());
        });

        vm.set_filter(MailFilter::Unread, false);
        until(&vm, |s| !s.is_loading_list && s.messages.len() == 2).await;
        vm.state().read(|s| {
            assert_eq!(s.list_title_detail(), "");
            assert!(s.show_conversation_toggle());
        });
    }

    #[tokio::test(start_paused = true)]
    async fn a_search_in_all_folders_shows_where_each_result_is() {
        let server = FakeEwsServer::new();
        let vm = open(&server, &some_folders()).await;
        server.on("FindItem", &items(&[("R1", true), ("R2", true)]));

        vm.search("  meeting agenda ").await;

        assert_eq!(query_of(&server.requests().into_iter().rfind(|r| r.name == "FindItem").unwrap()).as_deref(), Some("meeting agenda"));
        vm.state().read(|s| {
            assert_eq!(s.messages.len(), 2); // the inbox
            assert!(s.messages.iter().all(|m| !m.has_result_folder()));
            assert_eq!(s.list_title(), "“meeting agenda”");
            assert_eq!(s.highlight_terms, ["meeting", "agenda"]);
            assert_eq!(s.status_text, ""); // the count is in the title
        });

        // Inbox, Sent Items, Projeler and Rotalar are searched; Deleted Items is not.
        for _ in 0..4 {
            server.on_fn("FindItem", |request| match folder_of(request).as_str() {
                "INBOX" => items(&[("R1", true), ("R2", true)]),
                "SENT" => items(&[("S1", true)]),
                _ => items(&[]),
            });
        }
        vm.set_search_scope(SearchScope::AllFolders);
        until(&vm, |s| !s.is_loading_list && s.messages.len() == 3).await;

        let searched: Vec<String> = server.requests().into_iter().filter(|r| r.name == "FindItem").skip(2).map(|r| folder_of(&r)).collect();
        assert_eq!(searched.len(), 4);
        assert!(!searched.contains(&"DELETED".to_owned()));
        vm.state().read(|s| {
            let sent = s.messages.iter().find(|m| m.id.id == "S1").unwrap();
            assert_eq!(sent.result_folder.as_ref().map(|f| f.display_name.as_str()), Some("Gönderilmiş Öğeler"));
            assert!(sent.has_result_folder());
            assert_eq!(s.list_title_detail(), "· 3 sonuç");
        });
        assert!(vm.session().preferences.read(|p| p.search_all_folders));

        // Clearing the box ends the search.
        server.on("FindItem", &items(&[("B", false), ("A", true)]));
        vm.set_search_text("");
        until(&vm, |s| !s.is_loading_list && !s.is_search_active() && s.messages.len() == 2).await;
        vm.state().read(|s| {
            assert_eq!(s.list_title(), "Gelen Kutusu");
            assert!(s.messages.iter().all(|m| !m.has_result_folder()));
            assert!(s.highlight_terms.is_empty());
        });
    }

    fn later(seconds: u64, body: &str) -> FakeReply {
        FakeReply::After(Duration::from_secs(seconds), Box::new(FakeReply::Status(200, envelope(body))))
    }

    #[tokio::test(start_paused = true)]
    async fn a_newer_search_replaces_an_older_slower_one() {
        let server = FakeEwsServer::new();
        let vm = open(&server, &inbox_only()).await;
        server.on_reply("FindItem", later(5, &items(&[("OLD", true)]))).on("FindItem", &items(&[("NEW", true)]));

        let slow = {
            let vm = vm.clone();
            tokio::spawn(async move { vm.search("eski").await })
        };
        settle().await;
        vm.search("yeni").await;
        slow.await.unwrap();
        tokio::time::sleep(Duration::from_secs(10)).await;
        settle().await;

        assert_eq!(ids(&vm), ["NEW"]);
        assert_eq!(vm.state().read(|s| s.list_title()), "“yeni”");
    }

    #[tokio::test(start_paused = true)]
    async fn status_line_is_hidden_while_searching() {
        let server = FakeEwsServer::new();
        let vm = open(&server, &inbox_only()).await;
        assert_eq!(vm.state().read(|s| s.status_text.clone()), "2 öğe");
        server.on("FindItem", &items(&[("B", false)])).on("FindItem", &items(&[("B", false), ("A", true)]));

        vm.search("rapor").await;
        vm.state().read(|s| {
            assert_eq!(s.status_text, "");
            assert_eq!(s.list_title_detail(), "· 1 sonuç");
        });

        vm.clear_search().await;
        vm.state().read(|s| {
            assert_eq!(s.status_text, "2 öğe");
            assert_eq!(s.search_text, "");
            assert!(!s.is_search_active());
        });
    }

    #[test]
    fn a_persons_messages_are_searched_by_address() {
        assert_eq!(from(" ayse@sirket.com ").as_deref(), Some("from:ayse@sirket.com"));
        for not_an_address in ["", "Ayşe Kaya", "/o=Org/cn=ayse", "a b@sirket.com", "\"a@sirket.com", "a@sirket.com\u{a0}"] {
            let trimmed = not_an_address.trim() != not_an_address;
            assert_eq!(from(not_an_address).is_some(), trimmed, "{not_an_address:?}");
        }
    }

    #[tokio::test(start_paused = true)]
    async fn another_folder_ends_the_search() {
        let server = FakeEwsServer::new();
        let vm = open(&server, &some_folders()).await;
        server.on("FindItem", &items(&[("B", false)])).on("FindItem", &items(&[("S1", true)]));
        vm.set_search_text("rapor");
        vm.search("rapor").await;
        vm.set_filter(MailFilter::Attachments, true);
        settle().await;

        vm.select_folder("SENT");
        until(&vm, |s| !s.is_loading_list && s.messages.len() == 1 && s.messages[0].id.id == "S1").await;

        let last = server.requests().into_iter().rfind(|r| r.name == "FindItem").unwrap();
        assert_eq!(query_of(&last), None);
        vm.state().read(|s| {
            assert!(!s.is_search_active());
            assert_eq!(s.search_text, "");
            assert!(s.highlight_terms.is_empty());
        });
    }
}
