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
use postaci_core::theme::default_palette;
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
    Config::new()
        .with_window(
            WindowBuilder::new()
                .with_title(title)
                .with_decorations(system_title_bar)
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
        LiveTheme { preferences: compose.0.session().preferences.clone(), palette: default_palette().clone(),
            font: start.ui_font_family.clone(), scale: start.ui_text_scale,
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

    #[test]
    fn closing_asks_only_when_something_would_be_lost_and_waits_while_busy() {
        assert_eq!(close_step(true, false), CloseStep::Close);
        assert_eq!(close_step(true, true), CloseStep::Ask);
        // Saving or sending: the window stays, nothing is asked.
        assert_eq!(close_step(false, true), CloseStep::Wait);
        assert_eq!(close_step(false, false), CloseStep::Wait);
    }
}
