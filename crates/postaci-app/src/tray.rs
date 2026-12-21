//! The tray icon (C# `TrayIcon`, `MainWindow.BuildTrayMenu`/`UpdateTray`), as a StatusNotifierItem (`ksni`): the
//! app's colored icon with an unread mark, or a symbolic envelope in the panel's color; the unread count in
//! its tooltip; a click shows the window; its menu opens the window, writes, checks for mail, or quits.

use postaci_core::app_info;
use postaci_core::strings::{fmt, text, S};

/// What the tray shows.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TrayModel {
    pub signed_in: bool,
    pub unread: u32,
    pub monochrome: bool,
    pub demo: bool,
}

/// What the tray asks of the app.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayCommand {
    Show,
    NewMail,
    CheckMail,
    Exit,
}

#[derive(Debug, Clone, PartialEq)]
pub enum TrayEntry {
    Item { label: String, command: TrayCommand, enabled: bool },
    Separator,
}

/// The icon: the app's own pictures (size and ARGB32 data), or an icon theme's name.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TrayIcon {
    Pixmaps(&'static [(i32, &'static [u8])]),
    Name(&'static str),
}

/// The app's icon, from the Windows version's (`tools/tray-icons.py`).
const COLORED: &[(i32, &[u8])] = &[
    (16, include_bytes!("../assets/tray/postaci-16.argb")),
    (24, include_bytes!("../assets/tray/postaci-24.argb")),
    (32, include_bytes!("../assets/tray/postaci-32.argb")),
    (48, include_bytes!("../assets/tray/postaci-48.argb")),
    (64, include_bytes!("../assets/tray/postaci-64.argb")),
];
const COLORED_UNREAD: &[(i32, &[u8])] = &[
    (16, include_bytes!("../assets/tray/postaci-unread-16.argb")),
    (24, include_bytes!("../assets/tray/postaci-unread-24.argb")),
    (32, include_bytes!("../assets/tray/postaci-unread-32.argb")),
    (48, include_bytes!("../assets/tray/postaci-unread-48.argb")),
    (64, include_bytes!("../assets/tray/postaci-unread-64.argb")),
];
/// The monochrome envelope as symbolic icons, which the panel draws in its own color: by the style KDE replaces, by
/// the `-symbolic` name GNOME. Drawn to the desktop's tray standard by `tools/tray-symbolic.py`: the name, then the
/// drawing at 22 px and at 16 px.
const SYMBOLIC: [(&str, &str, &str); 2] = [
    (
        "postacitray-symbolic",
        include_str!("../assets/tray/22/postacitray-symbolic.svg"),
        include_str!("../assets/tray/16/postacitray-symbolic.svg"),
    ),
    (
        "postacitray-unread-symbolic",
        include_str!("../assets/tray/22/postacitray-unread-symbolic.svg"),
        include_str!("../assets/tray/16/postacitray-unread-symbolic.svg"),
    ),
];

/// Puts the symbolic icons in an icon folder under `cache` for the tray to find (its `IconThemePath`); that folder.
/// They go in hicolor's folders for their size and for twice it (a panel at 2x looks in those first), the 22 px
/// drawing also in the scalable one, for a panel of another size.
pub fn put_symbolic_icons(cache: &std::path::Path) -> std::io::Result<std::path::PathBuf> {
    let theme = cache.join("icons");
    for (name, at22, at16) in SYMBOLIC {
        for (folder, svg) in [("22x22", at22), ("22x22@2", at22), ("scalable", at22), ("16x16", at16), ("16x16@2", at16)] {
            let folder = theme.join("hicolor").join(folder).join("status");
            std::fs::create_dir_all(&folder)?;
            let file = folder.join(format!("{name}.svg"));
            if std::fs::read_to_string(&file).ok().as_deref() != Some(svg) {
                std::fs::write(&file, svg)?;
            }
        }
    }
    Ok(theme)
}

