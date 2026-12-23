//! The mail page (C# `MailPage.xaml`): folders, the message list and the reading pane in three columns, with
//! splitters between them whose widths are kept; the page's keyboard shortcuts; the question asked before what cannot
//! be undone.

pub mod attachments;
pub mod body;
pub mod columns;
pub mod folders;
pub mod header;
pub mod list;
pub mod meeting;
pub mod move_picker;
pub mod print;
pub mod protocol;
pub mod reading;
pub mod row;
pub mod undo_bar;
pub mod vlist;

use crate::bind::use_model;
use crate::pages::Shared;
use crate::shortcuts::{self, Focus, KeyPress, MailCommand};
use columns::Column;
use dioxus::prelude::*;
use folders::FolderPane;
use list::ListPane;
use reading::ReadingPane;
use postaci_core::mail::main::{Confirmation, MainViewModel};
use postaci_core::strings::{text, S};
use std::sync::Arc;
use tokio::sync::{mpsc, oneshot};

/// The page's view state that its parts share (what C# keeps on the page's controls).
#[derive(Clone, Copy)]
pub struct MailUi {
    /// Check boxes on the rows (the "Birden çok ileti seç" button).
    pub select_mode: Signal<bool>,
    /// The row a Shift pick starts from.
    pub anchor: Signal<Option<String>>,
    /// The rows being dragged to a folder.
    pub dragging: Signal<Vec<String>>,
    /// Where the keyboard focus is, for the keys that differ while typing.
    pub focus: Signal<Focus>,
    /// Ctrl+Shift+V asks the reading pane's Move button to open its folder list.
    pub move_open: Signal<bool>,
}

type Question = (Confirmation, oneshot::Sender<bool>);

/// Asks the user a yes/no question in the page's dialog (C# `Dialogs.ConfirmAsync`).
#[derive(Clone)]
pub struct Asker(mpsc::UnboundedSender<Question>);

impl Asker {
    pub(crate) fn new(questions: mpsc::UnboundedSender<Question>) -> Asker {
        Asker(questions)
    }

    /// Yes (go ahead) or no; no when the page is gone.
    pub async fn ask(&self, question: Confirmation) -> bool {
        let (answer, answered) = oneshot::channel();
        if self.0.send((question, answer)).is_err() {
            return false;
        }
        answered.await.unwrap_or(false)
    }
}

/// A string as a JavaScript literal, for the page scripts that focus and scroll.
pub fn js_string(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if (c as u32) < 0x20 || c == '\u{2028}' || c == '\u{2029}' => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// A splitter being dragged: which column, and where the drag started.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Drag {
    folders: bool,
    start_x: f64,
    start_w: f64,
}

