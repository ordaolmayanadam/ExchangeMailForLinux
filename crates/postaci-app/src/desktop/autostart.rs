//! The autostart file in `~/.config/autostart` (the core's [`StartupService`]): written when the card is turned on,
//! removed when it is turned off.

use postaci_core::startup::{desktop_file, state, StartupService, StartupState};
use std::path::{Path, PathBuf};

pub struct Autostart {
    /// `$XDG_CONFIG_HOME/autostart`.
    dir: PathBuf,
    /// The program the file starts.
    exe: PathBuf,
}

/// The file's name: the installed desktop file's, so the desktop shows Postacı's name and icon for it.
pub(crate) const FILE: &str = "io.github.ordaolmayanadam.Postaci.desktop";
/// Its name before 1.0, moved to [`FILE`] when found.
const OLD_FILE: &str = "postaci.desktop";

impl Autostart {
    pub fn new(dir: PathBuf, exe: PathBuf) -> Autostart {
        Autostart { dir, exe }
    }

    /// The user's autostart folder, starting the AppImage this app runs from, else the installed program
    /// (`~/.local/bin/postaci`, as `tools/fedora-kur.sh` installs it), else this one (the RPM's `/usr/bin/postaci`).
    pub fn for_user() -> Option<Autostart> {
        let home = std::env::var_os("HOME").map(PathBuf::from);
        let config = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).filter(|p| p.is_absolute()).or_else(|| home.as_ref().map(|h| h.join(".config")))?;
        let installed = home.map(|h| h.join(".local/bin/postaci")).filter(|p| p.is_file());
        let exe = super::appimage::running_from().or(installed).or_else(super::appimage::this_program)?;
        Some(Autostart::new(config.join("autostart"), exe))
    }

    fn path(&self) -> PathBuf {
        self.dir.join(FILE)
    }

    /// A file of the old name becomes one of the new, as on or off as it was, starting this program.
    fn move_old_file(&self) {
        let old = self.dir.join(OLD_FILE);
        let Ok(text) = std::fs::read_to_string(&old) else { return };
        if !self.path().exists() && state(Some(&text)) == StartupState::Enabled {
            let _ = std::fs::create_dir_all(&self.dir).and_then(|_| write_whole(&self.path(), &desktop_file(&self.exe)));
        }
        let _ = std::fs::remove_file(old);
    }
}

impl StartupService for Autostart {
    fn state(&self) -> StartupState {
        self.move_old_file();
        let text = std::fs::read_to_string(self.path()).ok();
        let now = state(text.as_deref());
        // Left on but starting a program that is gone (a moved AppImage, a removed install): it starts this one.
        let wanted = desktop_file(&self.exe);
        let gone = text.as_deref().and_then(postaci_core::startup::exec_program).is_none_or(|p| !p.is_file());
        if now == StartupState::Enabled && gone && text.as_deref() != Some(wanted.as_str()) {
            let _ = write_whole(&self.path(), &wanted);
        }
        now
    }

    fn set(&self, on: bool) -> Result<StartupState, String> {
        let changed = if on {
            std::fs::create_dir_all(&self.dir).and_then(|_| write_whole(&self.path(), &desktop_file(&self.exe)))
        } else {
            match std::fs::remove_file(self.path()) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
                _ => Ok(()),
            }
        };
        changed.map_err(|e| e.to_string())?;
        Ok(self.state())
    }
}

