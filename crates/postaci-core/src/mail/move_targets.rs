//! The folders offered by Move (C# `MoveTargets`, `MoveEntry`): the recently used ones first, the rest in folder
//! order, searchable.

use crate::mail::folders::FolderViewModel;
use crate::strings::{text, S};
use postaci_ews::model::WellKnownFolder;

/// Recently used folders remembered (and offered at the top).
pub const RECENT_KEPT: usize = 3;

/// A line of the Move list: a folder (indented by `indent` levels), a heading, a separator, or a note (a heading's
/// look, as "no matching folder").
#[derive(Debug, Clone, PartialEq, Default)]
pub struct MoveEntry {
    pub folder: Option<FolderViewModel>,
    pub header: Option<&'static str>,
    pub is_separator: bool,
    pub indent: usize,
}

impl MoveEntry {
    fn folder(folder: &FolderViewModel, indent: usize) -> MoveEntry {
        MoveEntry { folder: Some(folder.clone()), indent, ..MoveEntry::default() }
    }

    fn header(s: S) -> MoveEntry {
        MoveEntry { header: Some(text(s)), ..MoveEntry::default() }
    }

    fn separator() -> MoveEntry {
        MoveEntry { is_separator: true, ..MoveEntry::default() }
    }

    pub fn is_folder(&self) -> bool {
        self.folder.is_some()
    }

    pub fn is_header(&self) -> bool {
        self.header.is_some()
    }

    pub fn text(&self) -> String {
        self.folder.as_ref().map(FolderViewModel::display_name).or_else(|| self.header.map(str::to_owned)).unwrap_or_default()
    }

    /// The left margin of a folder line.
    pub fn indent_width(&self) -> f64 {
        self.indent as f64 * 16.0
    }
}

/// Where mail can be moved, in folder order with Junk Email last. Not Drafts or the Outbox (their items are edited or
/// on their way out), not Deleted Items or the folders in it (Delete does that), not `except` (the open folder).
pub fn all(folders: &[FolderViewModel], except: Option<&str>) -> Vec<FolderViewModel> {
    let mut targets = Vec::new();
    let mut junk = None;
    let mut skip_below: Option<usize> = None;
    for folder in folders {
        if skip_below.is_some_and(|depth| folder.depth > depth) {
            continue;
        }
        skip_below = None;
        let excepted = except == Some(folder.id.as_str());
        match folder.well_known {
            WellKnownFolder::DeletedItems => skip_below = Some(folder.depth),
            WellKnownFolder::Drafts | WellKnownFolder::Outbox => {}
            WellKnownFolder::JunkEmail => {
                if !excepted {
                    junk = Some(folder.clone());
                }
            }
            _ if !excepted => targets.push(folder.clone()),
            _ => {}
        }
    }
    targets.extend(junk);
    targets
}

/// The remembered folders that are still there and offered, most recent first.
pub fn recent(targets: &[FolderViewModel], recent_ids: &[String]) -> Vec<FolderViewModel> {
    recent_ids.iter().filter_map(|id| targets.iter().find(|f| &f.id == id).cloned()).take(RECENT_KEPT).collect()
}

fn lower(s: &str) -> String {
    s.chars().map(|c| match c {
        'I' => 'ı',
        'İ' => 'i',
        _ => c.to_lowercase().next().unwrap_or(c),
    }).collect()
}

/// Folders whose name contains `filter` (ignoring case), those starting with it first.
pub fn matching(targets: &[FolderViewModel], filter: &str) -> Vec<FolderViewModel> {
    let wanted = lower(filter.trim());
    if wanted.is_empty() {
        return targets.to_vec();
    }
    let mut found: Vec<(bool, FolderViewModel)> =
        targets.iter().filter_map(|f| lower(&f.display_name()).find(&wanted).map(|at| (at != 0, f.clone()))).collect();
    found.sort_by_key(|(later, _)| *later);
    found.into_iter().map(|(_, f)| f).collect()
}