#[component]
pub fn MailPage(mail: Shared<MainViewModel>) -> Element {
    let state = use_model(mail.state());
    let prefs = use_model(&mail.session().preferences);
    let ui = use_context_provider(|| MailUi {
        select_mode: Signal::new(false),
        anchor: Signal::new(None),
        dragging: Signal::new(Vec::new()),
        focus: Signal::new(Focus::Other),
        move_open: Signal::new(false),
    });
    let mut question = use_signal(|| Option::<Question>::None);
    let asker = use_hook(|| {
        let (tx, mut rx) = mpsc::unbounded_channel::<Question>();
        spawn(async move {
            while let Some(q) = rx.recv().await {
                question.set(Some(q));
            }
        });
        let asker = Asker(tx);
        let ask = asker.clone();
        mail.set_confirm(move |c| {
            let ask = ask.clone();
            Box::pin(async move { ask.ask(c).await })
        });
        asker
    });
    use_context_provider(|| asker.clone());
    let photos = use_hook(|| Shared(Arc::new(mail.session().photos.clone())));
    // The message frame's pictures and attachments come from this page's open message.
    use_hook(|| protocol::serve(Some(mail.0.as_ref().clone())));
    use_drop(|| protocol::serve(None));
    // --measure: the numbers, once the first list is there.
    let measured = mail.0.as_ref().clone();
    use_effect(move || {
        if let Some(args) = crate::shell::Startup::try_get().map(|s| &s.args).filter(|a| a.measure) {
            let first_paint = crate::measure::elapsed_ms();
            spawn(crate::measure::run(measured.clone(), first_paint, args.demo_large));
        }
    });
    let row_photos = prefs.show_sender_photos.then(|| photos.clone());

    let mut folder_w = use_signal(|| columns::FOLDERS.restored(prefs.mail_folder_pane_width));
    let mut list_w = use_signal(|| columns::LIST.restored(prefs.mail_list_pane_width));
    let mut drag = use_signal(|| Option::<Drag>::None);
    let save_width = {
        let mail = mail.clone();
        move |folders: bool, w: f64| {
            mail.session().preferences.update(|p| {
                if folders {
                    p.mail_folder_pane_width = columns::FOLDERS.to_saved(w);
                } else {
                    p.mail_list_pane_width = columns::LIST.to_saved(w);
                }
            });
        }
    };
    let save_drag = save_width.clone();

    let on_key = {
        let mail = mail.clone();
        move |e: KeyboardEvent| {
            let key = e.key().to_string();
            let m = e.modifiers();
            let press = KeyPress { key: &key, ctrl: m.ctrl(), shift: m.shift(), alt: m.alt() };
            let Some(command) = shortcuts::mail(press, *ui.focus.peek()) else { return };
            run(&mail, ui, command, &e);
        }
    };
    let columns_style = format!(
        "grid-template-columns:{}px var(--gap) {}px var(--gap) minmax(0,1fr)",
        folder_w(),
        list_w()
    );
    let _ = &state;
    rsx! {
        div { class: "mail-page", style: "{columns_style}", onkeydown: on_key,
            FolderPane { mail: mail.clone(), photos: Some(photos.clone()) }
            Splitter { column: columns::FOLDERS, width: folder_w, label: text(S::Mail_FolderPane),
                on_start: move |x| drag.set(Some(Drag { folders: true, start_x: x, start_w: *folder_w.peek() })),
                on_saved: { let save = save_width.clone(); move |w| save(true, w) } }
            ListPane { mail: mail.clone(), photos: row_photos.clone() }
            Splitter { column: columns::LIST, width: list_w, label: text(S::Mail_ListPane),
                on_start: move |x| drag.set(Some(Drag { folders: false, start_x: x, start_w: *list_w.peek() })),
                on_saved: move |w| save_width(false, w) }
            ReadingPane { mail: mail.clone(), photos: row_photos }
            if let Some(d) = drag() {
                // While a splitter is dragged, a cover takes the mouse so the panes under it do not.
                div { class: "drag-cover",
                    onmousemove: move |e: MouseEvent| {
                        let column = if d.folders { columns::FOLDERS } else { columns::LIST };
                        let w = columns::clamp_width(d.start_w + e.client_coordinates().x - d.start_x, column.min, column.max);
                        if d.folders { folder_w.set(w) } else { list_w.set(w) }
                    },
                    onmouseup: move |_| {
                        drag.set(None);
                        let w = if d.folders { *folder_w.peek() } else { *list_w.peek() };
                        save_drag(d.folders, w);
                    },
                }
            }
            if let Some((q, _)) = &*question.read() {
                ConfirmDialog { question: q.clone(), on_answer: move |yes: bool| {
                    if let Some((_, answer)) = question.write().take() {
                        let _ = answer.send(yes);
                    }
                } }
            }
        }
    }
}

