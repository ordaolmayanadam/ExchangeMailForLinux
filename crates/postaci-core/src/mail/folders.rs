//! The folder list (C# `FolderViewModel`, `MainViewModel.Folders`).

use crate::format::accessible_join;
use crate::strings::{fmt, text, S};
use postaci_ews::model::{DeleteMode, MailFolder, WellKnownFolder};
use std::collections::HashSet;

/// A row of the folder list.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FolderViewModel {
    pub id: String,
    /// The name the server gives it.
    pub name: String,
    pub depth: usize,
    pub well_known: WellKnownFolder,
    pub unread_count: i32,
    pub total_count: i32,
    /// The folder that holds this one; none at the top.
    pub parent_id: Option<String>,
    pub has_children: bool,
    /// Its subfolders are listed under it (a folder without any counts as open).
    pub is_expanded: bool,
}

impl FolderViewModel {
    /// Standard folders in the interface language; the server names them in the mailbox's language.
    pub fn display_name(&self) -> String {
        match self.well_known {
            WellKnownFolder::Inbox => text(S::Folder_Inbox).to_owned(),
            WellKnownFolder::Drafts => text(S::Folder_Drafts).to_owned(),
            WellKnownFolder::SentItems => text(S::Folder_SentItems).to_owned(),
            WellKnownFolder::DeletedItems => text(S::Folder_DeletedItems).to_owned(),
            WellKnownFolder::JunkEmail => text(S::Folder_JunkEmail).to_owned(),
            WellKnownFolder::Outbox => text(S::Folder_Outbox).to_owned(),
            WellKnownFolder::None => self.name.clone(),
        }
    }

    /// Folders whose list shows recipients rather than the sender.
    pub fn shows_recipients(&self) -> bool {
        matches!(self.well_known, WellKnownFolder::SentItems | WellKnownFolder::Drafts | WellKnownFolder::Outbox)
    }

    /// Unread mail that counts here: none in Sent Items and the Outbox.
    pub fn own_unread(&self) -> i32 {
        if matches!(self.well_known, WellKnownFolder::SentItems | WellKnownFolder::Outbox) { 0 } else { self.unread_count.max(0) }
    }

    /// Its messages count as read or unread (not Sent Items, Drafts, the Outbox).
    pub fn counts_unread(&self) -> bool {
        !self.shows_recipients()
    }

    pub fn toggle_label(&self) -> &'static str {
        text(if self.is_expanded { S::Folder_Collapse } else { S::Folder_Expand })
    }
}

/// A folder's icon (C# `FolderViewModel.Glyph`).
pub fn folder_icon(kind: WellKnownFolder) -> &'static str {
    match kind {
        WellKnownFolder::Inbox => "inbox",
        WellKnownFolder::Drafts => "draft",
        WellKnownFolder::SentItems => "send",
        WellKnownFolder::DeletedItems => "trash",
        WellKnownFolder::JunkEmail => "triangle-alert",
        WellKnownFolder::Outbox => "outbox",
        WellKnownFolder::None => "folder",
    }
}

/// How a folder is emptied: Deleted Items, Junk Email and what is under them for good, the others into Deleted Items.
/// None where it is not offered: the inbox, and what is still to be sent.
pub fn emptying(folders: &[FolderViewModel], id: &str) -> Option<DeleteMode> {
    let find = |id: &str| folders.iter().find(|f| f.id == id);
    let folder = find(id)?;
    if matches!(folder.well_known, WellKnownFolder::Inbox | WellKnownFolder::Drafts | WellKnownFolder::Outbox) {
        return None;
    }
    let mut above = Some(folder);
    while let Some(f) = above {
        if matches!(f.well_known, WellKnownFolder::DeletedItems | WellKnownFolder::JunkEmail) {
            return Some(DeleteMode::SoftDelete);
        }
        above = f.parent_id.as_deref().and_then(find);
    }
    Some(DeleteMode::MoveToDeletedItems)
}

/// The tree as a list, each folder followed by its subfolders; the folders in `collapsed` are closed.
pub fn flatten_tree(tree: &[MailFolder], collapsed: &HashSet<String>) -> Vec<FolderViewModel> {
    fn walk(folders: &[MailFolder], parent: Option<&str>, depth: usize, collapsed: &HashSet<String>, out: &mut Vec<FolderViewModel>) {
        for f in folders {
            out.push(FolderViewModel {
                id: f.id.clone(),
                name: f.display_name.clone(),
                depth,
                well_known: f.well_known,
                unread_count: f.unread_count,
                total_count: f.total_count,
                parent_id: parent.map(str::to_owned),
                has_children: !f.children.is_empty(),
                is_expanded: f.children.is_empty() || !collapsed.contains(&f.id),
            });
            walk(&f.children, Some(&f.id), depth + 1, collapsed, out);
        }
    }
    let mut out = Vec::new();
    walk(tree, None, 0, collapsed, &mut out);
    out
}