/// The lines of the Move list: with nothing typed, the recently used folders under their heading, then every folder
/// (subfolders indented) with Junk Email set apart at the end; with `filter` typed, the matching folders only, or a
/// line saying there are none.
pub fn entries(targets: &[FolderViewModel], recent_ids: &[String], filter: &str) -> Vec<MoveEntry> {
    if !filter.trim().is_empty() {
        let found = matching(targets, filter);
        if found.is_empty() {
            return vec![MoveEntry::header(S::Mail_MoveNoMatch)];
        }
        return found.iter().map(|f| MoveEntry::folder(f, 0)).collect();
    }
    let mut list = Vec::new();
    let recent = recent(targets, recent_ids);
    if !recent.is_empty() {
        list.push(MoveEntry::header(S::Mail_MoveRecent));
        list.extend(recent.iter().map(|f| MoveEntry::folder(f, 0)));
        list.push(MoveEntry::separator());
    }
    for folder in targets {
        let junk = folder.well_known == WellKnownFolder::JunkEmail;
        if junk && list.last().is_some_and(|e: &MoveEntry| !e.is_separator) {
            list.push(MoveEntry::separator());
        }
        list.push(MoveEntry::folder(folder, if junk { 0 } else { folder.depth }));
    }
    list
}

/// The remembered folders after a move to `folder_id`.
pub fn remember(recent_ids: &[String], folder_id: &str) -> Vec<String> {
    std::iter::once(folder_id.to_owned()).chain(recent_ids.iter().filter(|id| *id != folder_id).cloned()).take(RECENT_KEPT).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use postaci_ews::model::WellKnownFolder;

    fn folder(id: &str, kind: WellKnownFolder, depth: usize) -> FolderViewModel {
        FolderViewModel { id: id.into(), name: id.into(), well_known: kind, depth, ..FolderViewModel::default() }
    }

    fn ids(list: &[FolderViewModel]) -> Vec<&str> {
        list.iter().map(|f| f.id.as_str()).collect()
    }

    #[test]
    fn move_offers_the_folders_mail_can_go_to() {
        use WellKnownFolder as W;
        let folders = vec![
            folder("inbox", W::Inbox, 0),
            folder("drafts", W::Drafts, 0),
            folder("junk", W::JunkEmail, 0),
            folder("deleted", W::DeletedItems, 0),
            folder("old", W::None, 1),
            folder("outbox", W::Outbox, 0),
            folder("projects", W::None, 0),
            folder("routes", W::None, 1),
            folder("invoices", W::None, 0),
        ];

        let targets = all(&folders, Some("inbox"));
        assert_eq!(ids(&targets), ["projects", "routes", "invoices", "junk"]);

        let list = entries(&targets, &["invoices".into(), "gone".into()], "");
        let shape: Vec<String> = list
            .iter()
            .map(|e| match (&e.folder, e.header, e.is_separator) {
                (Some(f), _, _) => f.id.clone(),
                (None, Some(_), _) => "Recent".into(),
                (None, None, true) => String::new(),
                _ => "?".into(),
            })
            .collect();
        assert_eq!(shape, ["Recent", "invoices", "", "projects", "routes", "invoices", "", "junk"]);
        assert_eq!(list[0].text(), "Son kullanılanlar");
        assert_eq!(list.iter().find(|e| e.folder.as_ref().is_some_and(|f| f.id == "routes")).unwrap().indent, 1);
        assert_eq!(list.iter().find(|e| e.folder.as_ref().is_some_and(|f| f.id == "routes")).unwrap().indent_width(), 16.0);

        let found = entries(&targets, &[], "rou");
        assert_eq!(found.iter().filter_map(|e| e.folder.as_ref().map(|f| f.id.as_str())).collect::<Vec<_>>(), ["routes"]);
        let none = entries(&targets, &[], "zzz");
        assert_eq!(none.len(), 1);
        assert!(!none[0].is_folder());
        assert_eq!(none[0].text(), "Eşleşen klasör yok");

        assert_eq!(remember(&["a".into(), "b".into(), "c".into()], "b"), ["b", "a", "c"]);
        assert_eq!(remember(&["a".into(), "b".into(), "c".into()], "d"), ["d", "a", "b"]);
    }

    #[test]
    fn folders_starting_with_the_words_come_first() {
        let targets = vec![folder("a", WellKnownFolder::None, 0), folder("b", WellKnownFolder::None, 0)];
        let mut targets = targets;
        targets[0].name = "Eski Rotalar".into();
        targets[1].name = "rotalar".into();
        assert_eq!(ids(&matching(&targets, " ROTA ")), ["b", "a"]);
    }
}
