//! The shell's keyboard shortcuts (design 7.8, C# `Shortcuts.cs` "navigation" group): Ctrl+1/2/3 go to Mail,
//! Calendar and Contacts, Ctrl+Shift+I to the inbox, F6 and Shift+F6 move between the panes. The page's own shortcuts
//! (Reply, Delete…) are the mail page's.

/// A key press, as the page reports it (`KeyboardEvent.key` and the modifiers).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyPress<'a> {
    pub key: &'a str,
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Mail,
    Calendar,
    Contacts,
    Settings,
}

/// The parts of the window F6 moves between, in order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pane {
    Navigation,
    Folders,
    List,
    Reading,
    /// The calendar's small month.
    Month,
    /// The calendar's week, day or month.
    Agenda,
    /// The selected event's details.
    Detail,
    /// The settings page's section list.
    Sections,
    /// The settings page's cards.
    Settings,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    GoTo(Page),
    GoToInbox,
    NextPane,
    PreviousPane,
    /// Ctrl+K: the command palette.
    Palette,
}

/// The shell's command for a key press; none for keys the shell leaves to the page.
pub fn handle(press: KeyPress<'_>) -> Option<Command> {
    if press.alt {
        return None;
    }
    match (press.ctrl, press.shift, press.key) {
        (true, false, "1") => Some(Command::GoTo(Page::Mail)),
        (true, false, "2") => Some(Command::GoTo(Page::Calendar)),
        (true, false, "3") => Some(Command::GoTo(Page::Contacts)),
        (true, true, "I" | "i") => Some(Command::GoToInbox),
        (true, false, "K" | "k") => Some(Command::Palette),
        (false, false, "F6") => Some(Command::NextPane),
        (false, true, "F6") => Some(Command::PreviousPane),
        _ => None,
    }
}

/// The key is a shortcut of the app when no text is being typed. (The pages' own keys are all among the mail page's.)
pub fn is_the_apps(press: KeyPress<'_>) -> bool {
    handle(press).is_some() || mail(press, Focus::Other).is_some()
}

/// A key as the desktop names it (the character it types, its GTK name), as the page would report it: `key` and
/// `code`. None for keys no shortcut uses.
pub fn page_key(typed: Option<char>, name: &str) -> Option<(String, String)> {
    let same = |key: &str| Some((key.to_owned(), key.to_owned()));
    match name {
        "Delete" | "KP_Delete" => return same("Delete"),
        "Escape" | "F5" | "F6" | "F9" => return same(name),
        _ => {}
    }
    match typed? {
        c if c.is_ascii_alphabetic() => Some((c.to_string(), format!("Key{}", c.to_ascii_uppercase()))),
        c if c.is_ascii_digit() => Some((c.to_string(), format!("Digit{c}"))),
        _ => None,
    }
}

/// The settings page's commands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsCommand {
    /// Ctrl+E: to the search box, as on the mail page.
    FocusSearch,
}

pub fn settings(press: KeyPress<'_>) -> Option<SettingsCommand> {
    (press.ctrl && !press.shift && !press.alt && press.key.eq_ignore_ascii_case("e")).then_some(SettingsCommand::FocusSearch)
}

/// The pane after (or before) `current` among the page's `panes`, wrapping around.
pub fn next_pane(panes: &[Pane], current: Pane, forward: bool) -> Pane {
    let Some(at) = panes.iter().position(|p| *p == current) else { return panes[0] };
    let n = panes.len();
    panes[if forward { (at + 1) % n } else { (at + n - 1) % n }]
}

/// Where the keyboard focus is, for the keys that mean something else while typing (Del, Ctrl+A, Ctrl+Z, arrows).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Focus {
    /// A text field: the search box, a sign-in field.
    Text,
    /// The message list.
    List,
    Other,
}

/// The mail page's commands (C# `MailPage.xaml` accelerators and the toolbar buttons' own).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MailCommand {
    NewMail,
    Reply,
    ReplyAll,
    Forward,
    Delete,
    Move,
    MarkRead,
    MarkUnread,
    Print,
    FocusSearch,
    SelectAll,
    /// → on a conversation: open it under its row.
    Expand,
    /// ← on a conversation or one of its messages: close it.
    Collapse,
    /// Esc: ends the search, else leaves the selection mode.
    Escape,
    SendReceive,
    Refresh,
    Undo,
}

