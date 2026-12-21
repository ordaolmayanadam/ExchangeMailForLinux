//! "Şimdi yeniden başlat" (design, "Yeniden başlatma"): the preferences are written, the open compose windows keep
//! their drafts, and the program opens itself again with the same arguments; the old one leaves once the new one has
//! started. When it cannot start, the settings page says why and the app stays open.

use crate::args::Args;
use postaci_core::settings::PreferenceSaver;
use postaci_core::strings::{fmt, text, S};
use std::path::Path;
use std::process::Command;

/// The program again, with the same arguments. Not with the token the desktop started this one with: it is good for
/// one window only, and GTK leaves it in the environment.
pub fn command(exe: &Path, args: &Args) -> Command {
    let mut command = Command::new(exe);
    command.args(args.to_args()).env_remove("XDG_ACTIVATION_TOKEN").env_remove("DESKTOP_STARTUP_ID");
    command
}

/// Lets go of what the new start has to take over (the app's name on the session bus), then
/// starts it: holding the name, this app would have the new one hand itself over to it and leave. When it cannot
/// start, `take_back` takes the name again: this app goes on, and a later start must find it.
pub fn hand_over(release: impl FnOnce(), start: impl FnOnce() -> std::io::Result<()>, take_back: impl FnOnce()) -> std::io::Result<()> {
    release();
    let started = start();
    if started.is_err() {
        take_back();
    }
    started
}

/// Writes the preferences, has the compose windows save their drafts and close, starts the program again and leaves.
/// Returns only when it could not: the text says why ("Uygulama yeniden başlatılamadı: …").
pub async fn restart(saver: &PreferenceSaver, args: &Args) -> Result<(), String> {
    let failed = |why: &dyn std::fmt::Display| fmt(S::Settings_LinuxRestartFailed, &[why]);
    saver.flush().map_err(|e| failed(&e))?;
    if !crate::compose::window::close_all(true).await {
        return Err(failed(&text(S::Settings_LinuxRestartDraftFailed)));
    }
    // The new start puts its own icon in the tray (C# `RemoveTrayIcon`) and shows its own notices.
    crate::tray::remove().await;
    crate::notices::close_open_notices().await;
    // From an AppImage, the AppImage: its mount goes once this process leaves.
    #[cfg(target_os = "linux")]
    let exe = crate::desktop::appimage::this_program();
    #[cfg(not(target_os = "linux"))]
    let exe = std::env::current_exe().ok();
    let exe = exe.ok_or_else(|| failed(&"the program's path is not known"))?;
    let release = || {
        #[cfg(target_os = "linux")]
        if let Some(instance) = crate::desktop::instance::current() {
            instance.release();
        }
    };
    let take_back = || {
        #[cfg(target_os = "linux")]
        if let Some(instance) = crate::desktop::instance::current()
            && !instance.take_back()
        {
            postaci_core::diagnostics::log("restart", "the instance name could not be taken back");
        }
    };
    hand_over(release, || command(&exe, args).spawn().map(drop), take_back).map_err(|e| failed(&e))?;
    postaci_core::diagnostics::log("restart", "started");
    std::process::exit(0);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_restart_lets_go_of_the_name_first() {
        let order = std::cell::RefCell::new(Vec::new());
        hand_over(
            || order.borrow_mut().push("release"),
            || {
                order.borrow_mut().push("start");
                Ok(())
            },
            || order.borrow_mut().push("take back"),
        )
        .unwrap();
        assert_eq!(*order.borrow(), ["release", "start"]);
    }

    #[test]
    fn a_restart_that_cannot_start_takes_the_name_back() {
        // Otherwise a later start would run a second Postacı next to this one.
        let order = std::cell::RefCell::new(Vec::new());
        let started = hand_over(
            || order.borrow_mut().push("release"),
            || {
                order.borrow_mut().push("start");
                Err(std::io::Error::other("no such program"))
            },
            || order.borrow_mut().push("take back"),
        );
        assert!(started.is_err());
        assert_eq!(*order.borrow(), ["release", "start", "take back"]);
    }

    #[test]
    fn the_restart_runs_the_same_program_with_the_same_arguments() {
        let args = Args { demo: true, demo_language: Some("en".into()), ..Args::default() };
        let c = command(Path::new("/usr/bin/postaci"), &args);
        assert_eq!(c.get_program(), "/usr/bin/postaci");
        assert_eq!(c.get_args().collect::<Vec<_>>(), ["--demo", "--demo-language=en"]);
    }

    #[test]
    fn the_restart_does_not_hand_on_the_used_activation_token() {
        let c = command(Path::new("/usr/bin/postaci"), &Args::default());
        let removed: Vec<_> = c.get_envs().filter(|(_, v)| v.is_none()).map(|(k, _)| k.to_owned()).collect();
        assert!(removed.contains(&"XDG_ACTIVATION_TOKEN".into()) && removed.contains(&"DESKTOP_STARTUP_ID".into()), "{removed:?}");
    }
}