impl TrayModel {
    pub fn menu(&self) -> Vec<TrayEntry> {
        let item = |label: String, command, enabled| TrayEntry::Item { label, command, enabled };
        vec![
            item(fmt(S::Tray_Open, &[&app_info::NAME]), TrayCommand::Show, true),
            // Signed out they are there, greyed out.
            item(text(S::Mail_New).to_owned(), TrayCommand::NewMail, self.signed_in),
            item(text(S::Tray_CheckMail).to_owned(), TrayCommand::CheckMail, self.signed_in),
            TrayEntry::Separator,
            item(text(S::Tray_Exit).to_owned(), TrayCommand::Exit, true),
        ]
    }

    pub fn tooltip(&self) -> String {
        let tooltip = match self.unread {
            0 => app_info::NAME.to_owned(),
            1 => fmt(S::Tray_UnreadTooltip_One, &[&app_info::NAME, &1]),
            n => fmt(S::Tray_UnreadTooltip, &[&app_info::NAME, &n]),
        };
        if self.demo { format!("{tooltip} {}", text(S::Notification_LinuxDemo)) } else { tooltip }
    }

    pub fn icon(&self) -> TrayIcon {
        match (self.monochrome, self.unread > 0) {
            (false, false) => TrayIcon::Pixmaps(COLORED),
            (false, true) => TrayIcon::Pixmaps(COLORED_UNREAD),
            (true, false) => TrayIcon::Name(SYMBOLIC[0].0),
            (true, true) => TrayIcon::Name(SYMBOLIC[1].0),
        }
    }
}

/// A command and the desktop's activation token for the click that sent it.
pub type TrayClick = (TrayCommand, Option<String>);

#[cfg(target_os = "linux")]
mod sni {
    use super::*;
    use tokio::sync::broadcast;

    pub struct PostaciTray {
        pub model: TrayModel,
        pub clicks: broadcast::Sender<TrayClick>,
        /// The folder of the symbolic icons (empty: none could be put there).
        pub theme_path: String,
    }

    impl PostaciTray {
        fn send(&self, command: TrayCommand) {
            let _ = self.clicks.send((command, ksni::current_xdg_activation_token()));
        }
    }

    impl ksni::Tray for PostaciTray {
        fn id(&self) -> String {
            if self.model.demo { "postaci-demo".into() } else { "postaci".into() }
        }

        fn title(&self) -> String {
            app_info::NAME.into()
        }

        fn icon_theme_path(&self) -> String {
            self.theme_path.clone()
        }

        fn icon_name(&self) -> String {
            match self.model.icon() {
                TrayIcon::Name(name) => name.into(),
                TrayIcon::Pixmaps(_) => String::new(),
            }
        }

        fn icon_pixmap(&self) -> Vec<ksni::Icon> {
            match self.model.icon() {
                TrayIcon::Pixmaps(sizes) => sizes.iter().map(|(size, data)| ksni::Icon { width: *size, height: *size, data: data.to_vec() }).collect(),
                TrayIcon::Name(_) => Vec::new(),
            }
        }

        fn tool_tip(&self) -> ksni::ToolTip {
            ksni::ToolTip { title: self.model.tooltip(), ..ksni::ToolTip::default() }
        }

        fn activate(&mut self, _x: i32, _y: i32) {
            self.send(TrayCommand::Show);
        }

        fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
            self.model
                .menu()
                .into_iter()
                .map(|entry| match entry {
                    TrayEntry::Item { label, command, enabled } => {
                        // An underscore would mark an access key.
                        let label = label.replace('_', "__");
                        ksni::menu::StandardItem { label, enabled, activate: Box::new(move |tray: &mut Self| tray.send(command)), ..Default::default() }.into()
                    }
                    TrayEntry::Separator => ksni::MenuItem::Separator,
                })
                .collect()
        }

        /// The panel went away (plasmashell restarting): the icon comes back with it.
        fn watcher_offline(&self, _reason: ksni::OfflineReason) -> bool {
            true
        }
    }
}

