use super::*;
use crate::mail::items::{MessageDetailViewModel, MessageItemViewModel};
use postaci_ews::model::{Importance, ItemId, MailDetail, MailSummary};

fn folder(id: &str, name: &str, kind: WellKnownFolder, depth: usize, parent: Option<&str>) -> FolderViewModel {
    FolderViewModel { id: id.into(), name: name.into(), well_known: kind, depth, parent_id: parent.map(Into::into), ..FolderViewModel::default() }
}

fn folders() -> Vec<FolderViewModel> {
    vec![
        folder("in", "Inbox", WellKnownFolder::Inbox, 0, None),
        folder("fat", "Faturalar", WellKnownFolder::None, 1, Some("in")),
        folder("pro", "Projeler", WellKnownFolder::None, 0, None),
        folder("y26", "2026", WellKnownFolder::None, 1, Some("pro")),
        folder("sent", "Sent", WellKnownFolder::SentItems, 0, None),
        folder("del", "Deleted", WellKnownFolder::DeletedItems, 0, None),
    ]
}

/// The mailbox with nothing open.
fn mailbox() -> MailState {
    MailState { folders: folders(), selected_folder: Some("in".into()), ..MailState::default() }
}

/// An unread message open and selected.
fn reading() -> MailState {
    let summary = MailSummary {
        item_id: ItemId::new("1", None),
        subject: "Rapor".into(),
        from: None,
        display_to: String::new(),
        received: chrono::DateTime::from_timestamp(1_780_000_000, 0).unwrap().into(),
        is_read: false,
        has_attachments: false,
        importance: Importance::Normal,
        preview: String::new(),
        item_class: "IPM.Note".into(),
    };
    let row = MessageItemViewModel::for_message(summary, false);
    let detail = MailDetail {
        item_id: ItemId::new("1", None),
        subject: "Rapor".into(),
        from: None,
        to: vec![],
        cc: vec![],
        bcc: vec![],
        sent: None,
        received: None,
        body: String::new(),
        is_html: true,
        is_read: false,
        importance: Importance::Normal,
        attachments: vec![],
        item_class: None,
    };
    let key = row.key();
    MailState {
        messages: vec![row],
        selection: vec![key.clone()],
        selected_message: Some(key),
        current: Some(MessageDetailViewModel::new(detail, None)),
        ..mailbox()
    }
}

fn find_with(query: &str, place: Place, mail: &MailState, recent: &[String], people: &People) -> Vec<Group> {
    let context = Context { place, mail, recent_moves: recent, linux: LinuxCards::default(), account: ("deniz@kuzey.example", "Hesap"), people };
    results(query, &context)
}

fn find(query: &str, place: Place, mail: &MailState) -> Vec<Group> {
    find_with(query, place, mail, &[], &People::default())
}

fn actions(groups: &[Group]) -> Vec<&Action> {
    groups.iter().flat_map(|g| &g.items).map(|i| &i.action).collect()
}

fn item<'a>(groups: &'a [Group], action: &Action) -> &'a Item {
    groups.iter().flat_map(|g| &g.items).find(|i| &i.action == action).unwrap_or_else(|| panic!("{action:?} in {groups:?}"))
}

fn person(name: &str, address: &str) -> MailboxAddress {
    MailboxAddress { name: Some(name.into()), address: address.into() }
}

#[test]
fn nothing_typed_lists_the_commands_the_pages_own_first() {
    let mail = mailbox();
    for (place, first) in [(Place::Mail, Action::NewMail), (Place::Calendar, Action::NewEvent), (Place::Contacts, Action::NewContact), (Place::Settings, Action::NewMail)] {
        let groups = find("  ", place, &mail);
        assert_eq!(groups.len(), 1, "{place:?}");
        assert_eq!(groups[0].title, S::Palette_LinuxCommands);
        assert_eq!(groups[0].items[0].action, first, "{place:?}");
        let all = actions(&groups);
        assert!(all.contains(&&Action::NewMail) && all.contains(&&Action::NewEvent) && all.contains(&&Action::NewContact));
        assert!(!all.contains(&&Action::GoTo(place)), "already there: {place:?}");
    }
}

