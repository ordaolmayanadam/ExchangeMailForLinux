//! The demo mailbox (C# `ExchangeMail.Demo`): a made-up logistics company's mail, answered in memory by a transport
//! that speaks EWS, so the app runs without a server (`--demo`) for screenshots and trying things out. Nothing leaves
//! the process; names and addresses are invented and use the reserved `.example` domain.

pub mod login;
pub mod mailbox;
pub mod photo;
pub mod text;
pub mod transport;

pub use login::DemoLogin;
pub use mailbox::DemoMailbox;
pub use transport::{DemoOptions, DemoTransport, EWS_URL};

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Local;
    use postaci_core::clock::Clock;
    use postaci_core::mail::main::MainViewModel;
    use postaci_core::preferences::UserPreferences;
    use postaci_core::session::MailSession;
    use postaci_core::settings::AccountSettings;
    use postaci_core::strings::Lang;
    use std::sync::Arc;
    use std::time::Duration;

    #[tokio::test]
    async fn demo_mailbox_works_through_main_view_model() {
        let demo = DemoTransport::new(DemoMailbox::new(Lang::Tr, Local::now()));
        let account = AccountSettings { email: demo.mailbox().me.address.clone(), ews_url: EWS_URL.into(), ..AccountSettings::default() };
        let session = Arc::new(MailSession::new(demo.client(), account, UserPreferences::default(), Clock::system()));
        let page = MainViewModel::new(session);
        page.initialize().await;
        let mut changes = page.state().subscribe();
        let loaded = async {
            while !page.state().read(|s| !s.messages.is_empty() && !s.is_loading_list) {
                changes.changed().await.unwrap();
            }
        };
        tokio::time::timeout(Duration::from_secs(10), loaded).await.expect("the inbox loads");
        page.state().read(|s| {
            assert_eq!(s.selected().map(|f| f.display_name()).as_deref(), Some("Gelen Kutusu"));
            assert!(s.messages.len() >= 5, "{}", s.messages.len());
            assert!(s.folders.iter().any(|f| f.unread_count > 0));
            assert_eq!(s.error_message, None);
        });
    }
}
