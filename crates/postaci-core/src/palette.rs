//! The command palette (Ctrl+K; only the Linux version has it): what can be done, opened or found with the words typed,
//! in groups, the likeliest first. The words match as in the settings' search: each one somewhere in the name, case and
//! Turkish letters aside ("tasi fatura" finds "Faturalar klasörüne taşı").

use crate::compose::recipients::try_parse;
use crate::mail::folders::{folder_icon, FolderViewModel};
use crate::mail::list::MailState;
use crate::mail::move_targets;
use crate::settings_page::layout::LinuxCards;
use crate::settings_page::search::{self, fold, match_ranges, matches, SearchResult};
use crate::settings_page::shortcut_list::shortcuts;
use crate::strings::{fmt, text, S};
use postaci_ews::model::{MailboxAddress, WellKnownFolder};

/// At most this many lines in a group once something is typed.
pub const MAX_IN_GROUP: usize = 6;

/// The page shown under the palette: its commands come first, and what needs the open message only there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    Mail,
    Calendar,
    Contacts,
    Settings,
}

/// What a line does.
#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    NewMail,
    NewEvent,
    NewContact,
    Reply,
    ReplyAll,
    Forward,
    Delete,
    MarkRead,
    MarkUnread,
    Print,
    SendReceive,
    GoTo(Place),
    GoToToday,
    OpenFolder(String),
    /// The selected messages go to this folder.
    MoveTo(String),
    /// A new message to the person.
    WriteTo(MailboxAddress),
    Setting(Box<SearchResult>),
    SearchMail(String),
}

/// One line of the palette.
#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub action: Action,
    pub title: String,
    /// Under or beside the title: where a folder or a setting is, a person's address.
    pub detail: String,
    pub icon: &'static str,
    /// The shortcut that does the same here.
    pub keys: Vec<&'static str>,
    /// The typed words in the title, as (start, length) in characters.
    pub marks: Vec<(usize, usize)>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Group {
    pub title: S,
    pub items: Vec<Item>,
}

/// The directory's answer: the words asked for and the people found.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct People {
    pub asked: String,
    pub found: Vec<MailboxAddress>,
}

/// What the lines are made from.
pub struct Context<'a> {
    pub place: Place,
    pub mail: &'a MailState,
    /// The folders messages were last moved to.
    pub recent_moves: &'a [String],
    pub linux: LinuxCards,
    /// The account card's address and description (`settings_page::search`).
    pub account: (&'a str, &'a str),
    pub people: &'a People,
}

/// How well a line fits, the best first; none when a word is nowhere in it.
fn rank(query: &str, title: &str, detail: &str) -> Option<u8> {
    // "takvime" finds "Takvim'e git": nobody types the apostrophe.
    let plain = |s: &str| s.replace(['\'', '’'], "");
    let (title, query) = (plain(title), plain(query));
    if !matches(&query, &[Some(&title), Some(&plain(detail))]) {
        return None;
    }
    let (title, query) = (fold(&title), fold(&query));
    let words: Vec<&str> = query.split_whitespace().collect();
    let begins = |w: &&str| title.split(|c: char| !c.is_alphanumeric()).any(|t| t.starts_with(w));
    Some(if title.starts_with(&query) {
        0
    } else if words.iter().all(begins) {
        1
    } else if words.iter().all(|w| title.contains(w)) {
        2
    } else {
        3
    })
}

/// A shortcut's keys, as the list in Settings has them.
fn keys_of(action: S) -> Vec<&'static str> {
    shortcuts().into_iter().flat_map(|g| g.items).find(|i| i.action == action).map(|i| i.alternatives[0].clone()).unwrap_or_default()
}

fn line(action: Action, title: impl Into<String>, icon: &'static str) -> Item {
    Item { action, title: title.into(), detail: String::new(), icon, keys: Vec::new(), marks: Vec::new() }
}