/// The folders under `list[index]`, however deep: the rows after it that are deeper.
pub fn descendants(list: &[FolderViewModel], index: usize) -> &[FolderViewModel] {
    let depth = list[index].depth;
    let end = list[index + 1..].iter().position(|f| f.depth <= depth).map_or(list.len(), |n| index + 1 + n);
    &list[index + 1..end]
}

/// `list[index]` is under `list[ancestor]`, however deep.
pub fn is_inside(list: &[FolderViewModel], index: usize, ancestor: usize) -> bool {
    ancestor < index && descendants(list, ancestor).len() >= index - ancestor
}

/// The rows the folder list shows: every folder but those inside a closed one.
pub fn visible(list: &[FolderViewModel]) -> Vec<usize> {
    let mut shown = Vec::new();
    let mut hide_deeper_than: Option<usize> = None;
    for (i, f) in list.iter().enumerate() {
        if let Some(d) = hide_deeper_than {
            if f.depth > d {
                continue;
            }
            hide_deeper_than = None;
        }
        shown.push(i);
        if !f.is_expanded {
            hide_deeper_than = Some(f.depth);
        }
    }
    shown
}

/// The count on the row: a closed folder adds its subfolders' unread mail, which is out of sight.
pub fn shown_unread(list: &[FolderViewModel], index: usize) -> i32 {
    let f = &list[index];
    let hidden = if f.is_expanded { 0 } else { descendants(list, index).iter().map(FolderViewModel::own_unread).sum() };
    f.own_unread() + hidden
}

pub fn has_unread(list: &[FolderViewModel], index: usize) -> bool {
    shown_unread(list, index) > 0
}

pub fn unread_text(list: &[FolderViewModel], index: usize) -> String {
    let n = shown_unread(list, index);
    if n > 0 { n.to_string() } else { String::new() }
}

