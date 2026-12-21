//! Running from an AppImage: the program's own file (`/proc/self/exe`) is inside a mount that goes when the app ends,
//! and the package's lasting path is `APPIMAGE`. A restart and the autostart file start that; and since nothing
//! installed the app, it puts its own desktop entry and icon in the user's data folder, so the desktop finds its
//! name and icon for its windows and notifications.

use crate::desktop::package::{desktop_entry, ICON};
use postaci_core::app_info::APP_ID;
use std::path::{Path, PathBuf};

/// The line that marks an entry this app wrote for its AppImage: only such an entry is replaced or removed.
const MARK: &str = "X-Postaci-AppImage=true";

/// The program to start again (a restart, the autostart file): the AppImage when running from one (`appimage`, an
/// absolute path), else `exe`.
pub fn program(appimage: Option<&str>, exe: Option<PathBuf>) -> Option<PathBuf> {
    appimage.map(Path::new).filter(|p| p.is_absolute()).map(Path::to_path_buf).or(exe)
}

/// [`program`] for this process.
pub fn this_program() -> Option<PathBuf> {
    let appimage = std::env::var("APPIMAGE").ok();
    let exe = std::fs::read_link("/proc/self/exe").ok().or_else(|| std::env::current_exe().ok());
    program(appimage.as_deref(), exe)
}

/// The AppImage this app runs from, if it does.
pub fn running_from() -> Option<PathBuf> {
    program(std::env::var("APPIMAGE").ok().as_deref(), None)
}

/// The desktop entry for the AppImage at `appimage`.
pub fn entry_text(appimage: &Path) -> String {
    format!("{}{MARK}\n", desktop_entry(&appimage.to_string_lossy()))
}

/// Where the entry and the icon go under the user's data folder (`$XDG_DATA_HOME`, `~/.local/share`).
fn files(data_home: &Path) -> (PathBuf, PathBuf) {
    (
        data_home.join("applications").join(format!("{APP_ID}.desktop")),
        data_home.join("icons/hicolor/scalable/apps").join(format!("{APP_ID}.svg")),
    )
}

/// Puts the entry and the icon in `data_home` for the AppImage at `appimage`, unless another entry of the app is
/// there (the RPM's in `system_dirs`, the developer install's in `data_home`) or this one is already as it should be.
/// Whether it wrote them.
pub fn integrate(data_home: &Path, system_dirs: &[PathBuf], appimage: &Path) -> std::io::Result<bool> {
    let (entry, icon) = files(data_home);
    let installed = system_dirs.iter().any(|d| d.join("applications").join(format!("{APP_ID}.desktop")).is_file());
    let existing = std::fs::read_to_string(&entry).ok();
    let wanted = entry_text(appimage);
    let ours = existing.as_deref().is_none_or(|e| e.lines().any(|l| l == MARK));
    if installed || !ours || (existing.as_deref() == Some(wanted.as_str()) && icon.is_file()) {
        return Ok(false);
    }
    write_whole(&icon, ICON)?;
    write_whole(&entry, &wanted)?;
    Ok(true)
}

/// Takes the entry and the icon away again (`--remove-desktop-entry`), if the entry is one this app wrote.
/// Whether it did.
pub fn remove(data_home: &Path) -> std::io::Result<bool> {
    let (entry, icon) = files(data_home);
    let ours = std::fs::read_to_string(&entry).is_ok_and(|e| e.lines().any(|l| l == MARK));
    if !ours {
        return Ok(false);
    }
    std::fs::remove_file(&entry)?;
    match std::fs::remove_file(&icon) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
        _ => Ok(true),
    }
}

/// The user's data folder and the system's (`$XDG_DATA_HOME`, `$XDG_DATA_DIRS`, with their defaults).
pub fn data_dirs() -> Option<(PathBuf, Vec<PathBuf>)> {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let data_home = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).filter(|p| p.is_absolute()).or_else(|| home.map(|h| h.join(".local/share")))?;
    let system = std::env::var("XDG_DATA_DIRS").ok().filter(|s| !s.is_empty()).unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    Some((data_home, system.split(':').map(PathBuf::from).filter(|p| p.is_absolute()).collect()))
}

