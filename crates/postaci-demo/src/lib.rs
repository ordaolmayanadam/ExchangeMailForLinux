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

/// The demo account's signature (its owner and title), for the demo's preferences when none is set.
pub fn signature_html(lang: postaci_core::strings::Lang) -> String {
    match lang {
        postaci_core::strings::Lang::Tr => "<p>Saygılarımla,<br>Deniz Kaya<br>Lojistik Planlama Uzmanı · Kuzey Lojistik</p>".into(),
        _ => "<p>Best regards,<br>Alex Morgan<br>Logistics Planner · Harbor Logistics</p>".into(),
    }
}

#[cfg(test)]
mod calendar_tests;

#[cfg(test)]
mod contacts_tests;

#[cfg(test)]
mod reminders_tests;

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
    use postaci_core::compose::recipients::RecipientMark;
    use postaci_core::compose::view_model::{ComposeEvent, ComposeTarget, ComposeViewModel};
    use postaci_core::message_html::encode;
    use postaci_ews::model::ItemId;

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

    fn session(demo: &DemoTransport) -> Arc<MailSession> {
        let account = AccountSettings { email: demo.mailbox().me.address.clone(), ews_url: EWS_URL.into(), ..AccountSettings::default() };
        Arc::new(MailSession::new(demo.client(), account, UserPreferences::default(), Clock::system()))
    }

    fn turkish() -> DemoTransport {
        DemoTransport::new(DemoMailbox::new(Lang::Tr, Local::now()))
    }

    #[tokio::test]
    async fn a_sent_new_message_lands_in_sent_items() {
        let demo = turkish();
        let compose = ComposeViewModel::new(session(&demo), ComposeTarget::New);
        compose.set_to(&demo.mailbox().people[1].address);
        compose.set_subject("Haftalık plan");
        compose.send().await;

        assert_eq!(compose.state().read(|s| s.error_message.clone()), None);
        let folders: Vec<String> =
            demo.mailbox().messages.iter().filter(|m| m.subject == "Haftalık plan").map(|m| m.folder_id.clone()).collect();
        assert_eq!(folders, ["sentitems"]);
    }

    #[tokio::test]
    async fn a_reply_draft_quotes_the_original() {
        let demo = turkish();
        let session = session(&demo);
        let id = demo.mailbox().messages.iter().find(|m| m.folder_id == "inbox").unwrap().id.clone();
        let original = demo.client().get_item(&ItemId::new(id, None)).await.unwrap();
        let compose = ComposeViewModel::new(session, ComposeTarget::Reply(original.clone()));
        let mut events = compose.events();

        compose.prepare().await;

        let Ok(ComposeEvent::BodyReplaced(html)) = events.try_recv() else { panic!("the quoted original comes to the editor") };
        assert!(html.contains(&encode(&original.subject)), "{html}");
        assert_eq!(compose.state().read(|s| s.error_message.clone()), None);
        let mailbox = demo.mailbox();
        let draft = mailbox.messages.iter().find(|m| m.folder_id == "drafts" && m.conversation_id == mailbox.messages.iter().find(|o| o.id == original.item_id.id).unwrap().conversation_id);
        assert!(draft.is_some(), "the reply stays in the original's conversation");
    }

    #[tokio::test]
    async fn a_saved_draft_keeps_its_changed_fields() {
        let demo = turkish();
        let before = demo.mailbox().messages.len();
        let compose = ComposeViewModel::new(session(&demo), ComposeTarget::New);
        compose.set_subject("İlk konu");
        assert!(compose.save_draft().await);
        compose.set_subject("Yeni konu");
        compose.set_high_importance(true);
        assert!(compose.save_draft().await);

        let mailbox = demo.mailbox();
        let drafts: Vec<(&str, &str)> =
            mailbox.messages[before..].iter().filter(|m| m.folder_id == "drafts").map(|m| (m.subject.as_str(), m.importance.as_str())).collect();
        assert_eq!(drafts, [("Yeni konu", "High")]);
    }

    #[tokio::test]
    async fn the_demo_warns_about_an_automatic_reply() {
        let demo = turkish();
        let (person, other) = {
            let mailbox = demo.mailbox();
            assert_eq!(mailbox.auto_replies.len(), 1);
            let person = mailbox.auto_replies[0].0.address.clone();
            (person.clone(), mailbox.people.iter().find(|p| p.address != person && p.address != mailbox.me.address).unwrap().address.clone())
        };
        let compose = ComposeViewModel::new(session(&demo), ComposeTarget::New);
        compose.set_to(&format!("{person}; {other}; dis@baska.example"));
        compose.refresh_mail_tips().await;

        let s = compose.state().snapshot();
        assert_eq!(s.mail_tips.len(), 2, "{:?}", s.mail_tips); // the automatic reply and the outside address
        assert_eq!(s.recipient_marks.get(&person.to_lowercase()), Some(&RecipientMark::Warning));
        assert_eq!(s.recipient_marks.get("dis@baska.example"), Some(&RecipientMark::External));
        assert_eq!(s.recipient_marks.get(&other.to_lowercase()).copied().unwrap_or_default(), RecipientMark::None);
    }

    #[test]
    fn the_demo_signature_speaks_the_mailbox_language() {
        assert!(signature_html(Lang::Tr).contains("Deniz Kaya"));
        assert!(signature_html(Lang::En).contains("Alex Morgan"));
    }
}
