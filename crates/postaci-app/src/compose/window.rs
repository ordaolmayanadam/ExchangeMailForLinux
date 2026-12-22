//! The compose window (C# `ComposeWindow`): a window of its own beside the main one, with the app's title bar and
//! theme. Closing it (its own close button or the desktop's) asks first when something would be lost; while a save
//! or send is under way it stays. A sent message closes it without asking.

use crate::bind::use_model;
use crate::compose::dialogs::{Choice, ChoiceDialog};
use crate::compose::editor::EditorHandle;
use crate::compose::view::ComposeView;
use crate::contacts::card::{CardHost, CardLayer};
use crate::pages::Shared;
use crate::shell::Startup;
use crate::theme::{use_system_dark, LiveTheme, SystemDark};
use crate::titlebar::{ResizeEdges, TitleBar};
use crate::APP_CSS;
use dioxus::desktop::tao::event::{Event, WindowEvent};
use dioxus::desktop::{use_wry_event_handler, window, Config, LogicalSize, WindowBuilder, WindowCloseBehaviour};
use dioxus::prelude::*;
use postaci_core::compose::view_model::ComposeViewModel;
use postaci_core::strings::{text, S};
use std::sync::Arc;

/// What closing the window does now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloseStep {
    /// A save or send is under way: the window stays and nothing is asked.
    Wait,
    Close,
    /// Something would be lost: save it as a draft, leave it, or keep writing.
    Ask,
}

pub fn close_step(can_close: bool, changed: bool) -> CloseStep {
    match (can_close, changed) {
        (false, _) => CloseStep::Wait,
        (true, true) => CloseStep::Ask,
        (true, false) => CloseStep::Close,
    }
}

/// The compose window's settings: size, title bar, the app's style, and closing through its own question.
pub fn config(compose: &ComposeViewModel) -> Config {
    let system_title_bar = compose.session().preferences.read(|p| p.system_title_bar);
    let title = compose.state().read(|s| s.window_title());
    crate::window::web_config()
        .with_window(
            crate::window::frame(WindowBuilder::new(), system_title_bar)
                .with_title(title)
                .with_inner_size(LogicalSize::new(920.0, 760.0))
                .with_min_inner_size(LogicalSize::new(720.0, 480.0)),
        )
        .with_menu(None)
        .with_disable_context_menu(true)
        .with_custom_head(format!("<style>{}{APP_CSS}</style>", crate::font::font_face_css()))
        // Closing goes through the window's own question first (ComposeApp).
        .with_close_behaviour(WindowCloseBehaviour::WindowHides)
        // The page and the editor's frame (about:srcdoc) only.
        .with_navigation_handler(crate::mail::protocol::allow_navigation)
}

/// A request to an open compose window to close without asking (a restart, signing out): `true` back when it closed.
struct CloseRequest {
    save_draft: bool,
    done: tokio::sync::oneshot::Sender<bool>,
}

/// The open compose windows, each by the channel its page listens on.
static OPEN: std::sync::Mutex<Vec<(u64, tokio::sync::mpsc::UnboundedSender<CloseRequest>)>> = std::sync::Mutex::new(Vec::new());

fn open_windows() -> std::sync::MutexGuard<'static, Vec<(u64, tokio::sync::mpsc::UnboundedSender<CloseRequest>)>> {
    OPEN.lock().unwrap_or_else(|e| e.into_inner())
}

/// Closes every compose window without asking; one with changes saves them as a draft first. With `save_drafts`
/// (a restart) a window whose draft could not be saved stays open, with the error shown, and the result is false;
/// without it (signing out) the window closes all the same. True when every window closed.
pub async fn close_all(save_drafts: bool) -> bool {
    let windows: Vec<_> = open_windows().iter().map(|(_, tx)| tx.clone()).collect();
    let mut answers = Vec::new();
    for tx in windows {
        let (done, answer) = tokio::sync::oneshot::channel();
        if tx.send(CloseRequest { save_draft: save_drafts, done }).is_ok() {
            answers.push(answer);
        }
    }
    let mut all = true;
    for answer in answers {
        // A window gone meanwhile has closed.
        all &= answer.await.unwrap_or(true);
    }
    all
}

