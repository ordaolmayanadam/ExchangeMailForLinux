//! The open message's attachments (C# `MailPage.xaml` attachment cards): a card per attachment, 240 px wide, that
//! opens it on a click; its arrow (or a right click) offers Open and Save as; with several, their number and size, and
//! "Tümünü kaydet". An opened attachment is written to a folder of its own in the cache and opened in its app.

use crate::desktop;
use crate::icons::Icon;
use crate::pages::Shared;
use dioxus::prelude::*;
use postaci_core::error_text::describe;
use postaci_core::format::file_kind::{self, FileKind};
use postaci_core::mail::attachments::file_name_for;
use postaci_core::mail::items::AttachmentViewModel;
use postaci_core::mail::main::MainViewModel;
use postaci_core::paths;
use postaci_core::strings::{fmt, text, S};
use postaci_ews::error::EwsError;
use postaci_ews::model::{AttachmentContent, AttachmentInfo};
use std::collections::HashSet;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

/// A new folder under `root` for one opened attachment, so two of the same name never meet (C# a GUID folder). The
/// `Attachments` folder above them is made readable only by the user.
pub fn open_folder(root: &Path) -> PathBuf {
    static COUNT: AtomicU64 = AtomicU64::new(0);
    let opened = root.join("Attachments");
    #[cfg(unix)]
    {
        use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
        let _ = std::fs::DirBuilder::new().recursive(true).mode(0o700).create(&opened);
        let _ = std::fs::set_permissions(&opened, std::fs::Permissions::from_mode(0o700));
    }
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    opened.join(format!("{nanos:x}-{:x}-{:x}", std::process::id(), COUNT.fetch_add(1, Ordering::Relaxed)))
}

/// Takes away the attachments opened before (`main` calls it at start; C# deleted its temporary folder too), so they
/// do not stay on disk for good.
pub fn clear_opened(root: &Path) {
    let _ = std::fs::remove_dir_all(root.join("Attachments"));
}

/// The names (lowercased) of the files in `folder`.
pub fn taken_names(folder: &Path) -> HashSet<String> {
    std::fs::read_dir(folder)
        .map(|entries| entries.flatten().map(|e| e.file_name().to_string_lossy().to_lowercase()).collect())
        .unwrap_or_default()
}

/// Writes an attachment into `folder` under its own name, "ad (2).pdf" when that is taken; never over a file.
pub fn write_into(folder: &Path, attachment: &AttachmentInfo, content: &[u8]) -> std::io::Result<PathBuf> {
    std::fs::create_dir_all(folder)?;
    let path = folder.join(file_name_for(attachment, &taken_names(folder)));
    std::fs::OpenOptions::new().write(true).create_new(true).open(&path)?.write_all(content)?;
    Ok(path)
}

/// Opens an attachment in its app; when no app takes it, offers to save it (C# `OpenAttachmentAsync`).
async fn open(mail: MainViewModel, attachment: AttachmentViewModel) {
    let written = match mail.download_attachment(&attachment).await {
        Ok(content) => write_into(&open_folder(&paths::cache_dir()), &attachment.info, &content.content).map_err(|e| e.to_string()),
        Err(e) => Err(describe(&e)),
    };
    match written {
        Ok(path) => {
            if !desktop::open_file(&path).await {
                save_as(mail, attachment).await;
            }
        }
        Err(e) => mail.show_error(fmt(S::Mail_AttachmentOpenFailed, &[&e])),
    }
}

/// Saves a file where the user picks: the file dialog, then `download` (not started when the user cancels), then the
/// file written. None when the user cancelled; the error's text otherwise (C# `SaveAttachmentAsync`).
pub async fn save_as_with<F>(info: &AttachmentInfo, download: F) -> Result<Option<PathBuf>, String>
where
    F: std::future::Future<Output = Result<AttachmentContent, EwsError>>,
{
    let Some(path) = desktop::save_file_dialog(&file_name_for(info, &HashSet::new())).await else { return Ok(None) };
    let content = download.await.map_err(|e| describe(&e))?;
    std::fs::write(&path, &content.content).map_err(|e| e.to_string())?;
    Ok(Some(path))
}

