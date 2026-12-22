//! The desktop's services: links open in the default browser and files in their default app (the OpenURI portal,
//! else `xdg-open`); files are saved and folders picked with the desktop's own dialog (the file chooser portal).

#[cfg(target_os = "linux")]
pub mod appimage;
#[cfg(target_os = "linux")]
pub mod autostart;
#[cfg(target_os = "linux")]
pub mod badge;
#[cfg(target_os = "linux")]
pub mod calendar_dbus;
#[cfg(target_os = "linux")]
pub mod instance;
#[cfg(target_os = "linux")]
pub mod notify_dbus;
pub mod package;

/// The session bus, connected once for the app (the badge); none without one.
#[cfg(target_os = "linux")]
pub async fn session_bus() -> Option<&'static zbus::Connection> {
    static BUS: tokio::sync::OnceCell<Option<zbus::Connection>> = tokio::sync::OnceCell::const_new();
    BUS.get_or_init(|| async { zbus::Connection::session().await.ok() }).await.as_ref()
}

use std::path::{Path, PathBuf};

/// Opens a link (http, https, mailto) in the app the desktop uses for it.
pub async fn open_uri(uri: &str) -> bool {
    #[cfg(target_os = "linux")]
    if let Ok(url) = url::Url::parse(uri)
        && ashpd::desktop::open_uri::OpenFileRequest::default().send_uri(&url).await.is_ok()
    {
        return true;
    }
    xdg_open(uri).await
}

/// Opens a file (a saved or opened attachment) in its default app.
pub async fn open_file(path: &Path) -> bool {
    #[cfg(target_os = "linux")]
    if let Ok(file) = std::fs::File::open(path)
        && ashpd::desktop::open_uri::OpenFileRequest::default().send_file(&file).await.is_ok()
    {
        return true;
    }
    xdg_open(&path.to_string_lossy()).await
}

async fn xdg_open(target: &str) -> bool {
    tokio::process::Command::new("xdg-open").arg(target).status().await.is_ok_and(|s| s.success())
}

/// Where to save a file, suggesting `suggested`; none when the user cancels.
pub async fn save_file_dialog(suggested: &str) -> Option<PathBuf> {
    rfd::AsyncFileDialog::new().set_file_name(suggested).save_file().await.map(|f| f.path().to_path_buf())
}

/// A folder to save several files into; none when the user cancels.
pub async fn pick_folder() -> Option<PathBuf> {
    rfd::AsyncFileDialog::new().pick_folder().await.map(|f| f.path().to_path_buf())
}
