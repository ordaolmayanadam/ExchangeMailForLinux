//! Finding a setting by typing part of its name (C# `SettingsSearch` and the page's index): every word of the query
//! must appear in the name, the description or the keys, case and Turkish letters aside ("gorunum" finds "Görünüm").

use super::layout::{section, CardId, CardKind, Entry, LinuxCards, Section};
use super::shortcut_list::shortcuts;
use crate::strings::text;

/// At most this many results under the box.
pub const MAX_RESULTS: usize = 12;

/// One row under the search box.
#[derive(Debug, Clone, PartialEq)]
pub struct SearchResult {
    pub card: CardId,
    /// The expander to open first.
    pub parent: Option<CardId>,
    pub section: Section,
    pub header: String,
    /// Where it is: the section, then the group or the expander ("Posta › Yeni posta").
    pub path: String,
    pub icon: &'static str,
    /// A shortcut's keys (its first alternative).
    pub keys: Vec<&'static str>,
    /// The searched words in `header`, as (start, length) in characters.
    pub marks: Vec<(usize, usize)>,
    /// A shortcut row: its place in the list, groups counted through.
    pub shortcut: Option<usize>,
}

/// Lower case without Turkish letters: ç→c, ğ→g, ı/İ/I→i, ö→o, ş→s, ü→u; one character for one.
fn fold_chars(text: &str) -> Vec<char> {
    text.chars()
        .map(|c| match c {
            'ç' | 'Ç' => 'c',
            'ğ' | 'Ğ' => 'g',
            'ı' | 'İ' | 'I' => 'i',
            'ö' | 'Ö' => 'o',
            'ş' | 'Ş' => 's',
            'ü' | 'Ü' => 'u',
            _ => c.to_lowercase().next().filter(|_| c.to_lowercase().count() == 1).unwrap_or(c),
        })
        .collect()
}

pub fn fold(text: &str) -> String {
    fold_chars(text).into_iter().collect::<String>().trim().to_owned()
}

fn words(query: &str) -> Vec<Vec<char>> {
    fold(query).split(' ').filter(|w| !w.is_empty()).map(|w| w.chars().collect()).collect()
}

/// Every word of the query is in one of the texts; an empty query matches nothing.
pub fn matches(query: &str, texts: &[Option<&str>]) -> bool {
    let words = words(query);
    if words.is_empty() {
        return false;
    }
    let haystack: Vec<char> = fold_chars(&texts.iter().flatten().copied().collect::<Vec<_>>().join(" "));
    words.iter().all(|w| find(&haystack, w, 0).is_some())
}

fn find(haystack: &[char], word: &[char], from: usize) -> Option<usize> {
    if word.is_empty() || word.len() > haystack.len() {
        return None;
    }
    (from..=haystack.len() - word.len()).find(|&at| haystack[at..at + word.len()] == *word)
}

/// Where the query's words are in `text`, for marking them: (start, length) in characters, sorted, overlaps joined.
pub fn match_ranges(query: &str, text: &str) -> Vec<(usize, usize)> {
    let folded = fold_chars(text);
    let mut found: Vec<(usize, usize)> = Vec::new();
    for word in words(query) {
        let mut from = 0;
        while let Some(at) = find(&folded, &word, from) {
            found.push((at, at + word.len()));
            from = at + word.len();
        }
    }
    found.sort_unstable();
    let mut ranges: Vec<(usize, usize)> = Vec::new();
    for (start, end) in found {
        match ranges.last_mut() {
            Some(last) if start <= last.0 + last.1 => last.1 = last.1.max(end - last.0),
            _ => ranges.push((start, end - start)),
        }
    }
    ranges
}

struct Indexed {
    result: SearchResult,
    description: Option<String>,
}

/// Every card with a title and every keyboard shortcut, in the order of the sections and the page. `account` is the
/// account card's address and description, which stand for its title.
fn index(linux: LinuxCards, account: (&str, &str)) -> Vec<Indexed> {
    let mut entries = Vec::new();
    let item = |card, parent, section, header: String, path: String, icon, description: Option<String>| Indexed {
        result: SearchResult { card, parent, section, header, path, icon, keys: Vec::new(), marks: Vec::new(), shortcut: None },
        description,
    };
    for s in Section::ALL {
        let mut group: Option<&'static str> = None;
        for entry in section(s, linux) {
            let card = match entry {
                Entry::Group(title) => {
                    group = Some(text(title));
                    continue;
                }
                Entry::Restart(_) => continue,
                Entry::Card(card) => card,
            };
            let path = group.map_or_else(|| s.list_name().to_owned(), |g| format!("{} › {g}", s.list_name()));
            let icon = if card.icon.is_empty() { s.icon() } else { card.icon };
            let description = card.description.map(|d| text(d).to_owned());
            let header = match (card.id, card.header) {
                (_, Some(h)) => text(h).to_owned(),
                (CardId::Account, None) => {
                    entries.push(item(card.id, None, s, account.0.to_owned(), path, icon, Some(account.1.to_owned())));
                    continue;
                }
                (CardId::About, None) => crate::app_info::NAME.to_owned(),
                (_, None) => continue,
            };
            entries.push(item(card.id, None, s, header.clone(), path, icon, description));
            if card.kind != CardKind::Expander {
                continue;
            }
            let inside = format!("{} › {header}", s.list_name());
            for child in &card.children {
                if let Some(h) = child.header {
                    let child_icon = if child.icon.is_empty() { icon } else { child.icon };
                    entries.push(item(child.id, Some(card.id), s, text(h).to_owned(), inside.clone(), child_icon, child.description.map(|d| text(d).to_owned())));
                }
            }
            if card.id == CardId::Shortcuts {
                for (n, shortcut) in shortcuts().into_iter().flat_map(|g| g.items).enumerate() {
                    let mut row = item(card.id, Some(card.id), s, text(shortcut.action).to_owned(), inside.clone(), icon, None);
                    row.result.keys = shortcut.alternatives[0].clone();
                    row.result.shortcut = Some(n);
                    entries.push(row);
                }
            }
        }
    }
    entries
}

/// The settings the query finds, at most [`MAX_RESULTS`], with the searched words marked.
pub fn search(query: &str, linux: LinuxCards, account: (&str, &str)) -> Vec<SearchResult> {
    find_in(index(linux, account), query, MAX_RESULTS)
}

/// All of them without the rows of the shortcut list, for the command palette, which has the commands themselves.
pub fn search_cards(query: &str, linux: LinuxCards, account: (&str, &str)) -> Vec<SearchResult> {
    find_in(index(linux, account).into_iter().filter(|e| e.result.shortcut.is_none()).collect(), query, usize::MAX)
}

fn find_in(entries: Vec<Indexed>, query: &str, at_most: usize) -> Vec<SearchResult> {
    entries
        .into_iter()
        .filter(|e| {
            let keys = e.result.keys.join("+");
            matches(query, &[Some(&e.result.header), e.description.as_deref(), Some(&keys)])
        })
        .take(at_most)
        .map(|mut e| {
            e.result.marks = match_ranges(query, &e.result.header);
            e.result
        })
        .collect()
}