#[test]
fn message_commands_need_an_open_message_on_the_mail_page() {
    let (empty, open) = (mailbox(), reading());
    let message = [Action::Reply, Action::ReplyAll, Action::Forward, Action::Delete, Action::MarkRead, Action::Print];
    let shown = find("", Place::Mail, &open);
    for a in &message {
        assert!(actions(&shown).contains(&a), "{a:?}");
    }
    assert!(!actions(&shown).contains(&&Action::MarkUnread), "it is unread already");
    // Nothing that acts on the message comes first: Enter right after Ctrl+K must do no harm.
    assert_eq!(shown[0].items[0].action, Action::NewMail);
    for (mail, place) in [(&empty, Place::Mail), (&open, Place::Calendar), (&open, Place::Settings)] {
        let shown = find("", place, mail);
        for a in &message {
            assert!(!actions(&shown).contains(&a), "{a:?} on {place:?}");
        }
        assert!(!actions(&find("taşı", place, mail)).iter().any(|a| matches!(a, Action::MoveTo(_))), "{place:?}");
    }
}

#[test]
fn words_match_without_turkish_letters_and_are_marked() {
    let found = find("tumunu yan", Place::Mail, &reading());
    assert_eq!(found[0].items[0].action, Action::ReplyAll);
    // "Tümünü yanıtla"
    assert_eq!(found[0].items[0].marks, vec![(0, 6), (7, 3)]);
}

#[test]
fn an_apostrophe_need_not_be_typed() {
    let mail = mailbox();
    for query in ["takvime", "Takvim'e", "takvim’e git", "takvime git"] {
        assert_eq!(find(query, Place::Mail, &mail)[0].items[0].action, Action::GoTo(Place::Calendar), "{query}");
    }
}

#[test]
fn a_shortcut_is_shown_where_it_works() {
    let mail = mailbox();
    assert_eq!(item(&find("", Place::Mail, &mail), &Action::NewMail).keys, ["Ctrl", "N"]);
    // Ctrl+N makes an event on the calendar page, not a message.
    let calendar = find("", Place::Calendar, &mail);
    assert!(item(&calendar, &Action::NewMail).keys.is_empty());
    assert_eq!(item(&calendar, &Action::NewEvent).keys, ["Ctrl", "N"]);
    assert_eq!(item(&calendar, &Action::GoTo(Place::Mail)).keys, ["Ctrl", "1"]);
    assert_eq!(item(&find("gelen", Place::Calendar, &mail), &Action::OpenFolder("in".into())).keys, ["Ctrl", "Shift", "I"]);
}

#[test]
fn folders_are_found_by_name_and_by_the_folders_around_them() {
    let mail = mailbox();
    let found = find("fat", Place::Mail, &mail);
    assert_eq!((found[0].title, &found[0].items[0].action), (S::Palette_LinuxFolders, &Action::OpenFolder("fat".into())));
    assert_eq!(found[0].items[0].detail, text(S::Folder_Inbox));
    let found = find("projeler 2026", Place::Mail, &mail);
    assert_eq!(found[0].items[0].action, Action::OpenFolder("y26".into()));
    // The name itself goes before a folder that only lies inside such a one.
    let found = find("proje", Place::Mail, &mail);
    assert_eq!(actions(&found)[..2], [&Action::OpenFolder("pro".into()), &Action::OpenFolder("y26".into())]);
}

#[test]
fn the_selection_moves_to_a_folder_the_recent_ones_first() {
    let mail = reading();
    let recent = ["y26".to_owned()];
    let found = find_with("taşı", Place::Mail, &mail, &recent, &People::default());
    assert_eq!(found[0].title, S::Mail_Move);
    assert_eq!(found[0].items[0].action, Action::MoveTo("y26".into()));
    assert_eq!(found[0].items[0].title, fmt(S::Mail_MoveToFolder, &[&"2026"]));
    // Not the open folder, nor Deleted Items (Delete does that).
    let all = actions(&found);
    assert!(!all.contains(&&Action::MoveTo("in".into())) && !all.contains(&&Action::MoveTo("del".into())), "{all:?}");
    // A folder's name alone opens it first; moving there is offered after.
    let found = find("fatura", Place::Mail, &mail);
    let all = actions(&found);
    let at = |a: Action| all.iter().position(|x| **x == a).unwrap_or_else(|| panic!("{a:?}"));
    assert!(at(Action::OpenFolder("fat".into())) < at(Action::MoveTo("fat".into())));
    assert_eq!(find("tasi fatura", Place::Mail, &mail)[0].items[0].action, Action::MoveTo("fat".into()));
}