/// How a window left close_all.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ForcedClose {
    /// Its draft could not be saved and a restart needs it: the window stays, with the error.
    Stays,
    /// Its changes are saved as a draft: the window goes, the draft stays.
    Saved,
    /// Nothing to keep (or signing out): its automatic draft has gone.
    Closed,
    /// Its message went while the close waited: the window closes itself.
    Sent,
}

/// A window's part of close_all: first a save or send under way is waited for (`settled`, true when the message went),
/// as the close button waits; then a changed window is saved as a draft, else its automatic draft goes (`discard`).
/// The answer comes last, since a restart leaves the process on it.
pub async fn close_for_all(
    settled: impl std::future::Future<Output = bool>,
    changed: impl std::future::Future<Output = bool>,
    save: impl std::future::Future<Output = bool>,
    save_draft: bool,
    discard: impl std::future::Future<Output = ()>,
    done: tokio::sync::oneshot::Sender<bool>,
) -> ForcedClose {
    if settled.await {
        let _ = done.send(true);
        return ForcedClose::Sent;
    }
    let changed = changed.await;
    let saved = !changed || save.await;
    if !saved && save_draft {
        let _ = done.send(false);
        return ForcedClose::Stays;
    }
    let outcome = if saved && changed {
        ForcedClose::Saved
    } else {
        discard.await;
        ForcedClose::Closed
    };
    let _ = done.send(true);
    outcome
}

/// Opens a compose window for `compose` (the mail page's New mail, Reply, Forward, a draft…).
pub fn open(compose: ComposeViewModel) {
    let config = config(&compose);
    let dom = VirtualDom::new_with_props(ComposeApp, ComposeAppProps { compose: Shared(Arc::new(compose)) });
    window().new_window(dom, config);
}

/// Closes the window for good; an automatic draft left unsent goes.
/// Out of sight first: a draft still bringing the original is waited for and removed before the window goes.
async fn finish(compose: &ComposeViewModel) {
    window().set_visible(false);
    compose.discard().await;
    close_now();
}

fn close_now() {
    let w = window();
    w.set_close_behavior(WindowCloseBehaviour::WindowCloses);
    w.close();
}

