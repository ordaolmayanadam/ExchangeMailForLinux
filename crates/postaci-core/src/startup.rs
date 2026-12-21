//! Starting with the desktop session (C# `StartupTaskService`, `IStartupService`, `StartupState`): an XDG autostart
//! file that starts Postacı in the tray. The desktop's own startup settings can turn it off (`Hidden=true`,
//! `X-GNOME-Autostart-enabled=false`); it then reads as off, and turning it on writes it again. Linux has no
//! administrator's lock as Windows had.

use crate::app_info;
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StartupState {
    Enabled,
    Disabled,
}

/// Where the autostart file lives; the app's is a file in `~/.config/autostart`.
pub trait StartupService: Send + Sync {
    fn state(&self) -> StartupState;
    /// Turns starting at login on or off; the state after, or why it could not be changed.
    fn set(&self, on: bool) -> Result<StartupState, String>;
}

/// The autostart file: Postacı, started in the tray.
pub fn desktop_file(exe: &Path) -> String {
    format!(
        "[Desktop Entry]\nType=Application\nName={}\nExec={} --tray\nIcon=internet-mail\nX-GNOME-Autostart-enabled=true\n",
        app_info::NAME,
        exec_argument(&exe.to_string_lossy())
    )
}

/// An `Exec` argument: quoted when it has a reserved character, `"`, `` ` ``, `$` and `\` escaped inside the quotes;
/// `%` doubled (a field code otherwise). The value's string escapes come first, so every backslash is written twice.
fn exec_argument(arg: &str) -> String {
    let arg = arg.replace('%', "%%");
    let reserved = |c: char| c.is_whitespace() || "\"'\\><~|&;$*?#()`".contains(c);
    if !arg.chars().any(reserved) {
        return arg;
    }
    let mut quoted = String::from('"');
    for c in arg.chars() {
        if matches!(c, '"' | '`' | '$' | '\\') {
            quoted.push('\\');
        }
        quoted.push(c);
    }
    quoted.push('"');
    quoted.replace('\\', "\\\\")
}

/// The state an autostart file (none: no file) gives.
pub fn state(contents: Option<&str>) -> StartupState {
    let Some(contents) = contents else { return StartupState::Disabled };
    let mut in_entry = false;
    for line in contents.lines().map(str::trim) {
        if line.starts_with('[') {
            in_entry = line == "[Desktop Entry]";
            continue;
        }
        let Some((key, value)) = line.split_once('=') else { continue };
        let (key, value) = (key.trim(), value.trim());
        if in_entry && ((key == "Hidden" && value == "true") || (key == "X-GNOME-Autostart-enabled" && value == "false")) {
            return StartupState::Disabled;
        }
    }
    StartupState::Enabled
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_starts_postaci_in_the_tray() {
        let file = desktop_file(Path::new("/home/deniz/.local/bin/postaci"));
        let lines: Vec<&str> = file.lines().collect();
        assert_eq!(lines[0], "[Desktop Entry]");
        assert!(lines.contains(&"Type=Application"));
        assert!(lines.contains(&"Name=Postacı"));
        assert!(lines.contains(&"Exec=/home/deniz/.local/bin/postaci --tray"));
        assert!(lines.contains(&"X-GNOME-Autostart-enabled=true"));
        assert_eq!(state(Some(&file)), StartupState::Enabled);
        // A path with a space or a reserved character is quoted as the desktop entry rules say.
        let odd = desktop_file(Path::new("/opt/Posta Cı/$bin/postaci"));
        // The value's own backslash escapes come first (`\\` is one backslash), then the quoting's: `\\$` in the file.
        assert!(odd.contains(r#"Exec="/opt/Posta Cı/\\$bin/postaci" --tray"#), "{odd}");
        let slash = desktop_file(Path::new("/opt/a b\\c/postaci"));
        assert!(slash.contains(r#"Exec="/opt/a b\\\\c/postaci" --tray"#), "{slash}");
        assert!(desktop_file(Path::new("/opt/100%/postaci")).contains("Exec=/opt/100%%/postaci --tray"));
    }

    #[test]
    fn a_file_turned_off_by_the_desktop_reads_as_off() {
        let file = desktop_file(Path::new("/usr/bin/postaci"));
        assert_eq!(state(None), StartupState::Disabled);
        assert_eq!(state(Some(&format!("{file}Hidden=true\n"))), StartupState::Disabled);
        assert_eq!(state(Some(&file.replace("X-GNOME-Autostart-enabled=true", "X-GNOME-Autostart-enabled=false"))), StartupState::Disabled);
        assert_eq!(state(Some(&format!("{file}Hidden=false\n"))), StartupState::Enabled);
        // Only the [Desktop Entry] group counts.
        assert_eq!(state(Some(&format!("{file}[Desktop Action x]\nHidden=true\n"))), StartupState::Enabled);
    }
}