/// The commands that can be used now: the page's own "new", what the open message allows, the other pages, the rest.
fn commands(context: &Context<'_>) -> Vec<Item> {
    use Action::*;
    let (place, mail) = (context.place, context.mail);
    // The shortcut is written only where it works.
    let command = |action: Action, title: S, icon, shortcut: Option<S>| Item { keys: shortcut.map(keys_of).unwrap_or_default(), ..line(action, text(title), icon) };
    let on = |p: Place, shortcut: S| (place == p).then_some(shortcut);
    let mut new = vec![
        command(NewMail, S::Mail_New, "pen", on(Place::Mail, S::Mail_New)),
        command(NewEvent, S::Calendar_NewEvent, "calendar-days", on(Place::Calendar, S::Shortcuts_NewEvent)),
        // The contacts page's Ctrl+N is not in the list of shortcuts, as on Windows.
        Item { keys: if place == Place::Contacts { vec!["Ctrl", "N"] } else { Vec::new() }, ..command(NewContact, S::Contacts_New, "user-plus", None) },
    ];
    match place {
        Place::Calendar => new.swap(0, 1),
        Place::Contacts => new.rotate_right(1),
        Place::Mail | Place::Settings => {}
    }
    let mut list = vec![new.remove(0)];
    if place == Place::Mail {
        if mail.can_respond() {
            list.push(command(Reply, S::Mail_Reply, "reply", Some(S::Mail_Reply)));
            list.push(command(ReplyAll, S::Mail_ReplyAll, "reply-all", Some(S::Mail_ReplyAll)));
            list.push(command(Forward, S::Mail_Forward, "forward", Some(S::Mail_Forward)));
        }
        if mail.has_selection() {
            list.push(command(Delete, S::Common_Delete, "trash", Some(S::Common_Delete)));
        }
        if mail.can_mark_read() {
            list.push(command(MarkRead, S::Mail_MarkRead, "mail-open", Some(S::Mail_MarkRead)));
        }
        if mail.can_mark_unread() {
            list.push(command(MarkUnread, S::Mail_MarkUnread, "mail", Some(S::Mail_MarkUnread)));
        }
        if mail.has_current() {
            list.push(command(Print, S::Shortcuts_Print, "file-text", Some(S::Shortcuts_Print)));
        }
    }
    list.extend(new);
    for (to, title, icon, shortcut) in [
        (Place::Mail, S::Shortcuts_GoToMail, "mail", Some(S::Shortcuts_GoToMail)),
        (Place::Calendar, S::Shortcuts_GoToCalendar, "calendar-days", Some(S::Shortcuts_GoToCalendar)),
        (Place::Contacts, S::Shortcuts_GoToContacts, "users", Some(S::Shortcuts_GoToContacts)),
        (Place::Settings, S::Palette_LinuxGoToSettings, "settings", None),
    ] {
        if to != place {
            list.push(command(GoTo(to), title, icon, shortcut));
        }
    }
    list.push(command(GoToToday, S::Palette_LinuxGoToToday, "calendar-days", None));
    list.push(command(SendReceive, S::Mail_SendReceive, "refresh-cw", on(Place::Mail, S::Mail_SendReceive)));
    list
}

/// The folders a folder lies in, outermost first ("Projeler › 2026").
fn path(folders: &[FolderViewModel], folder: &FolderViewModel) -> String {
    let mut around = Vec::new();
    let mut parent = folder.parent_id.as_deref();
    while let Some(f) = parent.and_then(|id| folders.iter().find(|f| f.id == id)) {
        // A folder is never deeper than the list is long: a loop in what the server says ends here.
        if around.len() == folders.len() {
            break;
        }
        around.push(f.display_name());
        parent = f.parent_id.as_deref();
    }
    around.reverse();
    around.join(" › ")
}

fn open_folder(folders: &[FolderViewModel], folder: &FolderViewModel) -> Item {
    let keys = if folder.well_known == WellKnownFolder::Inbox { keys_of(S::Shortcuts_GoToInbox) } else { Vec::new() };
    Item { detail: path(folders, folder), keys, ..line(Action::OpenFolder(folder.id.clone()), folder.display_name(), folder_icon(folder.well_known)) }
}

