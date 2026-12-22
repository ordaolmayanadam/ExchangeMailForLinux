//! One Postacı per session (C# `Program.cs`): the first start takes a name on the session bus; a second start asks
//! that one to show its window and leaves. The demo takes no name, so it opens beside the real app and the window
//! tests.

use super::calendar_dbus;
use crate::args::Args;
use std::sync::Mutex;
use std::time::Duration;
use tokio::sync::mpsc;

/// The app's name on the session bus (provisional: the app's id is settled with the packaging).
pub const NAME: &str = postaci_core::app_info::APP_ID;
const PATH: &str = "/io/github/ordaolmayanadam/Postaci";
/// How long a start waits for the session bus to say who has the name.
const WAIT: Duration = Duration::from_secs(3);

/// The name this start claims; none for the demo.
pub fn name(demo: bool) -> Option<&'static str> {
    (!demo).then_some(NAME)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SecondStart {
    /// The running app shows its window.
    Activate,
    /// Nothing (a start at login for the tray finds the app running already).
    Nothing,
}

/// What a second start asks of the running app.
pub fn second_start(args: &Args) -> SecondStart {
    if args.tray { SecondStart::Nothing } else { SecondStart::Activate }
}

/// What claiming the name found.
pub enum Claim {
    /// This is the first start: it has the name.
    First(Instance),
    /// Another start has it (and was asked to show its window if that was wanted).
    Running,
    /// No session bus, or it did not answer: this start runs on its own.
    Alone,
}

/// What the app asks of the thread that holds the name.
enum Command {
    /// Let go of it; done when it is.
    Release(std::sync::mpsc::Sender<()>),
    /// Take it again; whether that worked.
    TakeBack(std::sync::mpsc::Sender<bool>),
}

/// The name, held for as long as the app runs.
pub struct Instance {
    activations: Mutex<Option<mpsc::UnboundedReceiver<String>>>,
    commands: mpsc::UnboundedSender<Command>,
}

impl Instance {
    /// What later starts ask: an activation token each (empty without one). Given once.
    pub fn activations(&self) -> Option<mpsc::UnboundedReceiver<String>> {
        self.activations.lock().unwrap().take()
    }

    /// Lets go of the name (before a restart, so the new start does not hand itself over to this one).
    pub fn release(&self) {
        let (done, released) = std::sync::mpsc::channel();
        if self.commands.send(Command::Release(done)).is_ok() {
            let _ = released.recv_timeout(WAIT);
        }
    }

    /// Takes the name again after a restart could not start the new one, so a later start still finds this app
    /// (rather than running a second Postacı); later starts wake its window as before. Whether it has it.
    pub fn take_back(&self) -> bool {
        let (done, taken) = std::sync::mpsc::channel();
        self.commands.send(Command::TakeBack(done)).is_ok() && taken.recv_timeout(WAIT).unwrap_or(false)
    }
}

static CURRENT: std::sync::OnceLock<Instance> = std::sync::OnceLock::new();

/// Keeps the name for the app's life.
pub fn keep(instance: Instance) {
    let _ = CURRENT.set(instance);
}

/// The name this app holds, if it holds one.
pub fn current() -> Option<&'static Instance> {
    CURRENT.get()
}

struct Activator(mpsc::UnboundedSender<String>);

#[zbus::interface(name = "io.github.ordaolmayanadam.Postaci")]
impl Activator {
    /// A second start: the window, shown; `token` lets the desktop raise it.
    fn activate(&self, token: String) {
        let _ = self.0.send(token);
    }
}

#[zbus::proxy(interface = "io.github.ordaolmayanadam.Postaci", default_path = "/io/github/ordaolmayanadam/Postaci", gen_blocking = false)]
trait RunningApp {
    fn activate(&self, token: &str) -> zbus::Result<()>;
}

/// Claims `name` on the session bus; when another start has it and `wake` is given, asks it to show its window with
/// that activation token. The bus is served on a thread of its own, as the window's runtime starts only later.
/// A start: `claim` says whether it goes on (false: another Postacı runs and was woken), and only then `then` runs
/// (clearing what the running app may still use, such as the attachments it opened). True when the start goes on.
pub fn go_on_then(claim: impl FnOnce() -> bool, then: impl FnOnce()) -> bool {
    let go_on = claim();
    if go_on {
        then();
    }
    go_on
}

pub fn claim(name: &'static str, wake: Option<String>) -> Claim {
    let (answer, answered) = std::sync::mpsc::channel();
    let started = std::thread::Builder::new().name("postaci-instance".into()).spawn(move || {
        let Ok(runtime) = tokio::runtime::Builder::new_current_thread().enable_all().build() else {
            let _ = answer.send(Claim::Alone);
            return;
        };
        runtime.block_on(serve(name, wake, answer));
    });
    if started.is_err() {
        return Claim::Alone;
    }
    answered.recv_timeout(WAIT).unwrap_or(Claim::Alone)
}