#[cfg(target_os = "linux")]
static TRAY: std::sync::OnceLock<ksni::Handle<sni::PostaciTray>> = std::sync::OnceLock::new();
static CLICKS: std::sync::OnceLock<tokio::sync::broadcast::Sender<TrayClick>> = std::sync::OnceLock::new();

fn clicks() -> &'static tokio::sync::broadcast::Sender<TrayClick> {
    CLICKS.get_or_init(|| tokio::sync::broadcast::channel(16).0)
}

/// What the tray's clicks ask, from now on.
pub fn subscribe() -> tokio::sync::broadcast::Receiver<TrayClick> {
    clicks().subscribe()
}

/// Puts the icon in the tray, showing what the app said so far; false when the desktop has none (or refused it).
pub async fn start(monochrome: bool, demo: bool) -> bool {
    let model = remember(|m| {
        m.monochrome = monochrome;
        m.demo = demo;
    });
    #[cfg(target_os = "linux")]
    {
        use ksni::TrayMethods;
        let theme_path = match put_symbolic_icons(&postaci_core::paths::cache_dir()) {
            Ok(path) => path.to_string_lossy().into_owned(),
            Err(e) => {
                postaci_core::diagnostics::log("Tray icons not written", &format!("{:?}", e.kind()));
                String::new()
            }
        };
        match (sni::PostaciTray { model, clicks: clicks().clone(), theme_path }).spawn().await {
            Ok(handle) => {
                let _ = TRAY.set(handle);
                // What changed while the icon was being put up.
                update(|_| {}).await;
                return true;
            }
            Err(e) => postaci_core::diagnostics::log("Tray unavailable", tray_error(&e)),
        }
    }
    #[cfg(not(target_os = "linux"))]
    let _ = model;
    false
}

#[cfg(target_os = "linux")]
fn tray_error(e: &ksni::Error) -> &'static str {
    match e {
        ksni::Error::Dbus(_) => "no session bus",
        ksni::Error::Watcher(_) => "no StatusNotifierWatcher",
        ksni::Error::WontShow => "no StatusNotifierHost",
        _ => "other",
    }
}

/// The icon is in the tray.
pub fn is_shown() -> bool {
    #[cfg(target_os = "linux")]
    return TRAY.get().is_some_and(|h| !h.is_closed());
    #[cfg(not(target_os = "linux"))]
    false
}

/// What the tray shows now, kept also before the icon is up (and while there is none).
static LATEST: std::sync::Mutex<TrayModel> = std::sync::Mutex::new(TrayModel { signed_in: false, unread: 0, monochrome: false, demo: false });

/// Applies `change` to what the tray shows; the model after it.
fn remember(change: impl FnOnce(&mut TrayModel)) -> TrayModel {
    let mut latest = LATEST.lock().unwrap_or_else(|e| e.into_inner());
    change(&mut latest);
    latest.clone()
}

/// Changes what the tray shows.
pub async fn update(change: impl FnOnce(&mut TrayModel) + Send) {
    let model = remember(change);
    #[cfg(target_os = "linux")]
    if let Some(handle) = TRAY.get() {
        handle.update(move |tray| tray.model = model).await;
    }
    #[cfg(not(target_os = "linux"))]
    let _ = model;
}

/// Takes the icon away (quitting, or before a restart: the new start puts its own).
pub async fn remove() {
    #[cfg(target_os = "linux")]
    if let Some(handle) = TRAY.get() {
        handle.shutdown().await;
    }
}

