//! Everything of the compose window inside its frame (C# `ComposeView`): Send and the toolbar, the busy bar and the
//! error, To (with Cc and Bcc at its end), Cc, Bcc, what Exchange says about the recipients, the subject, the editor
//! with the drop area and the line about the quoted original, and the attachments.

use crate::bind::{next_event, use_model};
use crate::compose::dialogs::{Choice, ChoiceDialog};
use crate::compose::editor::{Editor, EditorEvent, EditorHandle, EditorHost};
use crate::compose::recipient_box::{source_of, RecipientBox};
use crate::contacts::card::use_card_host;
use crate::icons::Icon;
use crate::mail::attachments::FileIcon;
use crate::mail::ConfirmDialog;
use crate::pages::Shared;
use dioxus::prelude::*;
use postaci_core::compose::reminder::AttachmentChoice;
use postaci_core::compose::view_model::{AskAttachmentFn, BodyReaderFn, ComposeEvent, ComposeViewModel};
use postaci_core::mail::main::{ConfirmFn, Confirmation};
use postaci_core::strings::{fmt, text, S};
use postaci_ews::model::{ComposeMode, MailboxAddress};
use std::cell::RefCell;
use std::rc::Rc;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{mpsc, oneshot};

/// How long the editor has to load before the window says it could not.
const EDITOR_LOAD_WAIT: Duration = Duration::from_secs(15);

/// A drag sends dragover every few dozen milliseconds while over the window; this long without one, it has left, been
/// dropped elsewhere or ended.
const DRAG_QUIET: Duration = Duration::from_millis(300);

/// A question the view model asks while sending.
enum Question {
    Attachment(String, oneshot::Sender<AttachmentChoice>),
    Confirm(Confirmation, oneshot::Sender<bool>),
}

/// Starts a send; the view model ignores a second one while the first is on its way.
fn send(compose: &Shared<ComposeViewModel>) {
    let compose = compose.clone();
    spawn(async move { compose.0.send().await });
}

fn save(compose: &Shared<ComposeViewModel>) {
    let compose = compose.clone();
    spawn(async move {
        compose.0.save_draft().await;
    });
}

/// Files from the desktop's picker.
fn pick_files(compose: &Shared<ComposeViewModel>) {
    let compose = compose.clone();
    spawn(async move {
        let Some(files) = rfd::AsyncFileDialog::new().pick_files().await else { return };
        let paths: Vec<PathBuf> = files.iter().map(|f| f.path().to_path_buf()).collect();
        attach(&compose, paths).await;
    });
}

/// Files as new attachments; one that cannot be read is said in the error bar.
async fn attach(compose: &Shared<ComposeViewModel>, paths: Vec<PathBuf>) {
    for path in paths {
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        match tokio::fs::read(&path).await {
            Ok(content) => compose.0.add_attachment(&name, content),
            Err(e) => compose.0.attach_failed(&name, &e),
        }
    }
}

/// The view model's questions while sending, answered in the window's dialogs.
fn connect_questions(compose: &ComposeViewModel, handle: &EditorHandle, mut question: Signal<Option<Question>>) {
    let (asks, mut asked) = mpsc::unbounded_channel::<Question>();
    let to_ask = asks.clone();
    let ask: AskAttachmentFn = Arc::new(move |word| {
        let asks = to_ask.clone();
        Box::pin(async move {
            let (answer, answered) = oneshot::channel();
            if asks.send(Question::Attachment(word, answer)).is_err() {
                return AttachmentChoice::Cancel;
            }
            answered.await.unwrap_or(AttachmentChoice::Cancel)
        })
    });
    let confirm: ConfirmFn = Arc::new(move |q| {
        let asks = asks.clone();
        Box::pin(async move {
            let (answer, answered) = oneshot::channel();
            if asks.send(Question::Confirm(q, answer)).is_err() {
                return false;
            }
            answered.await.unwrap_or(false)
        })
    });
    let reader = handle.clone();
    let read: BodyReaderFn = Arc::new(move || {
        let reader = reader.clone();
        Box::pin(async move { reader.get_html().await })
    });
    compose.set_ask_attachment(ask);
    compose.set_confirm(confirm);
    compose.set_read_body(read);
    spawn(async move {
        while let Some(q) = asked.recv().await {
            question.set(Some(q));
        }
    });
}