/// Saves an attachment where the user picks.
async fn save_as(mail: MainViewModel, attachment: AttachmentViewModel) {
    match save_as_with(&attachment.info, mail.download_attachment(&attachment)).await {
        Ok(None) => {}
        Ok(Some(path)) => mail.show_status(fmt(S::Mail_SavedTo, &[&path.display()])),
        Err(e) => mail.show_error(fmt(S::Mail_AttachmentSaveFailed, &[&e])),
    }
}

/// Saves every attachment into a folder the user picks; a name already there gets a number (C#
/// `OnSaveAllAttachmentsClick`).
async fn save_all(mail: MainViewModel, attachments: Vec<AttachmentViewModel>) {
    let Some(folder) = desktop::pick_folder().await else { return };
    for attachment in &attachments {
        let saved = match mail.download_attachment(attachment).await {
            Ok(content) => write_into(&folder, &attachment.info, &content.content).map(|_| ()).map_err(|e| e.to_string()),
            Err(e) => Err(describe(&e)),
        };
        if let Err(e) = saved {
            return mail.show_error(fmt(S::Mail_AttachmentSaveFailed, &[&e]));
        }
    }
    mail.show_status(fmt(S::Mail_SavedAllTo, &[&attachments.len(), &folder.display()]));
}

/// One of the attachment flows, started from a card.
type Flow = fn(MainViewModel, AttachmentViewModel) -> std::pin::Pin<Box<dyn std::future::Future<Output = ()>>>;

/// The file's icon: a colored tag for Office files and PDFs, else a plain icon (C# `FileIcon`).
#[component]
pub fn FileIcon(name: String, is_item: bool, #[props(default = 24)] size: u32) -> Element {
    let kind = file_kind::kind_of(&name, is_item);
    let class = file_kind::css_class(kind);
    let glyph = match kind {
        FileKind::Image => "image",
        FileKind::Archive => "archive",
        FileKind::Item => "mail",
        _ => "file-text",
    };
    let (w, h) = ((size as f64 * 0.9).round(), (size as f64 * 1.1).round());
    let tag_size = |tag: &str| (size as f64 * if tag.len() > 1 { 0.36 } else { 0.5 }).round();
    rsx! {
        if let Some(tag) = file_kind::tag(kind) {
            span { class: "file-tag {class}", "aria-hidden": "true",
                style: "width:{w}px;height:{h}px;font-size:{tag_size(tag)}px",
                "{tag}" }
        } else {
            span { class: "file-icon {class}", "aria-hidden": "true", Icon { name: glyph, size } }
        }
    }
}