/// What a screen reader says for the row: the name, open or closed, the unread count.
pub fn accessible_name(list: &[FolderViewModel], index: usize) -> String {
    let f = &list[index];
    let state = match (f.has_children, f.is_expanded) {
        (false, _) => "",
        (true, true) => text(S::A11y_Expanded),
        (true, false) => text(S::A11y_Collapsed),
    };
    let n = shown_unread(list, index);
    let unread = if n > 0 { fmt(S::A11y_UnreadCount, &[&n]) } else { String::new() };
    accessible_join(&[&f.display_name(), state, &unread])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::strings::{text, S};
    use postaci_ews::model::{MailFolder, WellKnownFolder};
    use std::collections::HashSet;

    fn folder(id: &str, name: &str, kind: WellKnownFolder, unread: i32, children: Vec<MailFolder>) -> MailFolder {
        MailFolder {
            id: id.into(),
            parent_id: None,
            display_name: name.into(),
            total_count: 10,
            unread_count: unread,
            well_known: kind,
            children,
        }
    }

    fn tree() -> Vec<MailFolder> {
        vec![
            folder("inbox", "Inbox", WellKnownFolder::Inbox, 4, vec![]),
            folder("sent", "Sent Items", WellKnownFolder::SentItems, 2, vec![]),
            folder(
                "projects",
                "Projeler",
                WellKnownFolder::None,
                1,
                vec![folder("routes", "Rotalar", WellKnownFolder::None, 2, vec![folder("deep", "Derin", WellKnownFolder::None, 0, vec![])])],
            ),
            folder("deleted", "Deleted Items", WellKnownFolder::DeletedItems, 0, vec![]),
            folder("junk", "Junk", WellKnownFolder::JunkEmail, 0, vec![]),
        ]
    }

    fn ids(list: &[FolderViewModel], picks: &[usize]) -> Vec<String> {
        picks.iter().map(|i| list[*i].id.clone()).collect()
    }

    fn at(list: &[FolderViewModel], id: &str) -> usize {
        list.iter().position(|f| f.id == id).unwrap()
    }

    #[test]
    fn each_folder_is_followed_by_its_subfolders() {
        let list = flatten_tree(&tree(), &HashSet::new());
        let all: Vec<_> = list.iter().map(|f| (f.id.as_str(), f.depth)).collect();
        assert_eq!(all, [("inbox", 0), ("sent", 0), ("projects", 0), ("routes", 1), ("deep", 2), ("deleted", 0), ("junk", 0)]);
        assert_eq!(list[at(&list, "routes")].parent_id.as_deref(), Some("projects"));
        assert!(list[at(&list, "projects")].has_children);
        assert!(list[at(&list, "deep")].is_expanded); // a folder without subfolders counts as open
        assert!(is_inside(&list, at(&list, "deep"), at(&list, "projects")));
        assert!(!is_inside(&list, at(&list, "projects"), at(&list, "deep")));
    }

    #[test]
    fn standard_folders_use_the_interface_language() {
        let list = flatten_tree(&tree(), &HashSet::new());
        assert_eq!(list[0].display_name(), text(S::Folder_Inbox));
        assert_eq!(list[at(&list, "deleted")].display_name(), text(S::Folder_DeletedItems));
        assert_eq!(list[at(&list, "projects")].display_name(), "Projeler");
        assert!(list[at(&list, "sent")].shows_recipients());
        assert!(!list[0].shows_recipients());
    }

    #[test]
    fn children_of_a_collapsed_folder_are_not_listed() {
        let collapsed: HashSet<String> = ["projects".to_owned()].into();
        let list = flatten_tree(&tree(), &collapsed);
        assert_eq!(ids(&list, &visible(&list)), ["inbox", "sent", "projects", "deleted", "junk"]);
        let open = flatten_tree(&tree(), &HashSet::new());
        assert_eq!(visible(&open).len(), open.len());
        // A closed folder deeper down hides only its own subfolders.
        let routes_closed = flatten_tree(&tree(), &["routes".to_owned()].into());
        assert_eq!(ids(&routes_closed, &visible(&routes_closed)), ["inbox", "sent", "projects", "routes", "deleted", "junk"]);
    }

    #[test]
    fn a_closed_folder_shows_its_subfolders_unread_mail() {
        let mut list = flatten_tree(&tree(), &HashSet::new());
        let projects = at(&list, "projects");
        assert_eq!(unread_text(&list, projects), "1");
        list[projects].is_expanded = false;
        assert_eq!(unread_text(&list, projects), "3");
        assert!(accessible_name(&list, projects).contains(text(S::A11y_Collapsed)));
        let routes = at(&list, "routes");
        list[routes].unread_count = 0;
        assert_eq!(unread_text(&list, projects), "1");
    }

    #[test]
    fn sent_items_and_the_outbox_show_no_unread_count() {
        let list = flatten_tree(&tree(), &HashSet::new());
        assert_eq!(unread_text(&list, at(&list, "sent")), "");
        assert!(!has_unread(&list, at(&list, "sent")));
    }

    #[test]
    fn folder_rows_have_names() {
        let list = flatten_tree(&[folder("f", "Projeler", WellKnownFolder::None, 2, vec![])], &HashSet::new());
        assert_eq!(accessible_name(&list, 0), "Projeler, 2 okunmamış");
    }

    #[test]
    fn a_folder_is_emptied_into_deleted_items_or_for_good() {
        let list = flatten_tree(&tree(), &HashSet::new());
        let for_good: Vec<_> = list.iter().filter(|f| emptying(&list, &f.id) == Some(DeleteMode::SoftDelete)).map(|f| f.id.as_str()).collect();
        assert_eq!(for_good, ["deleted", "junk"]);
        for well_known in [WellKnownFolder::Inbox, WellKnownFolder::Drafts, WellKnownFolder::Outbox] {
            let list = flatten_tree(&[folder("f", "F", well_known, 0, vec![folder("sub", "Alt", WellKnownFolder::None, 0, vec![])])], &HashSet::new());
            assert_eq!(emptying(&list, "f"), None, "{well_known:?}: new mail and what is not sent yet");
            assert_eq!(emptying(&list, "sub"), Some(DeleteMode::MoveToDeletedItems), "a folder in {well_known:?}");
        }
        assert_eq!(emptying(&list, "sent"), Some(DeleteMode::MoveToDeletedItems));
        assert_eq!(emptying(&list, "projects"), Some(DeleteMode::MoveToDeletedItems));
        assert_eq!(emptying(&list, "yok"), None);
        // What is under Deleted Items or Junk Email is on its way out already, however deep.
        let deep = folder("a", "A", WellKnownFolder::None, 0, vec![folder("b", "B", WellKnownFolder::None, 0, vec![])]);
        let list = flatten_tree(&[folder("d", "D", WellKnownFolder::DeletedItems, 0, vec![deep])], &HashSet::new());
        assert_eq!((emptying(&list, "a"), emptying(&list, "b")), (Some(DeleteMode::SoftDelete), Some(DeleteMode::SoftDelete)));
    }

    #[test]
    fn sent_mail_has_no_unread() {
        let list = flatten_tree(&tree(), &HashSet::new());
        assert!(list[0].counts_unread());
        assert!(!list[at(&list, "sent")].counts_unread());
    }
}
