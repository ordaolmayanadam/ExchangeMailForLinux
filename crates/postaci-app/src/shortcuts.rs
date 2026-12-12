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
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    GoTo(Page),
    GoToInbox,
    NextPane,
    PreviousPane,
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
        (false, false, "F6") => Some(Command::NextPane),
        (false, true, "F6") => Some(Command::PreviousPane),
        _ => None,
    }
}

/// The pane after (or before) `current` among the page's `panes`, wrapping around.
pub fn next_pane(panes: &[Pane], current: Pane, forward: bool) -> Pane {
    let Some(at) = panes.iter().position(|p| *p == current) else { return panes[0] };
    let n = panes.len();
    panes[if forward { (at + 1) % n } else { (at + n - 1) % n }]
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
        // Not these: plain digits are typed, Ctrl+I is italic in an editor, Alt changes the meaning.
        assert_eq!(press("1", false, false), None);
        assert_eq!(press("i", true, false), None);
        assert_eq!(handle(KeyPress { key: "1", ctrl: true, shift: false, alt: true }), None);
        assert_eq!(press("4", true, false), None);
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
}
