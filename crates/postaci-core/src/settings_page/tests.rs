use super::layout::{section, CardId, Entry, LinuxCards, Section};
use super::search::{fold, match_ranges, matches, search};
use super::shortcut_list::shortcuts;
use crate::strings::{text, S};

const LINUX: LinuxCards = LinuxCards { start_at_login: false };
const ACCOUNT: (&str, &str) = ("deniz.kaya@sirket.example", "Kullanıcı adı ve parolayla oturum açıldı.");

#[test]
fn matches_regardless_of_case_and_turkish_letters() {
    for (query, text) in [
        ("görünüm", "GORUNUM"),
        ("gorunum", "Görünüm"),
        ("isik", "Işık"),
        ("İmza", "imza"),
        ("IMZA", "İmza"),
        ("koyu ileti", "Koyu ileti gövdeleri"),
        ("gövde koyu", "Koyu ileti gövdeleri"),
        ("  çağrı  ", "Cagri"),
    ] {
        assert!(matches(query, &[Some(text)]), "{query} / {text}");
    }
}

#[test]
fn a_match_in_the_description_counts() {
    assert!(matches("zemin", &[Some("Renk seti"), Some("Vurgu, takvim durumları ve ileti zemini")]));
}

#[test]
fn every_word_must_appear() {
    assert!(!matches("koyu xyz", &[Some("Koyu ileti gövdeleri")]));
}

#[test]
fn an_empty_query_matches_nothing() {
    assert!(!matches("", &[Some("Tema")]));
    assert!(!matches("   ", &[Some("Tema")]));
}

#[test]
fn missing_texts_are_skipped() {
    assert!(!matches("tema", &[None, None]));
    assert!(matches("tema", &[None, Some("Tema")]));
}

#[test]
fn fold_maps_turkish_letters() {
    assert_eq!(fold("ÇĞIİıÖŞÜ çğıöşü"), "cgiiiosu cgiosu");
}

#[test]
fn the_searched_words_are_marked_in_a_result_even_without_turkish_letters() {
    // Character positions, not bytes: "Yazdır" has a two-byte letter before the end.
    assert_eq!(match_ranges("yazdir", "Yazdır"), vec![(0, 6)]);
    assert_eq!(match_ranges("gövde koyu", "Koyu ileti gövdeleri"), vec![(0, 4), (11, 5)]);
    // Overlaps are joined.
    assert_eq!(match_ranges("ile let", "Koyu ileti"), vec![(5, 4)]);
    assert_eq!(match_ranges("x", ""), vec![]);
}

fn headers(s: Section) -> Vec<String> {
    let mut out = Vec::new();
    for entry in section(s, LINUX) {
        match entry {
            Entry::Group(title) => out.push(format!("# {}", text(title))),
            Entry::Card(card) => {
                out.push(card.header.map_or(format!("[{:?}]", card.id), |h| text(h).to_owned()));
                for child in card.children {
                    out.push(format!("  {}", child.header.map_or(format!("[{:?}]", child.id), |h| text(h).to_owned())));
                }
            }
            Entry::Restart(id) => out.push(format!("! {id:?}")),
        }
    }
    out
}

#[test]
fn every_card_of_the_xaml_is_in_its_section() {
    let t = |s: S| text(s).to_owned();
    let g = |s: S| format!("# {}", text(s));
    let c = |s: S| format!("  {}", text(s));
    assert_eq!(
        headers(Section::Mail),
        vec![
            g(S::Settings_GroupReading),
            t(S::Settings_MarkRead),
            t(S::Settings_RemoteImages),
            t(S::Settings_LinuxDisarmLinks),
            g(S::Settings_GroupNewMail),
            t(S::Settings_RefreshInterval),
            t(S::Settings_Notifications),
            t(S::Settings_QuietHours),
            c(S::Settings_QuietRange),
            c(S::Settings_QuietWeekends),
            c(S::Settings_QuietInMeetings),
            c(S::Settings_NotifyHighImportance),
            g(S::Settings_GroupWriting),
            t(S::Settings_AttachmentReminder),
            t(S::Settings_Signature),
        ]
    );
    assert_eq!(headers(Section::Calendar), vec![t(S::Settings_Reminders), t(S::Settings_MeetingHosts), t(S::Settings_LinuxPanel), t(S::Settings_LinuxAgents), "  [AgentCommand]".into()]);
    assert_eq!(
        headers(Section::AutoReplies),
        vec![
            t(S::Settings_SendAutoReplies),
            t(S::Settings_OnlyDuringRange),
            "  [AutoReplyRange]".into(),
            g(S::Settings_GroupInternal),
            t(S::Settings_InternalReply),
            g(S::Settings_GroupExternal),
            t(S::Settings_ReplyExternal),
            "  [ExternalReply]".into(),
        ]
    );
    assert_eq!(
        headers(Section::Appearance),
        vec![
            g(S::Settings_GroupThemeColors),
            t(S::Settings_Theme),
            t(S::Settings_ColorSet),
            "  [ColorSetEditor]".into(),
            t(S::Settings_LinuxTransparentPanels),
            t(S::Settings_LinuxTitleBar),
            "! TitleBar".into(),
            t(S::Settings_DarkBodies),
            g(S::Settings_GroupLists),
            t(S::Settings_MessageDensity),
            t(S::Settings_LinuxPreviewLines),
            t(S::Settings_SenderPhotos),
            t(S::Settings_FolderDensity),
            g(S::Settings_GroupLanguage),
            t(S::Settings_Language),
            "! Language".into(),
        ]
    );
    assert_eq!(
        headers(Section::Fonts),
        vec![
            t(S::Settings_Interface),
            c(S::Settings_Font),
            c(S::Settings_Size),
            "  [InterfaceSample]".into(),
            "! Interface".into(),
            t(S::Settings_Reading),
            c(S::Settings_DefaultFontHeader),
            c(S::Settings_Zoom),
            c(S::Settings_OverrideFonts),
            "  [ReadingSample]".into(),
            t(S::Settings_Compose),
            c(S::Settings_Font),
            c(S::Settings_Size),
            "  [ComposeSample]".into(),
        ]
    );
    assert_eq!(
        headers(Section::Application),
        vec![t(S::Settings_MinimizeToTray), t(S::Settings_MonochromeTrayIcon), t(S::Settings_Shortcuts)]
    );
    assert_eq!(headers(Section::Account), vec!["[Account]".to_owned(), t(S::Settings_Password), t(S::Settings_Server)]);
    assert_eq!(headers(Section::About), vec!["[About]".to_owned(), t(S::Settings_Privacy), t(S::Settings_OpenDiagnostics)]);
}