/// Whether the desktop shows tray icons (a StatusNotifierHost is registered), asked before the window opens: a start
/// for the tray keeps the window hidden only then.
pub fn host_available() -> bool {
    #[cfg(target_os = "linux")]
    {
        let asked = std::thread::spawn(|| {
            let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().ok()?;
            runtime.block_on(async {
                let ask = async {
                    let bus = zbus::Connection::session().await?;
                    let watcher = zbus::Proxy::new(&bus, "org.kde.StatusNotifierWatcher", "/StatusNotifierWatcher", "org.kde.StatusNotifierWatcher").await?;
                    watcher.get_property::<bool>("IsStatusNotifierHostRegistered").await
                };
                tokio::time::timeout(std::time::Duration::from_secs(2), ask).await.ok()?.ok()
            })
        });
        asked.join().ok().flatten().unwrap_or(false)
    }
    #[cfg(not(target_os = "linux"))]
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Label and whether it can be chosen; None for the separator.
    fn entries(m: &TrayModel) -> Vec<Option<(String, bool)>> {
        m.menu().into_iter().map(|e| match e { TrayEntry::Item { label, enabled, .. } => Some((label, enabled)), TrayEntry::Separator => None }).collect()
    }

    #[test]
    fn the_menu_offers_mail_only_when_signed_in() {
        let open = fmt(S::Tray_Open, &[&app_info::NAME]);
        let menu = |signed_in: bool| {
            vec![
                Some((open.clone(), true)),
                Some((text(S::Mail_New).to_owned(), signed_in)),
                Some((text(S::Tray_CheckMail).to_owned(), signed_in)),
                None,
                Some((text(S::Tray_Exit).to_owned(), true)),
            ]
        };
        // Signed out, the mail items are there but cannot be chosen (C# `Enabled: shell is not null`).
        assert_eq!(entries(&TrayModel::default()), menu(false));
        let signed_in = TrayModel { signed_in: true, ..TrayModel::default() };
        assert_eq!(entries(&signed_in), menu(true));
        let commands: Vec<TrayCommand> = signed_in.menu().into_iter().filter_map(|e| match e { TrayEntry::Item { command, .. } => Some(command), _ => None }).collect();
        assert_eq!(commands, [TrayCommand::Show, TrayCommand::NewMail, TrayCommand::CheckMail, TrayCommand::Exit]);
    }

    #[test]
    fn what_changes_before_the_icon_is_up_is_kept() {
        // The signed-in session can say so before the tray has taken the icon.
        let m = remember(|m| {
            m.signed_in = true;
            m.unread = 3;
        });
        assert!(m.signed_in && m.unread == 3);
        let m = remember(|m| m.monochrome = true);
        assert!(m.signed_in && m.unread == 3 && m.monochrome);
    }

    /// Each drawing of each symbolic icon: its name, its size and the SVG.
    fn drawings() -> Vec<(&'static str, u32, &'static str)> {
        SYMBOLIC.iter().flat_map(|(name, at22, at16)| [(*name, 22, *at22), (*name, 16, *at16)]).collect()
    }

    #[test]
    fn the_symbolic_icons_take_the_panels_color() {
        for (name, size, svg) in drawings() {
            assert!(name.ends_with("-symbolic"), "GNOME recolors by the name");
            assert!(svg.contains(&format!(r#"viewBox="0 0 {size} {size}""#)), "drawn at {size} px: {name}");
            assert!(svg.contains(r#"<style id="current-color-scheme" type="text/css">.ColorScheme-Text { color:"#), "KDE recolors by the style: {name}");
            assert!(!svg.contains("stroke"), "GTK paints a symbolic icon's shapes filled: {name}");
            assert!(!svg.contains("clip") && !svg.contains("mask"), "Qt's SVG renderer drew a clip path's shape as a black square: {name}");
            // Every color is in the style, and every shape takes its class's.
            let style = &svg[svg.find("<style").unwrap()..svg.find("</style>").unwrap()];
            assert_eq!(svg.matches('#').count(), style.matches('#').count(), "{name} at {size}");
            assert_eq!(svg.matches("fill=\"").count(), svg.matches("fill=\"currentColor\"").count(), "{name}");
            assert_eq!(svg.matches("class=\"ColorScheme-").count(), svg.matches("fill=\"currentColor\"").count(), "{name}");
        }
    }

    #[test]
    fn the_unread_dot_sits_at_the_bottom_right_as_in_the_other_apps_tray_icons() {
        // The desktop's tray standard: a filled dot at (17.5, 17.5) r=3 at 22 px, (12.75, 12.75) r=2.5 at 16 px.
        let (_, at22, at16) = SYMBOLIC[1];
        assert!(at22.contains(r#"<circle class="ColorScheme-Highlight" cx="17.5" cy="17.5" r="3" fill="currentColor"/>"#), "{at22}");
        assert!(at16.contains(r#"<circle class="ColorScheme-Highlight" cx="12.75" cy="12.75" r="2.5" fill="currentColor"/>"#), "{at16}");
        let (_, plain22, plain16) = SYMBOLIC[0];
        assert!(!plain22.contains("circle") && !plain16.contains("circle"));
    }

    #[test]
    fn no_shortening_of_a_tray_icons_name_finds_the_app_icon() {
        // KDE's icon loader, not finding a name in a theme, tries it shorter by dashes ("a-b-symbolic", "a-b", "a")
        // before the tray's own folder: a name that shortens to the app's icon showed the colored app icon.
        for (name, _, _) in SYMBOLIC {
            let mut shorter = name;
            while let Some((head, _)) = shorter.rsplit_once('-') {
                assert_ne!(head, crate::window::APP_ID, "{name}");
                shorter = head;
            }
            assert_ne!(shorter, crate::window::APP_ID, "{name}");
        }
    }

    #[test]
    fn the_symbolic_icons_are_put_where_the_tray_looks() {
        let cache = std::env::temp_dir().join(format!("postaci-tray-icons-{}", std::process::id()));
        for _ in 0..2 {
            let theme = put_symbolic_icons(&cache).unwrap();
            // KDE takes the folder's parent as the app's name only when the folder is called "icons".
            assert_eq!(theme, cache.join("icons"));
            // In hicolor's folders for the size and for twice it (a scaled panel), the 22 px one also for any size.
            for (name, at22, at16) in SYMBOLIC {
                for (folder, svg) in [("22x22", at22), ("22x22@2", at22), ("scalable", at22), ("16x16", at16), ("16x16@2", at16)] {
                    let file = theme.join("hicolor").join(folder).join("status").join(format!("{name}.svg"));
                    assert_eq!(std::fs::read_to_string(&file).unwrap(), svg, "{}", file.display());
                }
            }
        }
        std::fs::remove_dir_all(&cache).unwrap();
    }

    #[test]
    fn the_tooltip_counts_unread_mail() {
        assert_eq!(TrayModel::default().tooltip(), "Postacı");
        assert_eq!(TrayModel { signed_in: true, unread: 1, ..TrayModel::default() }.tooltip(), fmt(S::Tray_UnreadTooltip_One, &[&"Postacı", &1]));
        assert_eq!(TrayModel { signed_in: true, unread: 12, ..TrayModel::default() }.tooltip(), fmt(S::Tray_UnreadTooltip, &[&"Postacı", &12]));
    }

    #[test]
    fn the_demo_says_so_in_the_tooltip() {
        let demo = TrayModel { demo: true, ..TrayModel::default() };
        assert_eq!(demo.tooltip(), format!("Postacı {}", text(S::Notification_LinuxDemo)));
    }

    #[test]
    fn monochrome_uses_the_symbolic_envelope() {
        let colored = TrayModel::default();
        assert_eq!(colored.icon(), TrayIcon::Pixmaps(COLORED));
        assert_eq!(TrayModel { unread: 3, ..colored.clone() }.icon(), TrayIcon::Pixmaps(COLORED_UNREAD));
        let mono = TrayModel { monochrome: true, ..TrayModel::default() };
        assert_eq!(mono.icon(), TrayIcon::Name("postacitray-symbolic"));
        assert_eq!(TrayModel { unread: 3, ..mono }.icon(), TrayIcon::Name("postacitray-unread-symbolic"));
        // Each picture is square and whole.
        for (size, data) in COLORED.iter().chain(COLORED_UNREAD) {
            assert_eq!(data.len(), (size * size * 4) as usize);
        }
    }
}