/// The window's page: the title bar, the compose view and the question on closing.
#[component]
pub fn ComposeApp(compose: Shared<ComposeViewModel>) -> Element {
    let system_dark = use_system_dark();
    use_context_provider(|| SystemDark(system_dark));
    let prefs = use_model(&compose.0.session().preferences);
    let state = use_model(compose.0.state());
    // As the window was made: its decorations do not change while it is open.
    let own_title_bar = use_hook(|| !prefs.system_title_bar);
    let maximized = crate::titlebar::use_maximized();
    // Made hidden (`window::frame`): the app's own frame first, then shown.
    use_hook(|| {
        if own_title_bar {
            crate::window::own_frame();
        }
        window().set_visible(true);
    });
    let layout = Startup::try_get().map(|s| s.layout.clone()).unwrap_or_default();
    // The interface font and size as the app started; they change after a restart.
    let start = use_hook(|| Startup::try_get().map(|s| s.preferences.clone()).unwrap_or_else(|| (*prefs).clone()));
    let title = state.window_title();
    use_effect(use_reactive!(|title| window().set_title(&title)));

    // A recipient's card opens over this window.
    use_context_provider(|| CardHost(Signal::new(None)));
    let card_session = use_hook(|| Shared(compose.0.session().clone()));
    let card_photos = use_hook(|| Shared(Arc::new(compose.0.session().photos.clone())));
    let handle = use_hook(EditorHandle::new);
    let saved_html = use_signal(String::new);
    let mut asking = use_signal(|| false);
    let shared = use_hook(|| CopyValue::new((compose.clone(), handle.clone())));
    let request_close = move || {
        let (compose, handle) = shared.read().clone();
        spawn(async move {
            let html = handle.get_html().await;
            let changed = compose.0.has_field_changes() || compose.0.has_attachment_changes() || html != *saved_html.peek();
            match close_step(compose.0.can_close(), changed) {
                CloseStep::Wait => {}
                CloseStep::Ask => asking.set(true),
                CloseStep::Close => finish(&compose.0).await,
            }
        });
    };

    // A restart or signing out closes the window without asking (close_all).
    let registered = use_hook(move || {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let id = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let (tx, mut requests) = tokio::sync::mpsc::unbounded_channel::<CloseRequest>();
        open_windows().push((id, tx));
        spawn(async move {
            while let Some(request) = requests.recv().await {
                let (compose, handle) = shared.read().clone();
                // A save or send under way is waited for: closing mid-send would drop it and remove the draft.
                // A send waiting for the user's answer brings its window forward, where the question is.
                let settled = async {
                    let mut shown = false;
                    while !compose.0.can_close() {
                        if compose.0.is_asking() && !std::mem::replace(&mut shown, true) {
                            window().set_visible(true);
                            window().set_focus();
                        }
                        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
                    }
                    compose.0.is_sent()
                };
                let changed = async {
                    let html = handle.get_html().await;
                    // A send started meanwhile is waited for too; one that went leaves nothing to keep.
                    while !compose.0.can_close() {
                        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
                    }
                    !compose.0.is_sent() && (compose.0.has_field_changes() || compose.0.has_attachment_changes() || html != *saved_html.peek())
                };
                let discard = async {
                    window().set_visible(false);
                    compose.0.discard().await;
                };
                match close_for_all(settled, changed, compose.0.save_draft(), request.save_draft, discard, request.done).await {
                    // Its draft could not be saved: the window comes forward with the error, as the close stops for it.
                    ForcedClose::Stays => {
                        window().set_visible(true);
                        window().set_minimized(false);
                        window().set_focus();
                        continue;
                    }
                    // It closes itself (on_sent).
                    ForcedClose::Sent => break,
                    ForcedClose::Saved | ForcedClose::Closed => {}
                }
                open_windows().retain(|(other, _)| *other != id);
                window().set_visible(false);
                close_now();
                break;
            }
        });
        id
    });
    use_drop(move || open_windows().retain(|(other, _)| *other != registered));

    // The desktop's close button: Dioxus hides the window right after this handler, so the window is shown again and
    // the close goes the title bar's way.
    let mut close_requests = use_signal(|| 0u32);
    let id = window().id();
    use_wry_event_handler(move |event, _| {
        if let Event::WindowEvent { event: WindowEvent::CloseRequested, window_id, .. } = event
            && *window_id == id
        {
            close_requests += 1;
        }
    });
    use_effect(move || {
        if close_requests() > 0 {
            window().set_visible(true);
            request_close();
        }
    });

    rsx! {
        LiveTheme { preferences: compose.0.session().preferences.clone(), color_sets: compose.0.session().color_sets.clone(),
            font: start.ui_font_family.clone(), scale: start.ui_text_scale, rounded: own_title_bar && !maximized(),
            if own_title_bar {
                TitleBar { title: state.window_title(), layout, on_close: move |_| request_close() }
            }
            ComposeView { compose: compose.clone(), handle: handle.clone(), saved_html, on_sent: move |_| close_now() }
            CardLayer { session: card_session.clone(), photos: Some(card_photos.clone()), actions: None }
            if asking() {
                ChoiceDialog {
                    title: text(S::Compose_DiscardTitle),
                    question: text(S::Compose_DiscardQuestion),
                    primary: text(S::Compose_SaveAsDraft),
                    secondary: Some(text(S::Compose_DontSave).to_owned()),
                    on_answer: move |choice| {
                        asking.set(false);
                        let compose = shared.read().0.clone();
                        match choice {
                            // A draft that could not be saved keeps the window open, with the error shown.
                            Choice::Primary => {
                                spawn(async move {
                                    if compose.0.save_draft().await {
                                        finish(&compose.0).await;
                                    }
                                });
                            }
                            Choice::Secondary => {
                                spawn(async move { finish(&compose.0).await });
                            }
                            Choice::Cancel => {}
                        }
                    }
                }
            }
            if own_title_bar {
                ResizeEdges {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn an_unchanged_window_answers_close_all_only_after_its_draft_is_gone() {
        // The old process may leave on the answer (a restart), so the automatic draft must be removed first.
        let (done, answer) = tokio::sync::oneshot::channel();
        let answer = std::rc::Rc::new(std::cell::RefCell::new(answer));
        let seen = answer.clone();
        let discard = async move {
            assert!(seen.borrow_mut().try_recv().is_err(), "answered before the draft was removed");
        };
        let outcome = close_for_all(async { false }, async { false }, async { true }, true, discard, done).await;
        assert_eq!(outcome, ForcedClose::Closed);
        assert_eq!(answer.borrow_mut().try_recv(), Ok(true));
    }

    #[tokio::test]
    async fn a_draft_that_could_not_be_saved_keeps_the_window_for_a_restart_only() {
        let (done, answer) = tokio::sync::oneshot::channel();
        assert_eq!(close_for_all(async { false }, async { true }, async { false }, true, async {}, done).await, ForcedClose::Stays);
        assert_eq!(answer.await, Ok(false));
        let (done, answer) = tokio::sync::oneshot::channel();
        assert_eq!(close_for_all(async { false }, async { true }, async { false }, false, async {}, done).await, ForcedClose::Closed);
        assert_eq!(answer.await, Ok(true));
        let (done, answer) = tokio::sync::oneshot::channel();
        assert_eq!(close_for_all(async { false }, async { true }, async { true }, true, async { panic!("a saved draft stays") }, done).await, ForcedClose::Saved);
        assert_eq!(answer.await, Ok(true));
    }

    #[tokio::test]
    async fn a_window_sending_is_closed_only_when_the_send_is_over() {
        // Signing out mid-send: the draft is neither saved nor removed while the message is on its way.
        use std::sync::atomic::{AtomicBool, Ordering};
        let over = std::sync::Arc::new(AtomicBool::new(false));
        let after = |what: &'static str| {
            let over = over.clone();
            move || assert!(over.load(Ordering::SeqCst), "{what} before the send was over")
        };
        let settled = {
            let over = over.clone();
            async move {
                tokio::time::sleep(std::time::Duration::from_millis(150)).await;
                over.store(true, Ordering::SeqCst);
                false // it failed: the window is still there
            }
        };
        let (changed, save, discard) = (after("asked for changes"), after("saved"), after("discarded"));
        let (done, answer) = tokio::sync::oneshot::channel();
        let outcome = close_for_all(settled, async move { changed(); true }, async move { save(); false }, false, async move { discard() }, done).await;
        assert_eq!(outcome, ForcedClose::Closed);
        assert_eq!(answer.await, Ok(true));

        // It went: the window closes itself; nothing to save or remove.
        let (done, answer) = tokio::sync::oneshot::channel();
        let outcome = close_for_all(async { true }, async { panic!("asked") }, async { panic!("saved") }, true, async { panic!("discarded") }, done).await;
        assert_eq!(outcome, ForcedClose::Sent);
        assert_eq!(answer.await, Ok(true));
    }

    #[test]
    fn closing_asks_only_when_something_would_be_lost_and_waits_while_busy() {
        assert_eq!(close_step(true, false), CloseStep::Close);
        assert_eq!(close_step(true, true), CloseStep::Ask);
        // Saving or sending: the window stays, nothing is asked.
        assert_eq!(close_step(false, true), CloseStep::Wait);
        assert_eq!(close_step(false, false), CloseStep::Wait);
    }
}