#[test]
fn nothing_typed_offers_the_folders_last_moved_to() {
    let recent = ["y26".to_owned(), "gone".to_owned()];
    let shown = find_with("", Place::Mail, &reading(), &recent, &People::default());
    assert_eq!(shown.iter().map(|g| g.title).collect::<Vec<_>>(), [S::Palette_LinuxCommands, S::Mail_Move]);
    assert_eq!(shown[1].items.iter().map(|i| &i.action).collect::<Vec<_>>(), [&Action::MoveTo("y26".into())]);
}

#[test]
fn settings_are_found_but_not_the_shortcut_rows() {
    let found = find("imza", Place::Mail, &mailbox());
    let setting = found.iter().find(|g| g.title == S::Nav_Settings).expect("the signature card");
    assert!(matches!(&setting.items[0].action, Action::Setting(r) if r.header == setting.items[0].title));
    assert!(!setting.items[0].detail.is_empty(), "where it is");
    // "Yazdır" is a row of the shortcut list: the command itself is what the palette offers.
    let found = find("yazdır", Place::Mail, &reading());
    assert!(!actions(&found).iter().any(|a| matches!(a, Action::Setting(r) if r.shortcut.is_some())));
    assert_eq!(found[0].items[0].action, Action::Print);
}

#[test]
fn people_come_after_what_is_already_there_and_stale_ones_only_while_they_match() {
    let mail = mailbox();
    let elif = person("Elif Kaya", "elif.kaya@kuzey.example");
    let people = People { asked: "eli".into(), found: vec![elif.clone(), person("Selim Ak", "s.ak@kuzey.example")] };
    let found = find_with("eli", Place::Mail, &mail, &[], &people);
    let group = found.iter().find(|g| g.title == S::Palette_LinuxPeople).expect("people");
    assert_eq!(group.items.len(), 2);
    assert_eq!((group.items[0].title.as_str(), group.items[0].detail.as_str()), ("Elif Kaya", "elif.kaya@kuzey.example"));
    // More typed, the directory not heard of yet: only those who still match.
    let found = find_with("elif", Place::Mail, &mail, &[], &people);
    assert_eq!(found.iter().find(|g| g.title == S::Palette_LinuxPeople).unwrap().items.len(), 1);
    let found = find_with("rapor", Place::Mail, &mail, &[], &people);
    assert!(found.iter().all(|g| g.title != S::Palette_LinuxPeople));
    // The directory finds by more than the name (an alias): what it answers for these words is shown.
    let alias = People { asked: "ekaya".into(), found: vec![elif.clone()] };
    assert!(actions(&find_with("ekaya", Place::Mail, &mail, &[], &alias)).contains(&&Action::WriteTo(elif)));
    // People arriving late never push down what is above them.
    let without = find("a", Place::Mail, &mail);
    let late = People { asked: "a".into(), found: vec![person("Ali", "ali@kuzey.example")] };
    let with = find_with("a", Place::Mail, &mail, &[], &late);
    let kept = without.len() - 1;
    assert_eq!(with[..kept], without[..kept]);
}

#[test]
fn a_typed_address_can_be_written_to() {
    let found = find("ali@baska.example", Place::Mail, &mailbox());
    let to = MailboxAddress { name: None, address: "ali@baska.example".into() };
    assert_eq!(item(&found, &Action::WriteTo(to)).title, "ali@baska.example");
}

#[test]
fn searching_the_messages_is_always_the_last_line() {
    for query in ["fatura", "böyle bir şey yok"] {
        let found = find(query, Place::Contacts, &mailbox());
        let last = found.last().unwrap();
        assert_eq!(last.items.last().unwrap().action, Action::SearchMail(query.into()));
        assert_eq!(last.items.last().unwrap().title, fmt(S::Palette_LinuxSearchMail, &[&query]));
    }
    // With nothing else found it is the first too: Enter searches.
    assert_eq!(actions(&find(" zzqq ", Place::Mail, &mailbox())), [&Action::SearchMail("zzqq".into())]);
    assert!(!actions(&find("", Place::Mail, &mailbox())).iter().any(|a| matches!(a, Action::SearchMail(_))));
}

#[test]
fn a_group_keeps_to_its_length() {
    let mut mail = mailbox();
    mail.folders.extend((0..20).map(|n| folder(&format!("k{n}"), &format!("Kayıt {n}"), WellKnownFolder::None, 0, None)));
    let found = find("kayit", Place::Mail, &mail);
    assert!(found.iter().all(|g| g.items.len() <= MAX_IN_GROUP), "{found:?}");
    assert_eq!(found[0].items.len(), MAX_IN_GROUP);
}