async fn serve(name: &'static str, wake: Option<String>, answer: std::sync::mpsc::Sender<Claim>) {
    let (activations, received) = mpsc::unbounded_channel();
    let connected = async {
        zbus::connection::Builder::session()?
            .serve_at(PATH, Activator(activations))?
            // The calendar for other programs: there with the name, answering while a mailbox is open.
            .serve_at(calendar_dbus::PATH, calendar_dbus::Calendar(calendar_dbus::hub().clone()))?
            .build()
            .await
    };
    let connection = match connected.await {
        Ok(connection) => connection,
        Err(_) => {
            let _ = answer.send(Claim::Alone);
            return;
        }
    };
    match connection.request_name_with_flags(name, zbus::fdo::RequestNameFlags::DoNotQueue.into()).await {
        Ok(_) => {
            let (commands, mut asked) = mpsc::unbounded_channel();
            let instance = Instance { activations: Mutex::new(Some(received)), commands };
            if answer.send(Claim::First(instance)).is_err() {
                return;
            }
            tokio::spawn(calendar_dbus::tell_changes(connection.clone(), calendar_dbus::hub().clone()));
            // Held until a restart lets go of it, or the app ends; the connection stays, serving the activator.
            while let Some(command) = asked.recv().await {
                match command {
                    Command::Release(done) => {
                        let _ = connection.release_name(name).await;
                        let _ = done.send(());
                    }
                    Command::TakeBack(done) => {
                        let taken = connection.request_name_with_flags(name, zbus::fdo::RequestNameFlags::DoNotQueue.into()).await;
                        let _ = done.send(taken.is_ok());
                    }
                }
            }
        }
        Err(zbus::Error::NameTaken) => {
            if let Some(token) = wake {
                let asked = async { RunningAppProxy::builder(&connection).destination(name)?.build().await?.activate(&token).await };
                if asked.await.is_err() {
                    postaci_core::diagnostics::log("Second start", "the running app did not answer");
                }
            }
            let _ = answer.send(Claim::Running);
        }
        Err(_) => {
            let _ = answer.send(Claim::Alone);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_demo_takes_no_instance_name() {
        assert_eq!(name(false), Some("io.github.ordaolmayanadam.Postaci"));
        assert_eq!(name(true), None);
    }

    /// On a private bus: `dbus-run-session -- cargo test -p postaci-app --lib instance -- --ignored`.
    #[test]
    #[ignore = "needs a session bus of its own (dbus-run-session)"]
    fn a_second_start_wakes_the_first_and_a_released_name_can_be_taken_again() {
        let name = "io.github.ordaolmayanadam.PostaciTest";
        let Claim::First(first) = claim(name, None) else { panic!("the first start takes the name") };
        let mut activations = first.activations().unwrap();
        assert!(matches!(claim(name, Some("tok".into())), Claim::Running));
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let token = runtime.block_on(async { tokio::time::timeout(WAIT, activations.recv()).await });
        assert_eq!(token.ok().flatten().as_deref(), Some("tok"));
        // For the tray: nothing asked.
        assert!(matches!(claim(name, None), Claim::Running));
        assert!(runtime.block_on(async { tokio::time::timeout(Duration::from_millis(300), activations.recv()).await }).is_err());
        first.release();
        assert!(matches!(claim(name, None), Claim::First(_)), "a restart finds the name free");
    }

    /// On a private bus, as above.
    #[test]
    #[ignore = "needs a session bus of its own (dbus-run-session)"]
    fn a_name_let_go_for_a_restart_that_failed_is_taken_back_and_still_wakes_the_window() {
        let name = "io.github.ordaolmayanadam.PostaciTest2";
        let Claim::First(first) = claim(name, None) else { panic!("the first start takes the name") };
        let mut activations = first.activations().unwrap();
        first.release();
        assert!(first.take_back(), "the name is free again");
        assert!(matches!(claim(name, Some("tok".into())), Claim::Running), "a later start finds this app");
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let token = runtime.block_on(async { tokio::time::timeout(WAIT, activations.recv()).await });
        assert_eq!(token.ok().flatten().as_deref(), Some("tok"));
    }

    #[test]
    fn a_second_start_clears_nothing_of_the_running_app() {
        let cleared = std::cell::Cell::new(false);
        assert!(!go_on_then(|| false, || cleared.set(true)));
        assert!(!cleared.get(), "the running app's opened attachments stay");
        assert!(go_on_then(|| true, || cleared.set(true)));
        assert!(cleared.get());
    }

    #[test]
    fn a_second_start_brings_the_window_unless_it_is_for_the_tray() {
        assert_eq!(second_start(&Args::default()), SecondStart::Activate);
        assert_eq!(second_start(&Args { tray: true, ..Args::default() }), SecondStart::Nothing);
    }
}
