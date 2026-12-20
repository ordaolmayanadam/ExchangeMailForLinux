//! The installed font families, for the font lists in Settings: fontconfig's `fc-list : family`, read off the event
//! loop (its first run can take seconds); none when fontconfig is missing or fails.

pub async fn installed() -> Vec<String> {
    tokio::task::spawn_blocking(postaci_core::settings_view::fonts::installed).await.unwrap_or_default()
}
