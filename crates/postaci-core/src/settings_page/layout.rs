//! The page's sections and their cards, in the order of the Windows `SettingsPage.xaml`, with the Linux cards where
//! the design puts them (Görünüm: Saydam paneller and Pencere başlığı after Renk seti; Takvim: the local agents' access last; Uygulama: Oturum açılışında
//! başlat only with a start-at-login service).

use crate::strings::{text, S};

/// The sections of the list on the left.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Section {
    Mail,
    Calendar,
    AutoReplies,
    Appearance,
    Fonts,
    Application,
    Account,
    About,
}

impl Section {
    pub const ALL: [Section; 8] = [
        Section::Mail,
        Section::Calendar,
        Section::AutoReplies,
        Section::Appearance,
        Section::Fonts,
        Section::Application,
        Section::Account,
        Section::About,
    ];

    /// The title above the section ("Otomatik yanıtlar (ofis dışında)").
    pub fn title(self) -> &'static str {
        text(match self {
            Section::Mail => S::Nav_Mail,
            Section::Calendar => S::Nav_Calendar,
            Section::AutoReplies => S::Settings_AutoReplies,
            Section::Appearance => S::Settings_Appearance,
            Section::Fonts => S::Settings_Fonts,
            Section::Application => S::Settings_Application,
            Section::Account => S::Settings_Account,
            Section::About => S::Settings_About,
        })
    }

    /// The name in the list, and in a search result's path ("Otomatik yanıtlar").
    pub fn list_name(self) -> &'static str {
        match self {
            Section::AutoReplies => text(S::Settings_AutoRepliesShort),
            _ => self.title(),
        }
    }

    /// The list's icon (Lucide).
    pub fn icon(self) -> &'static str {
        match self {
            Section::Mail => "mail",
            Section::Calendar => "calendar-days",
            Section::AutoReplies => "reply",
            Section::Appearance => "palette",
            Section::Fonts => "type",
            Section::Application => "app-window",
            Section::Account => "user",
            Section::About => "info",
        }
    }
}

/// Every card and inner card the page draws or the search opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CardId {
    MarkRead,
    RemoteImages,
    DisarmLinks,
    RefreshInterval,
    Notifications,
    QuietHours,
    QuietRange,
    QuietWeekends,
    QuietInMeetings,
    NotifyHighImportance,
    AttachmentReminder,
    Signature,
    Reminders,
    MeetingHosts,
    Panel,
    Agents,
    AgentCommand,
    SendAutoReplies,
    OnlyDuringRange,
    AutoReplyRange,
    InternalReply,
    ReplyExternal,
    ExternalReply,
    MinimizeToTray,
    MonochromeTrayIcon,
    StartAtLogin,
    Shortcuts,
    Theme,
    ColorSet,
    ColorSetEditor,
    TransparentPanels,
    TitleBar,
    DarkBodies,
    MessageDensity,
    PreviewLines,
    SenderPhotos,
    FolderDensity,
    Language,
    Interface,
    InterfaceFont,
    InterfaceSize,
    InterfaceSample,
    Reading,
    ReadingFont,
    ReadingZoom,
    ReadingOverride,
    ReadingSample,
    Compose,
    ComposeFont,
    ComposeSize,
    ComposeSample,
    Account,
    Password,
    Server,
    About,
    Privacy,
    OpenDiagnostics,
}

/// How a card is laid out (WinUI `SettingsCard`/`SettingsExpander`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CardKind {
    /// Title and description on the left, the control on the right.
    Plain,
    /// Opens to show its inner cards.
    Expander,
    /// The control under the title, across the card.
    Vertical,
    /// The whole card is a button.
    Clickable,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Card {
    pub id: CardId,
    /// None: a card that draws its own title (the account) or has none (an expander's editor).
    pub header: Option<S>,
    /// None: none, or one the page computes (the auto reply status, the password row).
    pub description: Option<S>,
    pub icon: &'static str,
    pub kind: CardKind,
    pub children: Vec<Card>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Entry {
    /// A group heading ("Okuma").
    Group(S),
    Card(Card),
    /// The restart bar that shows after this card when its setting differs from the running app's.
    Restart(CardId),
}

/// The Linux cards that depend on the desktop.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct LinuxCards {
    /// A start-at-login service exists (Aşama 7); without one the card is not shown (C# `CanStartWithWindows`).
    pub start_at_login: bool,
}