/// The mail page's command for a key press.
pub fn mail(press: KeyPress<'_>, focus: Focus) -> Option<MailCommand> {
    use MailCommand::*;
    if press.alt {
        return None;
    }
    let typing = focus == Focus::Text;
    let key = press.key;
    let letter = |c: &str| key.eq_ignore_ascii_case(c);
    Some(match (press.ctrl, press.shift) {
        (true, false) if letter("n") => NewMail,
        (true, false) if letter("r") => Reply,
        (true, true) if letter("r") => ReplyAll,
        (true, false) if letter("f") => Forward,
        (true, false) if letter("d") => Delete,
        (true, true) if letter("v") => Move,
        (true, false) if letter("q") => MarkRead,
        (true, false) if letter("u") => MarkUnread,
        (true, false) if letter("p") => Print,
        (true, false) if letter("e") => FocusSearch,
        (true, false) if letter("z") && !typing => Undo,
        (true, false) if letter("a") && focus == Focus::List => SelectAll,
        (false, false) if key == "Delete" && !typing => Delete,
        (false, false) if key == "ArrowRight" && focus == Focus::List => Expand,
        (false, false) if key == "ArrowLeft" && focus == Focus::List => Collapse,
        (false, false) if key == "Escape" => Escape,
        (false, false) if key == "F9" => SendReceive,
        (false, false) if key == "F5" => Refresh,
        _ => return None,
    })
}

/// The calendar page's commands (C# `CalendarPage`'s accelerators).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CalendarCommand {
    Refresh,
    /// Esc: the details close.
    CloseDetail,
    Undo,
    /// Ctrl+N: the event dialog opens on a new event.
    NewEvent,
}

/// The calendar page's command for a key press.
pub fn calendar(press: KeyPress<'_>, focus: Focus) -> Option<CalendarCommand> {
    if press.alt || press.shift {
        return None;
    }
    match (press.ctrl, press.key) {
        (false, "F5") => Some(CalendarCommand::Refresh),
        (false, "Escape") => Some(CalendarCommand::CloseDetail),
        (true, "z" | "Z") if focus != Focus::Text => Some(CalendarCommand::Undo),
        (true, "n" | "N") => Some(CalendarCommand::NewEvent),
        _ => None,
    }
}

/// The Contacts page's commands (C# `ContactsPage`'s accelerators; F6 is the shell's).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContactsCommand {
    /// Ctrl+N: the contact dialog opens on a new contact.
    NewContact,
    /// Ctrl+Z outside a text field, while Undo is offered.
    Undo,
    /// ↑ ↓ in the list: the contact above or below.
    Previous,
    Next,
}