/// Writes `contents` whole or not at all.
fn write_whole(path: &Path, contents: &str) -> std::io::Result<()> {
    let partial = path.with_extension("desktop.part");
    std::fs::write(&partial, contents)?;
    std::fs::rename(&partial, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("postaci-autostart-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn turning_on_writes_the_file_and_off_removes_it() {
        let dir = folder("toggle");
        let autostart = Autostart::new(dir.join("autostart"), PathBuf::from("/usr/bin/postaci"));
        assert_eq!(autostart.state(), StartupState::Disabled);
        assert_eq!(autostart.set(true), Ok(StartupState::Enabled));
        let written = std::fs::read_to_string(dir.join(format!("autostart/{FILE}"))).unwrap();
        assert!(written.contains("Exec=/usr/bin/postaci --tray"));
        assert_eq!(autostart.set(false), Ok(StartupState::Disabled));
        assert!(!dir.join(format!("autostart/{FILE}")).exists());
        assert_eq!(autostart.set(false), Ok(StartupState::Disabled), "already off");
        // Turned off in the desktop's settings: turning on writes it again.
        std::fs::write(dir.join(format!("autostart/{FILE}")), format!("{written}Hidden=true\n")).unwrap();
        assert_eq!(autostart.state(), StartupState::Disabled);
        assert_eq!(autostart.set(true), Ok(StartupState::Enabled));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_file_of_the_old_name_is_moved_to_the_app_id() {
        // Before 1.0 the file was postaci.desktop; on stays on, off stays off, and the old one goes.
        let dir = folder("old-on");
        std::fs::create_dir_all(dir.join("autostart")).unwrap();
        std::fs::write(dir.join("autostart/postaci.desktop"), desktop_file(Path::new("/home/u/.local/bin/postaci"))).unwrap();
        let autostart = Autostart::new(dir.join("autostart"), PathBuf::from("/usr/bin/postaci"));
        assert_eq!(autostart.state(), StartupState::Enabled);
        assert!(!dir.join("autostart/postaci.desktop").exists());
        let moved = std::fs::read_to_string(dir.join(format!("autostart/{FILE}"))).unwrap();
        assert!(moved.contains("Exec=/usr/bin/postaci --tray"), "it starts this program: {moved}");
        let _ = std::fs::remove_dir_all(&dir);

        let dir = folder("old-off");
        std::fs::create_dir_all(dir.join("autostart")).unwrap();
        let off = format!("{}Hidden=true\n", desktop_file(Path::new("/home/u/.local/bin/postaci")));
        std::fs::write(dir.join("autostart/postaci.desktop"), off).unwrap();
        let autostart = Autostart::new(dir.join("autostart"), PathBuf::from("/usr/bin/postaci"));
        assert_eq!(autostart.state(), StartupState::Disabled);
        assert!(!dir.join("autostart/postaci.desktop").exists() && !dir.join(format!("autostart/{FILE}")).exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_file_starting_another_program_is_made_to_start_this_one() {
        // The AppImage was moved, or the app is now the RPM's: an autostart file left on starts what runs now.
        let dir = folder("stale");
        std::fs::create_dir_all(dir.join("autostart")).unwrap();
        std::fs::write(dir.join(format!("autostart/{FILE}")), desktop_file(Path::new("/old/Postaci.AppImage"))).unwrap();
        let autostart = Autostart::new(dir.join("autostart"), PathBuf::from("/new/Postaci.AppImage"));
        assert_eq!(autostart.state(), StartupState::Enabled);
        assert!(std::fs::read_to_string(dir.join(format!("autostart/{FILE}"))).unwrap().contains("Exec=/new/Postaci.AppImage --tray"));
        // Turned off in the desktop's settings: left as it is.
        let off = format!("{}Hidden=true\n", desktop_file(Path::new("/old/Postaci.AppImage")));
        std::fs::write(dir.join(format!("autostart/{FILE}")), &off).unwrap();
        assert_eq!(autostart.state(), StartupState::Disabled);
        assert_eq!(std::fs::read_to_string(dir.join(format!("autostart/{FILE}"))).unwrap(), off);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_file_starting_a_program_that_is_there_is_left_alone() {
        // The RPM's file, and the app now run from cargo: the file keeps starting the RPM's program.
        let dir = folder("kept");
        std::fs::create_dir_all(dir.join("autostart")).unwrap();
        let rpm = dir.join("postaci");
        std::fs::write(&rpm, "").unwrap();
        std::fs::write(dir.join(format!("autostart/{FILE}")), desktop_file(&rpm)).unwrap();
        let autostart = Autostart::new(dir.join("autostart"), PathBuf::from("/src/target/release/postaci"));
        assert_eq!(autostart.state(), StartupState::Enabled);
        assert_eq!(std::fs::read_to_string(dir.join(format!("autostart/{FILE}"))).unwrap(), desktop_file(&rpm));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_folder_that_cannot_be_written_says_why() {
        let dir = folder("blocked");
        std::fs::create_dir_all(&dir).unwrap();
        // A file where the folder should be.
        std::fs::write(dir.join("autostart"), "").unwrap();
        let autostart = Autostart::new(dir.join("autostart"), PathBuf::from("/usr/bin/postaci"));
        assert!(autostart.set(true).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