fn card(id: CardId, header: S, description: Option<S>, icon: &'static str) -> Card {
    Card { id, header: Some(header), description, icon, kind: CardKind::Plain, children: Vec::new() }
}

fn inner(id: CardId, header: Option<S>, description: Option<S>) -> Card {
    Card { id, header, description, icon: "", kind: CardKind::Plain, children: Vec::new() }
}

fn kind(mut c: Card, kind: CardKind) -> Card {
    c.kind = kind;
    c
}

fn expander(id: CardId, header: S, description: Option<S>, icon: &'static str, children: Vec<Card>) -> Card {
    Card { id, header: Some(header), description, icon, kind: CardKind::Expander, children }
}

/// The section's group headings, cards and restart bars, top to bottom.
pub fn section(s: Section, linux: LinuxCards) -> Vec<Entry> {
    use CardId as C;
    use Entry::{Card as K, Group as G, Restart as R};
    match s {
        Section::Mail => vec![
            G(S::Settings_GroupReading),
            K(card(C::MarkRead, S::Settings_MarkRead, Some(S::Settings_MarkReadHint), "mail-open")),
            K(card(C::RemoteImages, S::Settings_RemoteImages, Some(S::Settings_RemoteImagesHint), "image")),
            K(card(C::DisarmLinks, S::Settings_LinuxDisarmLinks, Some(S::Settings_LinuxDisarmLinksHint), "link")),
            G(S::Settings_GroupNewMail),
            K(card(C::RefreshInterval, S::Settings_RefreshInterval, Some(S::Settings_RefreshIntervalHint), "refresh-cw")),
            K(card(C::Notifications, S::Settings_Notifications, Some(S::Settings_NotificationsHint), "bell")),
            K(expander(
                C::QuietHours,
                S::Settings_QuietHours,
                Some(S::Settings_QuietHoursHint),
                "moon",
                vec![
                    inner(C::QuietRange, Some(S::Settings_QuietRange), Some(S::Settings_QuietRangeHint)),
                    inner(C::QuietWeekends, Some(S::Settings_QuietWeekends), None),
                    inner(C::QuietInMeetings, Some(S::Settings_QuietInMeetings), Some(S::Settings_QuietInMeetingsHint)),
                    inner(C::NotifyHighImportance, Some(S::Settings_NotifyHighImportance), None),
                ],
            )),
            G(S::Settings_GroupWriting),
            K(card(C::AttachmentReminder, S::Settings_AttachmentReminder, Some(S::Settings_AttachmentReminderHint), "paperclip")),
            K(kind(card(C::Signature, S::Settings_Signature, Some(S::Settings_SignatureHint), "pen"), CardKind::Vertical)),
        ],
        Section::Calendar => vec![
            K(card(C::Reminders, S::Settings_Reminders, Some(S::Settings_RemindersHint), "clock")),
            K(kind(card(C::MeetingHosts, S::Settings_MeetingHosts, Some(S::Settings_MeetingHostsHint), "video"), CardKind::Vertical)),
            K(card(C::Panel, S::Settings_LinuxPanel, Some(S::Settings_LinuxPanelHint), "calendar-days")),
            K(expander(C::Agents, S::Settings_LinuxAgents, Some(S::Settings_LinuxAgentsHint), "plug", vec![inner(C::AgentCommand, None, None)])),
        ],
        Section::AutoReplies => vec![
            K(card(C::SendAutoReplies, S::Settings_SendAutoReplies, None, "reply")),
            K(expander(C::OnlyDuringRange, S::Settings_OnlyDuringRange, None, "calendar-days", vec![inner(C::AutoReplyRange, None, None)])),
            G(S::Settings_GroupInternal),
            K(kind(card(C::InternalReply, S::Settings_InternalReply, None, "users"), CardKind::Vertical)),
            G(S::Settings_GroupExternal),
            K(expander(C::ReplyExternal, S::Settings_ReplyExternal, None, "globe", vec![kind(inner(C::ExternalReply, None, None), CardKind::Vertical)])),
        ],
        Section::Appearance => vec![
            G(S::Settings_GroupThemeColors),
            K(card(C::Theme, S::Settings_Theme, None, "contrast")),
            K(expander(C::ColorSet, S::Settings_ColorSet, Some(S::Settings_ColorSetHint), "palette", vec![inner(C::ColorSetEditor, None, None)])),
            K(card(C::TransparentPanels, S::Settings_LinuxTransparentPanels, Some(S::Settings_LinuxTransparentPanelsHint), "layers")),
            K(card(C::TitleBar, S::Settings_LinuxTitleBar, Some(S::Settings_LinuxTitleBarHint), "panel-top")),
            R(C::TitleBar),
            K(card(C::DarkBodies, S::Settings_DarkBodies, Some(S::Settings_DarkBodiesHint), "moon")),
            G(S::Settings_GroupLists),
            K(card(C::MessageDensity, S::Settings_MessageDensity, Some(S::Settings_MessageDensityHint), "rows")),
            K(card(C::PreviewLines, S::Settings_LinuxPreviewLines, Some(S::Settings_LinuxPreviewLinesHint), "list")),
            K(card(C::SenderPhotos, S::Settings_SenderPhotos, Some(S::Settings_SenderPhotosHint), "user")),
            K(card(C::FolderDensity, S::Settings_FolderDensity, Some(S::Settings_FolderDensityHint), "folder")),
            G(S::Settings_GroupLanguage),
            K(card(C::Language, S::Settings_Language, Some(S::Settings_LanguageHint), "languages")),
            R(C::Language),
        ],
        Section::Fonts => vec![
            K(expander(
                C::Interface,
                S::Settings_Interface,
                Some(S::Settings_InterfaceHint),
                "type",
                vec![
                    inner(C::InterfaceFont, Some(S::Settings_Font), None),
                    inner(C::InterfaceSize, Some(S::Settings_Size), None),
                    kind(inner(C::InterfaceSample, None, None), CardKind::Vertical),
                ],
            )),
            R(C::Interface),
            K(expander(
                C::Reading,
                S::Settings_Reading,
                Some(S::Settings_ReadingHint),
                "file-text",
                vec![
                    inner(C::ReadingFont, Some(S::Settings_DefaultFontHeader), None),
                    inner(C::ReadingZoom, Some(S::Settings_Zoom), None),
                    inner(C::ReadingOverride, Some(S::Settings_OverrideFonts), None),
                    kind(inner(C::ReadingSample, None, None), CardKind::Vertical),
                ],
            )),
            K(expander(
                C::Compose,
                S::Settings_Compose,
                Some(S::Settings_ComposeHint),
                "pencil",
                vec![
                    inner(C::ComposeFont, Some(S::Settings_Font), None),
                    inner(C::ComposeSize, Some(S::Settings_Size), None),
                    kind(inner(C::ComposeSample, None, None), CardKind::Vertical),
                ],
            )),
        ],
        Section::Application => {
            let mut entries = vec![
                K(card(C::MinimizeToTray, S::Settings_MinimizeToTray, Some(S::Settings_MinimizeToTrayHint), "tray")),
                K(card(C::MonochromeTrayIcon, S::Settings_MonochromeTrayIcon, Some(S::Settings_MonochromeTrayIconHint), "contrast")),
            ];
            if linux.start_at_login {
                entries.push(K(card(C::StartAtLogin, S::Settings_StartWithWindows, Some(S::Settings_StartWithWindowsHint), "power")));
            }
            entries.push(K(expander(C::Shortcuts, S::Settings_Shortcuts, Some(S::Settings_ShortcutsHint), "keyboard", Vec::new())));
            entries
        }
        Section::Account => vec![
            K(Card { id: C::Account, header: None, description: None, icon: "user", kind: CardKind::Plain, children: Vec::new() }),
            K(card(C::Password, S::Settings_Password, None, "lock")),
            K(card(C::Server, S::Settings_Server, None, "server")),
        ],
        Section::About => vec![
            K(Card { id: C::About, header: None, description: None, icon: "mail", kind: CardKind::Plain, children: Vec::new() }),
            K(card(C::Privacy, S::Settings_Privacy, Some(S::Settings_PrivacyNote), "shield")),
            K(kind(card(C::OpenDiagnostics, S::Settings_OpenDiagnostics, Some(S::Settings_OpenDiagnosticsHint), "file-text"), CardKind::Clickable)),
        ],
    }
}