/// The Contacts page's command for a key press.
pub fn contacts(press: KeyPress<'_>, focus: Focus) -> Option<ContactsCommand> {
    if press.alt || press.shift {
        return None;
    }
    match (press.ctrl, press.key) {
        (true, "n" | "N") => Some(ContactsCommand::NewContact),
        (true, "z" | "Z") if focus != Focus::Text => Some(ContactsCommand::Undo),
        (false, "ArrowUp") if focus == Focus::List => Some(ContactsCommand::Previous),
        (false, "ArrowDown") if focus == Focus::List => Some(ContactsCommand::Next),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(key: &str, ctrl: bool, shift: bool) -> Option<Command> {
        handle(KeyPress { key, ctrl, shift, alt: false })
    }

    #[test]
    fn shortcuts_map_like_windows() {
        assert_eq!(press("1", true, false), Some(Command::GoTo(Page::Mail)));
        assert_eq!(press("2", true, false), Some(Command::GoTo(Page::Calendar)));
        assert_eq!(press("3", true, false), Some(Command::GoTo(Page::Contacts)));
        assert_eq!(press("I", true, true), Some(Command::GoToInbox));
        assert_eq!(press("i", true, true), Some(Command::GoToInbox));
        assert_eq!(press("F6", false, false), Some(Command::NextPane));
        assert_eq!(press("F6", false, true), Some(Command::PreviousPane));
        // The Linux version's own.
        assert_eq!(press("k", true, false), Some(Command::Palette));
        assert_eq!(press("K", true, false), Some(Command::Palette));
        assert_eq!(press("k", false, false), None);
        // Not these: plain digits are typed, Ctrl+I is italic in an editor, Alt changes the meaning.
        assert_eq!(press("1", false, false), None);
        assert_eq!(press("i", true, false), None);
        assert_eq!(handle(KeyPress { key: "1", ctrl: true, shift: false, alt: true }), None);
        assert_eq!(press("4", true, false), None);
    }

    #[test]
    fn the_desktops_keys_are_named_as_the_page_names_them() {
        let key = |typed, name| page_key(typed, name).map(|(key, code)| format!("{key} {code}"));
        assert_eq!(key(Some('r'), "r").as_deref(), Some("r KeyR"));
        assert_eq!(key(Some('R'), "R").as_deref(), Some("R KeyR"));
        assert_eq!(key(Some('1'), "KP_1").as_deref(), Some("1 Digit1"));
        assert_eq!(key(Some('\u{7f}'), "Delete").as_deref(), Some("Delete Delete"));
        assert_eq!(key(Some('\u{1b}'), "Escape").as_deref(), Some("Escape Escape"));
        assert_eq!(key(None, "F6").as_deref(), Some("F6 F6"));
        for (typed, name) in [(None, "Control_L"), (None, "F1"), (Some('"'), "quotedbl"), (Some('ş'), "scedilla")] {
            assert_eq!(key(typed, name), None, "{name}");
        }
    }

    #[test]
    fn the_apps_keys_are_told_from_the_texts() {
        let ours = |key: &str, ctrl: bool, shift: bool| is_the_apps(KeyPress { key, ctrl, shift, alt: false });
        for (key, ctrl, shift) in [("r", true, false), ("R", true, true), ("Delete", false, false), ("F6", false, true), ("2", true, false), ("k", true, false), ("Escape", false, false)] {
            assert!(ours(key, ctrl, shift), "{key}");
        }
        // Copying, selecting all and scrolling stay the text's.
        for (key, ctrl) in [("c", true), ("a", true), ("r", false), ("ArrowRight", false)] {
            assert!(!ours(key, ctrl, false), "{key}");
        }
        assert!(!is_the_apps(KeyPress { key: "r", ctrl: true, shift: false, alt: true }));
    }

    #[test]
    fn every_pages_keys_are_the_apps() {
        for key in ["n", "z", "e", "F5", "Escape", "Delete", "k"] {
            for ctrl in [false, true] {
                let press = KeyPress { key, ctrl, shift: false, alt: false };
                if settings(press).is_some() || calendar(press, Focus::Other).is_some() || contacts(press, Focus::Other).is_some() {
                    assert!(is_the_apps(press), "{key}");
                }
            }
        }
    }

    #[test]
    fn f6_cycles_panes_forward_and_shift_f6_backward() {
        use Pane::*;
        let mail = [Navigation, Folders, List, Reading];
        assert_eq!(next_pane(&mail, Navigation, true), Folders);
        assert_eq!(next_pane(&mail, Reading, true), Navigation);
        assert_eq!(next_pane(&mail, Navigation, false), Reading);
        assert_eq!(next_pane(&mail, List, false), Folders);
        // A pane the page does not have (the reading pane closed, say) starts from the first.
        assert_eq!(next_pane(&[Navigation, Folders, List], Reading, true), Navigation);
    }

    #[test]
    fn contacts_keys() {
        use ContactsCommand::*;
        let key = |key: &str, ctrl: bool, focus: Focus| contacts(KeyPress { key, ctrl, shift: false, alt: false }, focus);
        assert_eq!(key("n", true, Focus::Text), Some(NewContact));
        assert_eq!(key("z", true, Focus::Other), Some(Undo));
        // In the search box Ctrl+Z is the box's own.
        assert_eq!(key("z", true, Focus::Text), None);
        assert_eq!(key("ArrowDown", false, Focus::List), Some(Next));
        assert_eq!(key("ArrowUp", false, Focus::List), Some(Previous));
        assert_eq!(key("ArrowDown", false, Focus::Text), None);
    }

    #[test]
    fn calendar_keys() {
        use CalendarCommand::*;
        let key = |key: &str, ctrl: bool, focus: Focus| calendar(KeyPress { key, ctrl, shift: false, alt: false }, focus);
        assert_eq!(key("F5", false, Focus::Other), Some(Refresh));
        assert_eq!(key("Escape", false, Focus::Other), Some(CloseDetail));
        assert_eq!(key("z", true, Focus::Other), Some(Undo));
        assert_eq!(key("Z", true, Focus::List), Some(Undo));
        // While typing, Ctrl+Z undoes the typing.
        assert_eq!(key("z", true, Focus::Text), None);
        assert_eq!(key("F5", true, Focus::Other), None);
        assert_eq!(calendar(KeyPress { key: "F5", ctrl: false, shift: false, alt: true }, Focus::Other), None);
        assert_eq!(key("d", true, Focus::Other), None);
    }

    #[test]
    fn ctrl_n_makes_a_new_event() {
        for focus in [Focus::Other, Focus::List, Focus::Text] {
            assert_eq!(calendar(KeyPress { key: "n", ctrl: true, shift: false, alt: false }, focus), Some(CalendarCommand::NewEvent));
            assert_eq!(calendar(KeyPress { key: "N", ctrl: true, shift: false, alt: false }, focus), Some(CalendarCommand::NewEvent));
        }
        assert_eq!(calendar(KeyPress { key: "n", ctrl: false, shift: false, alt: false }, Focus::Other), None);
    }

    #[test]
    fn f6_goes_through_the_calendar_panes_too() {
        use Pane::*;
        let calendar = [Navigation, Month, Agenda, Detail];
        assert_eq!(next_pane(&calendar, Agenda, true), Detail);
        assert_eq!(next_pane(&calendar, Detail, true), Navigation);
        assert_eq!(next_pane(&[Navigation, Month, Agenda], Detail, false), Navigation);
    }

    fn mail_key(key: &str, ctrl: bool, shift: bool, focus: Focus) -> Option<MailCommand> {
        mail(KeyPress { key, ctrl, shift, alt: false }, focus)
    }

    #[test]
    fn mail_shortcuts_map_like_windows() {
        use MailCommand::*;
        let o = Focus::Other;
        assert_eq!(mail_key("n", true, false, o), Some(NewMail));
        assert_eq!(mail_key("r", true, false, o), Some(Reply));
        assert_eq!(mail_key("R", true, true, o), Some(ReplyAll));
        assert_eq!(mail_key("f", true, false, o), Some(Forward));
        assert_eq!(mail_key("d", true, false, o), Some(Delete));
        assert_eq!(mail_key("Delete", false, false, o), Some(Delete));
        assert_eq!(mail_key("V", true, true, o), Some(Move));
        assert_eq!(mail_key("q", true, false, o), Some(MarkRead));
        assert_eq!(mail_key("u", true, false, o), Some(MarkUnread));
        assert_eq!(mail_key("p", true, false, o), Some(Print));
        assert_eq!(mail_key("e", true, false, o), Some(FocusSearch));
        assert_eq!(mail_key("Escape", false, false, o), Some(Escape));
        assert_eq!(mail_key("F9", false, false, o), Some(SendReceive));
        assert_eq!(mail_key("F5", false, false, o), Some(Refresh));
        assert_eq!(mail_key("z", true, false, o), Some(Undo));
        // The list's own keys.
        let l = Focus::List;
        assert_eq!(mail_key("a", true, false, l), Some(SelectAll));
        assert_eq!(mail_key("ArrowRight", false, false, l), Some(Expand));
        assert_eq!(mail_key("ArrowLeft", false, false, l), Some(Collapse));
        assert_eq!(mail_key("Delete", false, false, l), Some(Delete));
        assert_eq!(mail_key("ArrowRight", false, false, o), None);
        // While typing, Del, Ctrl+A, Ctrl+Z and the arrows edit the text; Esc still ends the search.
        let t = Focus::Text;
        assert_eq!(mail_key("Delete", false, false, t), None);
        assert_eq!(mail_key("a", true, false, t), None);
        assert_eq!(mail_key("z", true, false, t), None);
        assert_eq!(mail_key("ArrowLeft", false, false, t), None);
        assert_eq!(mail_key("Escape", false, false, t), Some(Escape));
        assert_eq!(mail_key("e", true, false, t), Some(FocusSearch));
        // Ctrl+Shift+I and the shell's keys are not the page's; Alt is never a page shortcut.
        assert_eq!(mail_key("I", true, true, o), None);
        assert_eq!(mail(KeyPress { key: "d", ctrl: true, shift: false, alt: true }, o), None);
    }

    #[test]
    fn ctrl_e_on_settings_goes_to_the_search() {
        let press = |key, ctrl| KeyPress { key, ctrl, shift: false, alt: false };
        assert_eq!(settings(press("e", true)), Some(SettingsCommand::FocusSearch));
        assert_eq!(settings(press("E", true)), Some(SettingsCommand::FocusSearch));
        assert_eq!(settings(press("e", false)), None);
    }

    #[test]
    fn the_settings_panes_are_in_the_f6_order() {
        assert_eq!(next_pane(&[Pane::Navigation, Pane::Sections, Pane::Settings], Pane::Sections, true), Pane::Settings);
    }
}