/// Carries out a page shortcut (C# `MailPage.xaml` accelerators and `OnMessageListKeyDown`).
fn run(mail: &Shared<MainViewModel>, mut ui: MailUi, command: MailCommand, e: &KeyboardEvent) {
    use MailCommand::*;
    let state = mail.state().snapshot();
    let go = |f: fn(MainViewModel) -> std::pin::Pin<Box<dyn std::future::Future<Output = ()>>>| {
        let mail = mail.0.as_ref().clone();
        spawn(f(mail));
    };
    match command {
        NewMail | Reply | ReplyAll | Forward => match compose_for(command, &state) {
            Some(kind) => open_compose(mail, kind),
            None => return,
        },
        Delete if state.has_selection() => go(|m| Box::pin(async move { m.delete().await })),
        Move if state.has_selection() => ui.move_open.set(true),
        MarkRead if state.can_mark_read() => go(|m| Box::pin(async move { m.mark_read().await })),
        MarkUnread if state.can_mark_unread() => go(|m| Box::pin(async move { m.mark_unread().await })),
        FocusSearch => {
            document::eval("const s = document.getElementById('mail-search'); if (s) { s.focus(); s.select(); }");
        }
        SelectAll => {
            let all: Vec<String> = state.messages.iter().filter(|m| !m.is_placeholder).map(|m| m.key()).collect();
            mail.set_selection(&all);
        }
        Expand | Collapse => {
            let open = command == Expand;
            let Some(row) = state.selected_message.as_deref().and_then(|k| state.row(k)) else { return };
            if row.can_expand() && row.is_expanded != open {
                let (mail, key) = (mail.0.as_ref().clone(), row.key());
                spawn(async move { mail.toggle_conversation(&key).await });
            } else if !open && let Some(parent) = row.parent_id().and_then(|p| state.row(p)) {
                let key = parent.key();
                mail.select_message(Some(&key));
                let id = js_string(&format!("row-{key}"));
                document::eval(&format!("document.getElementById({id})?.focus();"));
            } else {
                return;
            }
        }
        Escape => {
            if *ui.select_mode.peek() {
                ui.select_mode.set(false);
            } else if state.is_search_active() {
                go(|m| Box::pin(async move { m.clear_search().await }));
            } else {
                return;
            }
        }
        Print if state.has_current() => print_open(mail),
        SendReceive => go(|m| Box::pin(async move { m.send_receive().await })),
        Refresh => go(|m| Box::pin(async move { m.refresh().await })),
        Undo if state.undo.is_some() => go(|m| Box::pin(async move { m.undo().await })),
        _ => return,
    }
    e.prevent_default();
    e.stop_propagation();
}

/// A splitter between two columns: dragged with the mouse, or moved 10 px with ← → (C# `GridSplitter`).
#[component]
pub(crate) fn Splitter(column: Column, width: Signal<f64>, label: String, on_start: EventHandler<f64>, on_saved: EventHandler<f64>) -> Element {
    rsx! {
        div { class: "split", role: "separator", tabindex: "0", "aria-orientation": "vertical", "aria-label": "{label}",
            "aria-valuenow": "{width().round()}", "aria-valuemin": "{column.min}", "aria-valuemax": "{column.max}",
            onmousedown: move |e: MouseEvent| {
                e.prevent_default();
                on_start.call(e.client_coordinates().x);
            },
            onkeydown: move |e: KeyboardEvent| {
                let step = match e.key() {
                    Key::ArrowLeft => -10.0,
                    Key::ArrowRight => 10.0,
                    _ => return,
                };
                e.prevent_default();
                let w = columns::clamp_width(*width.peek() + step, column.min, column.max);
                width.set(w);
                on_saved.call(w);
            },
        }
    }
}

/// The question before what cannot be undone: Enter keeps everything (Cancel is the default), as on Windows.
#[component]
pub fn ConfirmDialog(question: Confirmation, on_answer: EventHandler<bool>) -> Element {
    rsx! {
        div { class: "scrim",
            div { class: "dialog", role: "alertdialog", "aria-modal": "true", "aria-labelledby": "dialog-title",
                "aria-describedby": "dialog-text",
                onkeydown: move |e: KeyboardEvent| {
                    e.stop_propagation();
                    if e.key() == Key::Escape {
                        on_answer.call(false);
                    }
                },
                h2 { id: "dialog-title", "{question.title}" }
                p { id: "dialog-text", "{question.question}" }
                div { class: "dialog-buttons",
                    button { class: "btn danger", onclick: move |_| on_answer.call(true), "{question.confirm}" }
                    button { class: "btn accent", onmounted: move |e| async move { let _ = e.set_focus(true).await; },
                        onclick: move |_| on_answer.call(false), {text(S::Common_Cancel)} }
                }
            }
        }
    }
}

/// Which compose window a page shortcut opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ComposeKind {
    New,
    Reply,
    ReplyAll,
    Forward,
    EditDraft,
}