#[test]
fn start_at_login_is_hidden_without_a_service() {
    let with = |start_at_login| {
        section(Section::Application, LinuxCards { start_at_login })
            .into_iter()
            .any(|e| matches!(e, Entry::Card(c) if c.id == CardId::StartAtLogin))
    };
    assert!(!with(false));
    assert!(with(true));
    assert!(search("oturum açılışında", LINUX, ACCOUNT).is_empty());
    assert_eq!(search("oturum açılışında", LinuxCards { start_at_login: true }, ACCOUNT)[0].card, CardId::StartAtLogin);
}

#[test]
fn sections_are_in_the_windows_order_with_their_names() {
    assert_eq!(Section::ALL.len(), 8);
    assert_eq!(Section::ALL[2], Section::AutoReplies);
    assert_eq!(Section::AutoReplies.title(), text(S::Settings_AutoReplies));
    assert_eq!(Section::AutoReplies.list_name(), text(S::Settings_AutoRepliesShort));
    assert_eq!(Section::Mail.list_name(), "Posta");
}

#[test]
fn results_say_where_the_setting_is() {
    let quiet = search("sessiz saatler", LINUX, ACCOUNT);
    assert_eq!(quiet[0].card, CardId::QuietHours);
    assert_eq!(quiet[0].path, "Posta › Yeni posta");
    assert_eq!(quiet[0].section, Section::Mail);
    let weekends = search("hafta sonu", LINUX, ACCOUNT);
    assert_eq!(weekends[0].card, CardId::QuietWeekends);
    assert_eq!(weekends[0].parent, Some(CardId::QuietHours));
    assert_eq!(weekends[0].path, "Posta › Sessiz saatler");
    // A card outside any group: the section alone.
    assert_eq!(search("anımsatıcı", LINUX, ACCOUNT)[0].path, "Takvim");
}

#[test]
fn the_account_card_is_found_by_its_address_and_description() {
    // Each word anywhere in the address.
    let found = search("kaya deniz", LINUX, ACCOUNT);
    assert_eq!(found[0].card, CardId::Account);
    assert_eq!(found[0].header, ACCOUNT.0);
    assert_eq!(search("parolayla oturum", LINUX, ACCOUNT)[0].card, CardId::Account);
}

#[test]
fn a_shortcut_is_found_by_its_keys_and_action() {
    for query in ["ctrl+p", "yazdir"] {
        let found = search(query, LINUX, ACCOUNT);
        let print = found.iter().find(|r| r.header == text(S::Shortcuts_Print)).unwrap_or_else(|| panic!("{query}"));
        assert_eq!(print.card, CardId::Shortcuts);
        assert_eq!(print.keys, vec!["Ctrl", "P"]);
        assert_eq!(print.path, format!("{} › {}", text(S::Settings_Application), text(S::Settings_Shortcuts)));
        assert!(print.shortcut.is_some());
    }
}

#[test]
fn no_more_than_twelve_results() {
    assert_eq!(search("a", LINUX, ACCOUNT).len(), 12);
}

#[test]
fn the_shortcut_list_is_the_windows_one_and_the_palette() {
    let groups = shortcuts();
    let titles: Vec<&str> = groups.iter().map(|g| text(g.title)).collect();
    assert_eq!(titles, [text(S::Shortcuts_GroupNavigation), text(S::Nav_Mail), text(S::Shortcuts_GroupCompose), text(S::Nav_Calendar), text(S::Nav_Settings)]);
    assert_eq!(groups.iter().map(|g| g.items.len()).collect::<Vec<_>>(), [7, 15, 1, 1, 1]);
    let delete = &groups[1].items[4];
    assert_eq!(delete.action, S::Common_Delete);
    assert_eq!(delete.alternatives, vec![vec!["Ctrl", "D"], vec!["Delete"]]);
    let conversation = &groups[1].items[11];
    assert_eq!(conversation.separator, Some("/"));
    assert_eq!(groups[0].items[0].separator, None);
}

#[test]
fn the_agents_card_is_found_and_the_privacy_note_does_not_contradict_it() {
    use crate::strings::{text_in, Lang};
    let found = search("panelde", LINUX, ACCOUNT);
    assert!(found.iter().any(|f| f.card == CardId::Panel && f.path == "Takvim"));
    let found = search("ajan", LINUX, ACCOUNT);
    assert_eq!((found[0].card, found[0].path.as_str()), (CardId::Agents, "Takvim"));
    for lang in [Lang::Tr, Lang::En] {
        let note = text_in(S::Settings_PrivacyNote, lang);
        assert!(note.contains(if lang == Lang::Tr { "ajanlar" } else { "agents" }), "{note}");
    }
}