/// The folders the selected messages can go to, the last used first; none away from the mail page.
fn moves(context: &Context<'_>, recent_only: bool) -> Vec<Item> {
    let mail = context.mail;
    if context.place != Place::Mail || !mail.has_selection() {
        return Vec::new();
    }
    let targets = move_targets::all(&mail.folders, mail.selected_folder.as_deref());
    let recent = move_targets::recent(&targets, context.recent_moves);
    let others = targets.iter().filter(|t| !recent_only && !recent.iter().any(|r| r.id == t.id));
    recent
        .iter()
        .chain(others)
        .map(|f| Item { detail: path(&mail.folders, f), ..line(Action::MoveTo(f.id.clone()), fmt(S::Mail_MoveToFolder, &[&f.display_name()]), "move") })
        .collect()
}

fn write_to(person: &MailboxAddress) -> Item {
    let name = person.name.as_deref().map(str::trim).filter(|n| !n.is_empty());
    let detail = if name.is_some() { person.address.clone() } else { String::new() };
    Item { detail, ..line(Action::WriteTo(person.clone()), name.unwrap_or(&person.address), "user") }
}

/// The palette's lines for what is typed. With nothing typed: the commands, and the folders last moved to.
pub fn results(query: &str, context: &Context<'_>) -> Vec<Group> {
    let query = query.trim();
    if query.is_empty() {
        let groups = [Group { title: S::Palette_LinuxCommands, items: commands(context) }, Group { title: S::Mail_Move, items: moves(context, true) }];
        return groups.into_iter().filter(|g| !g.items.is_empty()).collect();
    }
    let folders = &context.mail.folders;
    let settings = search::search_cards(query, context.linux, context.account)
        .into_iter()
        .map(|r| Item { detail: r.path.clone(), ..line(Action::Setting(Box::new(r.clone())), r.header, r.icon) });
    // The settings' search also looks in their descriptions: found there, a setting goes last.
    let mut found: Vec<(u8, Group)> = [
        (S::Palette_LinuxCommands, commands(context)),
        (S::Palette_LinuxFolders, folders.iter().map(|f| open_folder(folders, f)).collect()),
        (S::Mail_Move, moves(context, false)),
        (S::Nav_Settings, settings.collect()),
    ]
    .into_iter()
    .filter_map(|(title, items)| {
        let is_settings = title == S::Nav_Settings;
        let mut ranked: Vec<(u8, Item)> =
            items.into_iter().filter_map(|i| rank(query, &i.title, &i.detail).or(is_settings.then_some(4)).map(|r| (r, i))).collect();
        ranked.sort_by_key(|(r, _)| *r);
        ranked.truncate(MAX_IN_GROUP);
        let best = ranked.first()?.0;
        Some((best, Group { title, items: ranked.into_iter().map(|(_, i)| i).collect() }))
    })
    .collect();
    found.sort_by_key(|(best, _)| *best);
    let mut groups: Vec<Group> = found.into_iter().map(|(_, g)| g).collect();
    // The people come late, from the directory: under what is there already, so that no line moves under the hand.
    let fresh = context.people.asked == query;
    let mut people: Vec<Item> = try_parse(query).iter().map(write_to).collect();
    people.extend(context.people.found.iter().filter(|p| fresh || matches(query, &[p.name.as_deref(), Some(&p.address)])).map(write_to));
    people.truncate(MAX_IN_GROUP);
    if !people.is_empty() {
        groups.push(Group { title: S::Palette_LinuxPeople, items: people });
    }
    for item in groups.iter_mut().flat_map(|g| &mut g.items) {
        item.marks = match_ranges(query, &item.title);
    }
    groups.push(Group { title: S::Nav_Mail, items: vec![line(Action::SearchMail(query.to_owned()), fmt(S::Palette_LinuxSearchMail, &[&query]), "search")] });
    groups
}

#[cfg(test)]
mod tests;