#[component]
pub fn ComposeView(compose: Shared<ComposeViewModel>, handle: EditorHandle, saved_html: Signal<String>, on_sent: EventHandler<()>) -> Element {
    let state = use_model(compose.0.state());
    let source = use_hook(|| source_of(compose.clone()));
    // A pill's name opens the card, without its buttons (C# `CardFor`: no compose from a compose window).
    let card_host = use_card_host();
    let on_pill_open = card_host.map(|host| EventHandler::new(move |(person, anchor): (MailboxAddress, String)| host.open(person, anchor, false)));
    let mut question = use_signal(|| Option::<Question>::None);
    let mut dragging = use_signal(|| false);
    // The drop area shows while drags pass over the window and goes once they stop: no dragleave can be trusted to
    // come (leaving the window, a text drag ending in the subject).
    let mut drags = use_signal(|| 0u64);
    let mut drag_over = move || {
        dragging.set(true);
        let seen = *drags.peek() + 1;
        drags.set(seen);
        spawn(async move {
            tokio::time::sleep(DRAG_QUIET).await;
            if *drags.peek() == seen {
                dragging.set(false);
            }
        });
    };
    let mut ready = use_signal(|| false);
    let mut editor_failed = use_signal(|| false);

    // Opening (C# `ComposeWindow`): the questions, the editor's text and focus, the MailTips, then the quoted original.
    // While the quoted original is on its way the text takes no typing (it would be replaced); once it is in, a reply's
    // caret goes back to the start, as when the window opened.
    let loading = state.is_loading_original;
    let focus_text = matches!(state.mode, ComposeMode::Reply | ComposeMode::ReplyAll) || state.is_editing_draft;
    let mut was_loading = use_signal(|| false);
    let h_edit = handle.clone();
    use_effect(use_reactive!(|loading| {
        h_edit.set_editable(!loading);
        if loading {
            was_loading.set(true);
        } else if *was_loading.peek() {
            was_loading.set(false);
            if focus_text {
                h_edit.focus_start();
            }
        }
    }));

    let (c, h) = (compose.clone(), handle.clone());
    use_hook(move || {
        connect_questions(&c.0, &h, question);
        c.0.mark_fields_saved();
        c.0.set_check_recipients(true);
        h.set_html(&c.0.initial_html());
        let s = c.0.state().snapshot();
        if matches!(s.mode, ComposeMode::Reply | ComposeMode::ReplyAll) || s.is_editing_draft {
            h.focus_start();
        }
        let tips = c.clone();
        spawn(async move { tips.0.refresh_mail_tips().await });
        let prepared = c.clone();
        spawn(async move { prepared.0.prepare().await });

        let (events_of, mut events, editor) = (c.clone(), c.0.events(), h.clone());
        spawn(async move {
            while let Some(event) = next_event(&mut events).await {
                match event {
                    ComposeEvent::BodyReplaced(html) => {
                        editor.set_html(&html);
                        saved_html.set(editor.get_html().await);
                    }
                    ComposeEvent::DraftSaved => saved_html.set(editor.get_html().await),
                    ComposeEvent::Sent => on_sent.call(()),
                    ComposeEvent::AttachRequested => pick_files(&events_of),
                    // The mail page follows the window's events and signs out.
                    ComposeEvent::PasswordRefused => {}
                }
            }
        });
        spawn(async move {
            tokio::time::sleep(EDITOR_LOAD_WAIT).await;
            if !*ready.peek() {
                editor_failed.set(true);
            }
        });
    });
    let to_first = !matches!(state.mode, ComposeMode::Reply | ComposeMode::ReplyAll) && !state.is_editing_draft;
    use_effect(move || {
        if to_first {
            document::eval("document.getElementById('recipients-to')?.focus();");
        }
    });

    let on_editor = {
        let (c, h) = (compose.clone(), handle.clone());
        move |event: EditorEvent| match event {
            EditorEvent::Ready => {
                ready.set(true);
                editor_failed.set(false);
                let h = h.clone();
                spawn(async move { saved_html.set(h.get_html().await) });
            }
            EditorEvent::Key { key, ctrl: true, .. } if key == "Enter" => send(&c),
            EditorEvent::Key { key, ctrl: true, .. } if key.eq_ignore_ascii_case("s") => save(&c),
            EditorEvent::DragFiles => drag_over(),
            _ => {}
        }
    };

    let c = compose.clone();
    let on_key = move |e: KeyboardEvent| {
        if !e.modifiers().ctrl() {
            return;
        }
        match e.key() {
            Key::Enter => {
                e.prevent_default();
                send(&c);
            }
            Key::Character(k) if k.eq_ignore_ascii_case("s") => {
                e.prevent_default();
                save(&c);
            }
            _ => {}
        }
    };

    let error = state.error_message.clone().or_else(|| editor_failed().then(|| fmt(S::Compose_EditorFailed, &[&"—"])));
    let tips = state.mail_tips_text();
    let high = state.is_high_importance;
    let (c_send, c_attach, c_save, c_high, c_err) = (compose.clone(), compose.clone(), compose.clone(), compose.clone(), compose.clone());
    let (c_cc, c_bcc, c_subject, c_drop, c_orig) = (compose.clone(), compose.clone(), compose.clone(), compose.clone(), compose.clone());
    let copies = rsx! {
        if state.offers_copies() {
            span { class: "copy-links",
                if !state.show_cc {
                    button { class: "link",
                        onclick: move |_| {
                            c_cc.0.show_cc();
                            document::eval("setTimeout(() => document.getElementById('recipients-cc')?.focus(), 0);");
                        },
                        {text(S::Compose_Cc)}
                    }
                }
                if state.offers_both_copies() {
                    span { class: "muted", "aria-hidden": "true", "·" }
                }
                if !state.show_bcc {
                    button { class: "link",
                        onclick: move |_| {
                            c_bcc.0.show_bcc();
                            document::eval("setTimeout(() => document.getElementById('recipients-bcc')?.focus(), 0);");
                        },
                        {text(S::Compose_Bcc)}
                    }
                }
            }
        }
    };

    rsx! {
        div { class: "compose", onkeydown: on_key,
            ondragover: move |e| {
                e.prevent_default();
                drag_over();
            },
            div { class: "compose-bar",
                // As C#'s CanSubmit: not while the original loads or a save or send is on its way.
                button { class: "btn accent", title: "{text(S::Compose_Send)} (Ctrl+Enter)", disabled: state.is_busy, onclick: move |_| send(&c_send),
                    Icon { name: "send", size: 16 }
                    {text(S::Compose_Send)}
                }
                div { class: "bar-sep" }
                button { class: "btn ghost", onclick: move |_| pick_files(&c_attach),
                    Icon { name: "paperclip", size: 16 }
                    {text(S::Compose_Attach)}
                }
                button { class: "btn ghost", title: "{text(S::Compose_SaveDraft)} (Ctrl+S)", disabled: state.is_busy, onclick: move |_| save(&c_save),
                    Icon { name: "save", size: 16 }
                    {text(S::Compose_SaveDraft)}
                }
                // On: a light fill, and the exclamation mark in the message list's red.
                button { class: if high { "btn ghost toggle on" } else { "btn ghost toggle" }, "aria-pressed": "{high}",
                    onclick: move |_| c_high.0.set_high_importance(!high),
                    Icon { name: "important", size: 16 }
                    {text(S::Mail_HighImportance)}
                }
                div { class: "grow" }
                if let Some(info) = state.info_message.clone() {
                    span { class: "compose-info", "aria-live": "polite", "{info}" }
                }
            }
            if state.is_busy {
                div { class: "progress", role: "progressbar" }
            }
            if let Some(error) = error {
                div { class: "bar error compose-error", role: "alert",
                    Icon { name: "triangle-alert", size: 16 }
                    span { class: "grow", "{error}" }
                    button { class: "icon-btn", title: text(S::Common_Close), "aria-label": text(S::Common_Close),
                        onclick: move |_| {
                            editor_failed.set(false);
                            c_err.0.dismiss_error();
                        },
                        Icon { name: "x", size: 14 }
                    }
                }
            }
            // A reply's or forward's quoted original on its way into the editor.
            if state.is_loading_original {
                div { class: "progress", role: "progressbar", title: text(S::Compose_LoadingOriginal),
                    "aria-label": text(S::Compose_LoadingOriginal) }
            }
            div { class: "compose-fields",
                RecipientBox { source: source.clone(), value: state.to.clone(), marks: state.recipient_marks.clone(), id: "to",
                    on_change: { let c = compose.clone(); move |v: String| c.0.set_to(&v) },
                    label: text(S::Compose_To), placeholder: Some(text(S::Compose_RecipientsPlaceholder).to_owned()), trailing: copies, on_pill_open }
                if state.show_cc {
                    RecipientBox { source: source.clone(), value: state.cc.clone(), marks: state.recipient_marks.clone(), id: "cc",
                        on_change: { let c = compose.clone(); move |v: String| c.0.set_cc(&v) },
                        label: text(S::Compose_Cc), on_pill_open }
                }
                if state.show_bcc {
                    RecipientBox { source: source.clone(), value: state.bcc.clone(), marks: state.recipient_marks.clone(), id: "bcc",
                        on_change: { let c = compose.clone(); move |v: String| c.0.set_bcc(&v) },
                        label: text(S::Compose_Bcc), on_pill_open }
                }
                // What Exchange says about the recipients: information only, sending is not blocked.
                if !tips.is_empty() {
                    div { class: "bar warning compose-tips", role: "status",
                        Icon { name: "triangle-alert", size: 16 }
                        div { class: "tips-text",
                            b { {text(S::MailTips_Title)} }
                            span { "{tips}" }
                        }
                    }
                }
                div { class: "rbox",
                    label { class: "rbox-label", r#for: "compose-subject", {text(S::Common_Subject)} }
                    SubjectBox { value: state.subject.clone(), on_input: move |v: String| c_subject.0.set_subject(&v) }
                }
            }
            div { class: "compose-body",
                div { class: "editor-wrap",
                    Editor { handle: handle.clone(), host: EditorHost::compose(compose.clone()), on_event: on_editor }
                    // Where to drop files, over the editor (the attachment area shows only once there are some).
                    if dragging() {
                        div { class: "drop-overlay",
                            ondragover: move |e| {
                                e.prevent_default();
                                drag_over();
                            },
                            ondrop: move |e| {
                                e.prevent_default();
                                dragging.set(false);
                                let paths: Vec<PathBuf> = e.data_transfer().files().iter().map(|f| f.path()).collect();
                                let compose = c_drop.clone();
                                spawn(async move { attach(&compose, paths).await });
                            },
                            Icon { name: "paperclip", size: 24 }
                            span { {text(S::Compose_DropToAttach)} }
                        }
                    }
                }
                if state.is_response {
                    div { class: "original-line",
                        Icon { name: "reply", size: 12 }
                        span { "{text(S::Compose_OriginalAppended)} · {state.original_summary}" }
                    }
                }
            }
            if state.shows_attachment_area() {
                div { class: "compose-atts",
                    div { class: "compose-atts-head",
                        Icon { name: "paperclip", size: 14 }
                        span { class: "grow", "{state.attachments_header()}" }
                        if state.can_add_original_attachments() {
                            button { class: "link",
                                onclick: move |_| {
                                    let compose = c_orig.clone();
                                    spawn(async move { compose.0.add_original_attachments().await });
                                },
                                "{state.add_original_attachments_text()}"
                            }
                        }
                        span { class: "muted", {text(S::Compose_DropHere)} }
                    }
                    div { class: "catt-list",
                        for a in state.existing_attachments.iter().cloned() {
                            div { key: "{a.id}", class: "catt", title: "{a.name}",
                                FileIcon { name: a.name.clone(), is_item: a.is_item_attachment, size: 18 }
                                span { class: "catt-name", "{a.name}" }
                                button { title: text(S::Compose_RemoveFromDraft),
                                    "aria-label": "{text(S::Compose_RemoveFromDraft)} {a.name}",
                                    onclick: {
                                        let (compose, id) = (compose.clone(), a.id.clone());
                                        move |_| compose.0.remove_existing_attachment(&id)
                                    },
                                    Icon { name: "x", size: 12 }
                                }
                            }
                        }
                        for (i, a) in state.attachments.iter().cloned().enumerate() {
                            div { key: "new-{i}-{a.name}", class: "catt", title: "{a.name}",
                                FileIcon { name: a.name.clone(), is_item: false, size: 18 }
                                span { class: "catt-name", "{a.name}" }
                                button { title: text(S::Common_Remove), "aria-label": "{text(S::Common_Remove)} {a.name}",
                                    onclick: {
                                        let compose = compose.clone();
                                        move |_| compose.0.remove_attachment(i)
                                    },
                                    Icon { name: "x", size: 12 }
                                }
                            }
                        }
                    }
                }
            }
            match &*question.read() {
                Some(Question::Attachment(word, _)) => rsx! {
                    ChoiceDialog {
                        title: text(S::Compose_AttachmentReminderTitle),
                        question: fmt(S::Compose_AttachmentReminderText, &[word]),
                        primary: text(S::Compose_AddAttachment),
                        secondary: Some(text(S::Compose_SendAnyway).to_owned()),
                        on_answer: move |choice| {
                            if let Some(Question::Attachment(_, answer)) = question.take() {
                                let _ = answer.send(match choice {
                                    Choice::Primary => AttachmentChoice::AddAttachment,
                                    Choice::Secondary => AttachmentChoice::SendAnyway,
                                    Choice::Cancel => AttachmentChoice::Cancel,
                                });
                            }
                        }
                    }
                },
                Some(Question::Confirm(q, _)) => rsx! {
                    ConfirmDialog { question: q.clone(),
                        on_answer: move |yes| {
                            if let Some(Question::Confirm(_, answer)) = question.take() {
                                let _ = answer.send(yes);
                            }
                        }
                    }
                },
                None => rsx! {},
            }
        }
    }
}
/// The subject's text box. What is typed is never written back to it: with a letter typed before the answer to the one
/// before it, that would undo the letter and send the caret to the end. A subject that comes from elsewhere (a draft, a
/// reply) makes the box anew.
#[component]
pub fn SubjectBox(value: String, on_input: EventHandler<String>) -> Element {
    // The text the box holds, and how many times it was made.
    let held = use_hook(|| Rc::new(RefCell::new((value.clone(), 0u32))));
    if held.borrow().0 != value {
        let mut held = held.borrow_mut();
        *held = (value.clone(), held.1 + 1);
    }
    let made = held.borrow().1;
    rsx! {
        for n in [made] {
            input { key: "{n}", id: "compose-subject", class: "subject-input", r#type: "text", initial_value: "{value}",
                oninput: {
                    let held = held.clone();
                    move |e: FormEvent| {
                        held.borrow_mut().0 = e.value();
                        on_input.call(e.value());
                    }
                } }
        }
    }
}