/// The attachments, a line each: icon, name, size and a menu; after several, "Tümünü kaydet" with their total size.
#[component]
pub fn AttachmentList(mail: Shared<MainViewModel>, attachments: Vec<AttachmentViewModel>, summary: String, size: String) -> Element {
    let mut menu = use_signal(|| Option::<(f64, f64, usize)>::None);
    let run = {
        let mail = mail.clone();
        move |what: Flow, a: AttachmentViewModel| {
            spawn(what(mail.0.as_ref().clone(), a));
        }
    };
    let opened = menu().and_then(|(x, y, i)| attachments.get(i).cloned().map(|a| (x, y, a)));
    rsx! {
        div { class: "attachments",
            div { class: "att-cards", role: "list",
                for (i, a) in attachments.iter().enumerate() {
                    div { key: "{a.info.id}", class: "att-card", role: "listitem",
                        oncontextmenu: move |e: MouseEvent| { e.prevent_default(); let p = e.client_coordinates(); menu.set(Some((p.x, p.y, i))); },
                        button { class: "att-open", title: text(S::Mail_ClickToOpen), "aria-label": "{a.accessible_name()}",
                            onclick: { let (run, a) = (run.clone(), a.clone()); move |_| run(|m, a| Box::pin(open(m, a)), a.clone()) },
                            FileIcon { name: a.name().to_owned(), is_item: a.info.is_item_attachment, size: 18 }
                            span { class: "att-name", "{a.name()}" }
                            small { "{a.size_text()}" }
                        }
                        button { class: "att-more", title: text(S::Mail_AttachmentMore), "aria-label": text(S::Mail_AttachmentMore),
                            "aria-haspopup": "menu",
                            onclick: move |e: MouseEvent| { let p = e.client_coordinates(); menu.set(Some((p.x - 180.0, p.y + 12.0, i))); },
                            Icon { name: "chevron-down", size: 12 } }
                    }
                }
                if attachments.len() > 1 {
                    div { class: "att-all", role: "listitem",
                        button { class: "link", title: "{summary}",
                            onclick: { let (m, all) = (mail.clone(), attachments.clone()); move |_| { spawn(save_all(m.0.as_ref().clone(), all.clone())); } },
                            Icon { name: "download", size: 14 } span { {text(S::Mail_SaveAll)} } }
                        small { "{size}" }
                    }
                }
            }
            if let Some((x, y, a)) = opened {
                div { class: "menu-scrim", onclick: move |_| menu.set(None), oncontextmenu: move |e: MouseEvent| { e.prevent_default(); menu.set(None); } }
                div { class: "menu", role: "menu", tabindex: "-1", style: "left:{x.max(4.0)}px;top:{y}px",
                    onmounted: move |e| async move { let _ = e.set_focus(true).await; },
                    onkeydown: move |e: KeyboardEvent| if e.key() == Key::Escape { e.stop_propagation(); menu.set(None); },
                    button { role: "menuitem",
                        onclick: { let (run, a) = (run.clone(), a.clone()); move |_| { menu.set(None); run(|m, a| Box::pin(open(m, a)), a.clone()) } },
                        Icon { name: "app-window", size: 16 } span { {text(S::Mail_AttachmentOpen)} } }
                    button { role: "menuitem",
                        onclick: { let (run, a) = (run.clone(), a.clone()); move |_| { menu.set(None); run(|m, a| Box::pin(save_as(m, a)), a.clone()) } },
                        Icon { name: "save", size: 16 } span { {text(S::Mail_AttachmentSaveAs)} } }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    fn info(name: &str) -> AttachmentInfo {
        AttachmentInfo {
            id: name.into(),
            name: name.into(),
            content_type: None,
            content_id: None,
            size: 3,
            is_inline: false,
            is_item_attachment: false,
        }
    }

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("postaci-app-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn an_opened_attachment_goes_to_a_folder_of_its_own() {
        let root = scratch("open");
        let (a, b) = (open_folder(&root), open_folder(&root));
        assert_ne!(a, b);
        assert!(a.starts_with(root.join("Attachments")));
        let path = write_into(&a, &info("../../rapor.pdf"), b"pdf").unwrap();
        assert_eq!(path, a.join("rapor.pdf"));
        assert_eq!(std::fs::read(&path).unwrap(), b"pdf");
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn saving_into_a_folder_numbers_names_already_taken() {
        let dir = scratch("save");
        std::fs::write(dir.join("Rapor.pdf"), b"old").unwrap();
        let first = write_into(&dir, &info("rapor.pdf"), b"1").unwrap();
        let second = write_into(&dir, &info("rapor.pdf"), b"2").unwrap();
        assert_eq!(first, dir.join("rapor (2).pdf"));
        assert_eq!(second, dir.join("rapor (3).pdf"));
        assert_eq!(std::fs::read(dir.join("Rapor.pdf")).unwrap(), b"old");
        assert_eq!(taken_names(&dir), HashSet::from(["rapor.pdf".into(), "rapor (2).pdf".into(), "rapor (3).pdf".into()]));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn opened_attachments_stay_private_and_go_at_the_next_start() {
        use std::os::unix::fs::PermissionsExt;
        let root = scratch("cache");
        let folder = open_folder(&root);
        write_into(&folder, &info("maas.pdf"), b"pdf").unwrap();
        let mode = std::fs::metadata(root.join("Attachments")).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o700);

        clear_opened(&root);

        assert!(!root.join("Attachments").exists());
        clear_opened(&root); // nothing there: no harm
        std::fs::remove_dir_all(root).unwrap();
    }
}