/// The compose window `command` opens now: a new message always, a reply or forward only with a message open.
pub fn compose_for(command: MailCommand, state: &postaci_core::mail::list::MailState) -> Option<ComposeKind> {
    match command {
        MailCommand::NewMail => Some(ComposeKind::New),
        MailCommand::Reply if state.can_respond() => Some(ComposeKind::Reply),
        MailCommand::ReplyAll if state.can_respond() => Some(ComposeKind::ReplyAll),
        MailCommand::Forward if state.can_respond() => Some(ComposeKind::Forward),
        _ => None,
    }
}

/// The open message's printout (the body with its printing header, on a light page), none without one.
pub fn print_document(state: &postaci_core::mail::list::MailState, prefs: &postaci_core::preferences::UserPreferences) -> Option<String> {
    let current = state.current.as_ref()?;
    // Light whatever the app's theme, with the reading font and zoom; remote pictures only if this message allows them.
    let options = body::body_options(prefs, false, current.allow_remote_content, true, "");
    Some(postaci_core::message_html::prepare(&current.body_html(&chrono::Local::now()), &options))
}

/// Prints the open message; nothing without one.
pub fn print_open(mail: &MainViewModel) {
    let prefs = mail.session().preferences.snapshot();
    if let Some(document) = print_document(&mail.state().snapshot(), &prefs) {
        print::open(document);
    }
}

/// Opens the compose window for `kind`; nothing when the page has nothing to answer or no draft open.
pub fn open_compose(mail: &MainViewModel, kind: ComposeKind) {
    let compose = match kind {
        ComposeKind::New => Some(mail.new_mail()),
        ComposeKind::Reply => mail.reply(),
        ComposeKind::ReplyAll => mail.reply_all(),
        ComposeKind::Forward => mail.forward(),
        ComposeKind::EditDraft => mail.edit_draft(),
    };
    if let Some(compose) = compose {
        crate::compose::window::open(compose);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use postaci_core::mail::items::MessageDetailViewModel;
    use postaci_core::mail::list::MailState;
    use postaci_ews::model::{Importance, ItemId, MailDetail};

    fn open_message() -> MessageDetailViewModel {
        MessageDetailViewModel::new(
            MailDetail {
                item_id: ItemId::new("1", None),
                subject: "Rapor".into(),
                from: None,
                to: vec![],
                cc: vec![],
                bcc: vec![],
                sent: None,
                received: None,
                body: String::new(),
                is_html: true,
                is_read: true,
                importance: Importance::Normal,
                attachments: vec![],
                item_class: None,
            },
            None,
        )
    }

    #[test]
    fn print_is_offered_for_an_open_message() {
        let prefs = postaci_core::preferences::UserPreferences { theme: postaci_core::preferences::AppTheme::Dark, ..Default::default() };
        assert_eq!(print_document(&MailState::default(), &prefs), None);
        let open = MailState { current: Some(open_message()), ..MailState::default() };
        let document = print_document(&open, &prefs).expect("a message is open");
        // With its printing header, on a light page (C# turns "Açık arka plan" on to print).
        assert!(document.contains("class=\"pc-print\"") && document.contains("Rapor"), "{document}");
        assert!(!document.contains("color-scheme:dark"), "{document}");
    }

    #[test]
    fn shortcuts_open_compose_only_when_there_is_something_to_answer() {
        let empty = MailState::default();
        assert_eq!(compose_for(MailCommand::NewMail, &empty), Some(ComposeKind::New));
        assert_eq!(compose_for(MailCommand::Reply, &empty), None);
        assert_eq!(compose_for(MailCommand::ReplyAll, &empty), None);
        assert_eq!(compose_for(MailCommand::Forward, &empty), None);

        let open = MailState { current: Some(open_message()), ..MailState::default() };
        assert_eq!(compose_for(MailCommand::Reply, &open), Some(ComposeKind::Reply));
        assert_eq!(compose_for(MailCommand::ReplyAll, &open), Some(ComposeKind::ReplyAll));
        assert_eq!(compose_for(MailCommand::Forward, &open), Some(ComposeKind::Forward));
        assert_eq!(compose_for(MailCommand::NewMail, &open), Some(ComposeKind::New));
        // Printing and the other commands are not compose windows.
        assert_eq!(compose_for(MailCommand::Print, &open), None);
        assert_eq!(compose_for(MailCommand::Delete, &open), None);
    }
}