/// Writes `contents` whole or not at all, making the folder.
fn write_whole(path: &Path, contents: &str) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let partial = path.with_extension("part");
    std::fs::write(&partial, contents)?;
    std::fs::rename(&partial, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("postaci-appimage-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn a_restart_starts_the_appimage_not_its_mount() {
        let mount = Some(PathBuf::from("/tmp/.mount_PostacXYZ/usr/bin/postaci"));
        assert_eq!(program(Some("/home/u/Apps/Postaci.AppImage"), mount.clone()), Some(PathBuf::from("/home/u/Apps/Postaci.AppImage")));
        assert_eq!(program(None, mount.clone()), mount, "not from an AppImage");
        assert_eq!(program(Some(""), mount.clone()), mount, "an empty variable");
        assert_eq!(program(Some("Postaci.AppImage"), mount.clone()), mount, "not a path to start");
    }

    #[test]
    fn the_appimage_puts_its_entry_and_icon_once_and_again_when_moved() {
        let dir = folder("integrate");
        let first = Path::new("/home/u/Apps/Postaci.AppImage");
        assert!(integrate(&dir, &[], first).unwrap());
        let entry = std::fs::read_to_string(dir.join(format!("applications/{APP_ID}.desktop"))).unwrap();
        assert!(entry.contains("\nExec=/home/u/Apps/Postaci.AppImage\n") && entry.contains(MARK), "{entry}");
        assert_eq!(std::fs::read_to_string(dir.join(format!("icons/hicolor/scalable/apps/{APP_ID}.svg"))).unwrap(), ICON);
        assert!(!integrate(&dir, &[], first).unwrap(), "already there");
        let moved = Path::new("/home/u/Downloads/Postaci.AppImage");
        assert!(integrate(&dir, &[], moved).unwrap());
        assert!(std::fs::read_to_string(dir.join(format!("applications/{APP_ID}.desktop"))).unwrap().contains("Exec=/home/u/Downloads/"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn another_entry_of_the_app_is_left_alone() {
        // The developer install's (no mark) in the user's folder.
        let dir = folder("foreign");
        std::fs::create_dir_all(dir.join("applications")).unwrap();
        let theirs = desktop_entry("/home/u/.local/bin/postaci");
        std::fs::write(dir.join(format!("applications/{APP_ID}.desktop")), &theirs).unwrap();
        assert!(!integrate(&dir, &[], Path::new("/a/Postaci.AppImage")).unwrap());
        assert!(!remove(&dir).unwrap());
        assert_eq!(std::fs::read_to_string(dir.join(format!("applications/{APP_ID}.desktop"))).unwrap(), theirs);
        let _ = std::fs::remove_dir_all(&dir);

        // The RPM's, in the system's folders.
        let (home, system) = (folder("home"), folder("system"));
        std::fs::create_dir_all(system.join("applications")).unwrap();
        std::fs::write(system.join(format!("applications/{APP_ID}.desktop")), desktop_entry("/usr/bin/postaci")).unwrap();
        assert!(!integrate(&home, std::slice::from_ref(&system), Path::new("/a/Postaci.AppImage")).unwrap());
        assert!(!home.join("applications").exists());
        let _ = (std::fs::remove_dir_all(&home), std::fs::remove_dir_all(&system));
    }

    #[test]
    fn removing_takes_away_what_the_appimage_put() {
        let dir = folder("remove");
        integrate(&dir, &[], Path::new("/a/Postaci.AppImage")).unwrap();
        assert!(remove(&dir).unwrap());
        assert!(!dir.join(format!("applications/{APP_ID}.desktop")).exists());
        assert!(!dir.join(format!("icons/hicolor/scalable/apps/{APP_ID}.svg")).exists());
        assert!(!remove(&dir).unwrap(), "nothing left");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
