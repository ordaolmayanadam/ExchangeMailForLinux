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
const FILE: &str = "postaci.desktop";

impl Autostart {
    pub fn new(dir: PathBuf, exe: PathBuf) -> Autostart {
        Autostart { dir, exe }
    }

    /// The user's autostart folder, starting the installed program (`~/.local/bin/postaci`, as `tools/fedora-kur.sh`
    /// installs it), else this one.
    pub fn for_user() -> Option<Autostart> {
        let home = std::env::var_os("HOME").map(PathBuf::from);
        let config = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).filter(|p| p.is_absolute()).or_else(|| home.as_ref().map(|h| h.join(".config")))?;
        let installed = home.map(|h| h.join(".local/bin/postaci")).filter(|p| p.is_file());
        let exe = installed.or_else(|| std::fs::read_link("/proc/self/exe").ok()).or_else(|| std::env::current_exe().ok())?;
        Some(Autostart::new(config.join("autostart"), exe))
    }

    fn path(&self) -> PathBuf {
        self.dir.join(FILE)
    }
}

impl StartupService for Autostart {
    fn state(&self) -> StartupState {
        state(std::fs::read_to_string(self.path()).ok().as_deref())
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
        let written = std::fs::read_to_string(dir.join("autostart/postaci.desktop")).unwrap();
        assert!(written.contains("Exec=/usr/bin/postaci --tray"));
        assert_eq!(autostart.set(false), Ok(StartupState::Disabled));
        assert!(!dir.join("autostart/postaci.desktop").exists());
        assert_eq!(autostart.set(false), Ok(StartupState::Disabled), "already off");
        // Turned off in the desktop's settings: turning on writes it again.
        std::fs::write(dir.join("autostart/postaci.desktop"), format!("{written}Hidden=true\n")).unwrap();
        assert_eq!(autostart.state(), StartupState::Disabled);
        assert_eq!(autostart.set(true), Ok(StartupState::Enabled));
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
