//! The window's frame (C# `MainWindow` + `ShellPage`): the theme and title bar, then either the sign-in page or the
//! signed-in shell, with its navigation rail, the automatic-reply banner and the page. The shell keeps the mail up to
//! date: the streaming connection, the poll as a fallback, and connecting again when the server answers again.

use crate::args::Args;
use crate::bind::use_model;
use crate::calendar::appointment::{Editor, EditorLayer, EditorRequest};
use crate::calendar::CalendarPage;
use crate::contacts::card::{CardActions, CardHost, CardLayer};
use crate::contacts::dialog::ContactDialog;
use crate::contacts::page::{ContactsPage, NewContactAsked};
use crate::icons::{svg, Icon};
use crate::mail::MailPage;
use crate::notices::NoticeSession;
use crate::pages::login::LoginPage;
use crate::pages::Shared;
use crate::palette::{self, Palette};
use crate::session::{first_screen, login_after_refusal, FirstScreen};
use crate::shortcuts::{self, Command, KeyPress, Page, Pane};
use crate::theme::{use_system_dark, LiveTheme, SystemDark};
use crate::titlebar::{ResizeEdges, TitleBar};
use crate::tray::TrayCommand;
use crate::window::{ButtonLayout, CloseAction, Visibility};
use dioxus::desktop::{use_wry_event_handler, window, WindowCloseBehaviour};
use dioxus::prelude::*;
use postaci_core::app_info;
use postaci_core::auto_reply::AutoReplyViewModel;
use postaci_core::calendar::form::round_up_to_half_hour;
use postaci_core::calendar::view_model::{CalendarNotice, CalendarViewModel};
use postaci_core::calendar_share::CalendarShare;
use postaci_core::compose::recipients::format_recipient;
use postaci_core::contacts::view_model::{ContactsNotice, ContactsViewModel};
use postaci_core::login::LoginViewModel;
use postaci_core::mail::main::{MailEvent, MainViewModel};
use postaci_core::mail::watcher::MailboxWatcher;
use postaci_core::model::Model;
use postaci_core::notifications::center::{Activation, NoticeCommand};
use postaci_core::preferences::UserPreferences;
use postaci_core::session::MailSession;
use postaci_core::palette::Action;
use postaci_core::paths::color_sets_dir;
use postaci_core::settings::PreferenceSaver;
use postaci_core::settings_page::layout::Section;
use postaci_core::settings_view::{SettingsNotice, SettingsViewModel};
use postaci_core::theme::editor::ColorSetEditor;
use crate::settings::{linux_cards, SettingsPage, SettingsUi};
use postaci_core::theme::library::ColorSetLibrary;
use postaci_core::strings::{fmt, text, S};
use postaci_ews::model::MailboxAddress;
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

/// What `main` learned before the window opened.
pub struct Startup {
    pub args: Args,
    /// The preferences as the app started: the interface font and size, the language and the title bar apply only
    /// after a restart, so the settings page compares with these.
    pub preferences: UserPreferences,
    pub layout: ButtonLayout,
    /// The live preferences, shared by the window, the sign-in page and the session.
    pub live: Model<UserPreferences>,
    /// The color sets of the config folder, the preferred one chosen; the session shares them.
    pub color_sets: ColorSetLibrary,
    /// The desktop shows tray icons (asked before the window opened): the app puts its own there.
    pub tray_host: bool,
}

static STARTUP: OnceLock<Startup> = OnceLock::new();

impl Startup {
    pub fn new(args: Args, preferences: UserPreferences, layout: ButtonLayout) -> Startup {
        let live = Model::new(preferences.clone());
        let color_sets = ColorSetLibrary::new(Some(color_sets_dir(&crate::session::config_folder(&args))));
        color_sets.select(Some(&preferences.color_set));
        Startup { args, preferences, layout, live, color_sets, tray_host: false }
    }

    pub fn with_tray_host(mut self, on: bool) -> Startup {
        self.tray_host = on;
        self
    }

    pub fn set(startup: Startup) {
        let _ = STARTUP.set(startup);
    }

    /// None outside the app (the preview example).
    pub fn try_get() -> Option<&'static Startup> {
        STARTUP.get()
    }

    pub fn get() -> &'static Startup {
        STARTUP.get().expect("main sets the startup state before the window opens")
    }
}

#[derive(Clone, PartialEq)]
enum Screen {
    Login(Shared<LoginViewModel>),
    Signed(Shared<MailSession>),
}

#[component]
pub fn App() -> Element {
    let startup = Startup::get();
    let system_dark = use_system_dark();
    use_context_provider(|| SystemDark(system_dark));
    let own_title_bar = !startup.preferences.system_title_bar;
    let maximized = crate::titlebar::use_maximized();
    // The app's own frame, before the window is first shown (below).
    use_hook(|| if own_title_bar { crate::window::own_frame(); });
    use_hook(crate::window::keys_from_anywhere);
    use_hook(|| crate::window::fit_to_screen(&startup.preferences));
    crate::window::use_remembered_size(startup.live.clone());
    let mut screen = use_signal(|| match first_screen(&startup.args) {
        FirstScreen::Login(vm) => Screen::Login(Shared(Arc::new(vm))),
        FirstScreen::Signed(session) => Screen::Signed(Shared(Arc::new(session))),
    });
    // A second start of the app shows this window, signed in or not.
    use_hook(|| {
        #[cfg(target_os = "linux")]
        if let Some(mut activations) = crate::desktop::instance::current().and_then(|i| i.activations()) {
            spawn(async move {
                while let Some(token) = activations.recv().await {
                    crate::window::bring_to_front(Some(token).filter(|t| !t.is_empty()));
                }
            });
        }
    });
    // After the first screen, which sets the demo's preferences.
    #[cfg(target_os = "linux")]
    use_hook(|| crate::desktop::calendar_dbus::hub().follow(startup.live.clone()));
    // After the first screen: the demo's in-memory changes to the preferences (its sample signature) are not written.
    let saver = use_context_provider(|| Shared(Arc::new(PreferenceSaver::start(crate::session::settings_store(&startup.args), startup.live.clone()))));
    // The window was made hidden (`window::main_window`): shown now, or kept in the tray (C# `App.OnLaunched`).
    use_hook(|| {
        let can_auto_connect = match &*screen.peek() {
            Screen::Login(vm) => vm.can_auto_connect(),
            Screen::Signed(_) => true,
        };
        match crate::window::start_visibility(startup.args.tray, startup.tray_host, can_auto_connect) {
            Visibility::Shown => window().set_visible(true),
            // Minimizing takes a shown window: a moment after it shows.
            Visibility::Minimized => {
                window().set_visible(true);
                spawn(async {
                    tokio::time::sleep(Duration::from_millis(300)).await;
                    window().set_minimized(true);
                });
            }
            // Until signing in needs the user (the saved password was refused, the server cannot be reached).
            Visibility::Hidden => {
                if let Screen::Login(vm) = &*screen.peek() {
                    let vm = vm.clone();
                    let mut changes = vm.state().subscribe();
                    spawn(async move {
                        while changes.changed().await.is_ok() {
                            let (failed, connected) = vm.state().read(|s| (s.has_error(), s.is_connected));
                            if failed {
                                crate::window::bring_to_front(None);
                            }
                            // Either way its work is done (and the sign-in page's model can go).
                            if failed || connected {
                                break;
                            }
                        }
                    });
                }
            }
        }
    });
    // The tray icon, and what its clicks ask of the app (the mail commands: the shell).
    let quitting = saver.clone();
    use_hook(move || {
        if startup.tray_host {
            let live = startup.live.clone();
            let (monochrome, demo) = (live.read(|p| p.monochrome_tray_icon), startup.args.demo);
            spawn(async move {
                if !crate::tray::start(monochrome, demo).await {
                    // Hidden for a tray that refused the icon: nothing else could show the window.
                    if !window().is_visible() {
                        crate::window::bring_to_front(None);
                    }
                    return;
                }
                let mut changes = live.subscribe();
                let mut shown = live.read(|p| p.monochrome_tray_icon);
                while changes.changed().await.is_ok() {
                    let monochrome = live.read(|p| p.monochrome_tray_icon);
                    if monochrome != shown {
                        shown = monochrome;
                        crate::tray::update(move |m| m.monochrome = monochrome).await;
                    }
                }
            });
        }
        let mut clicks = crate::tray::subscribe();
        spawn(async move {
            loop {
                match clicks.recv().await {
                    Ok((TrayCommand::Show, token)) => crate::window::bring_to_front(token),
                    Ok((TrayCommand::Exit, _)) => quit(&quitting).await,
                    Ok(_) | Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {}
                    Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                }
            }
        });
    });
    // Closing the window (its button, the system title bar's, Alt+F4): to the tray when the preference says so.
    use_wry_event_handler(move |event, _| {
        if let dioxus::desktop::tao::event::Event::WindowEvent { window_id, event: dioxus::desktop::WindowEvent::CloseRequested, .. } = event
            && *window_id == window().id()
        {
            decide_close();
        }
    });
    let on_close = move |_| {
        decide_close();
        window().close();
    };
    rsx! {
        LiveTheme { preferences: startup.live.clone(), color_sets: startup.color_sets.clone(),
            font: startup.preferences.ui_font_family.clone(), scale: startup.preferences.ui_text_scale,
            rounded: own_title_bar && !maximized(),
            if own_title_bar {
                TitleBar { title: app_info::NAME, layout: startup.layout.clone(), on_close }
            }
            match screen() {
                Screen::Login(vm) => rsx! {
                    LoginPage { vm, on_connected: move |session| screen.set(Screen::Signed(session)) }
                },
                Screen::Signed(session) => rsx! {
                    ShellView { session,
                        // The server refused the password while signed in: back to the sign-in page to type it again.
                        on_password_refused: move |_| screen.set(Screen::Login(Shared(Arc::new(login_after_refusal(&Startup::get().args))))),
                        // Signed out: the compose windows close (keeping their changes as drafts), then the sign-in page.
                        on_signed_out: move |_| {
                            spawn(async move {
                                crate::compose::window::close_all(false).await;
                                screen.set(Screen::Login(Shared(Arc::new(crate::session::login_after_sign_out(&Startup::get().args)))));
                            });
                        } }
                },
            }
            if own_title_bar {
                ResizeEdges {}
            }
        }
    }
}

/// What closing the main window does now (C# `MainWindow.OnClosing`/`HideToTray`): it hides when the tray is there
/// and the preference asks for it, the first time with a notice that the app still runs; otherwise it closes.
fn decide_close() {
    let startup = Startup::get();
    crate::window::remember_size(&startup.live);
    let preferences = startup.live.snapshot();
    match crate::window::close_action(&preferences, crate::tray::is_shown()) {
        CloseAction::Hide { hint } => {
            window().set_close_behavior(WindowCloseBehaviour::WindowHides);
            if hint {
                startup.live.update(|p| p.tray_hint_shown = true);
                let demo = startup.args.demo;
                // Its click opens the window again (C# "open-app").
                spawn(async move {
                    let title = fmt(S::Tray_StillRunningTitle, &[&app_info::NAME]);
                    if let Some(token) = crate::notices::tell(&title, text(S::Tray_StillRunningText), demo).await {
                        crate::window::bring_to_front(token);
                    }
                });
            }
        }
        CloseAction::Quit => {
            window().set_close_behavior(WindowCloseBehaviour::WindowCloses);
            // The name and the icon go with the window, also while compose windows keep the program running.
            crate::window::close_for_good(
                || {
                    #[cfg(target_os = "linux")]
                    if let Some(instance) = crate::desktop::instance::current() {
                        instance.release();
                    }
                },
                || {
                    if let Ok(runtime) = tokio::runtime::Handle::try_current() {
                        runtime.spawn(crate::tray::remove());
                    }
                },
            );
        }
    }
}

/// "Çıkış" in the tray's menu (C# `MainWindow.Exit`): the preferences are written, the compose windows keep their
/// changes as drafts and close, the icon goes and the program ends. A draft that could not be saved keeps its window
/// open, and the app with it.
async fn quit(saver: &PreferenceSaver) {
    crate::window::remember_size(&Startup::get().live);
    if let Err(e) = saver.flush() {
        postaci_core::diagnostics::log("Quit", &format!("{:?}", e.kind()));
    }
    // A compose window whose draft could not be saved stays, in front with its error (not the main window over it).
    if !crate::compose::window::close_all(true).await {
        return;
    }
    crate::tray::remove().await;
    crate::notices::close_open_notices().await;
    std::process::exit(0);
}

/// How often the mail is checked when the streaming connection says nothing (the preference, at least 15 s).
fn poll_interval(preferences: &UserPreferences) -> Duration {
    Duration::from_secs(u64::from(preferences.refresh_interval_seconds.max(15)))
}

#[component]
fn ShellView(session: Shared<MailSession>, on_password_refused: EventHandler<()>, on_signed_out: EventHandler<()>) -> Element {
    let mail = use_hook(|| Shared(Arc::new(MainViewModel::new(session.0.clone()))));
    let auto_reply = use_hook(|| Shared(Arc::new(AutoReplyViewModel::new(session.0.clone()))));
    let calendar = use_hook(|| Shared(Arc::new(CalendarViewModel::new(session.0.clone()))));
    let contacts = use_hook(|| Shared(Arc::new(ContactsViewModel::new(session.0.clone()))));
    let saver = use_context::<Shared<PreferenceSaver>>();
    let settings = use_hook(|| {
        let credentials = crate::session::credentials(&Startup::get().args);
        // The installed fonts come from fontconfig, which can take a while the first time: the lists fill when it answers.
        let vm = SettingsViewModel::new(session.0.clone(), credentials, Vec::new(), saver.error().clone());
        let vm = match Startup::try_get() {
            Some(startup) => vm.started_with(startup.preferences.clone()),
            None => vm,
        };
        // Without a tray its cards are off and say why.
        let vm = if Startup::try_get().is_some_and(|s| !s.tray_host) { vm.without_tray() } else { vm };
        // Starting at login: the user's autostart file; the demo has none, so its card is not shown.
        #[cfg(target_os = "linux")]
        let vm = match crate::desktop::autostart::Autostart::for_user().filter(|_| Startup::try_get().is_some_and(|s| !s.args.demo)) {
            Some(autostart) => vm.with_startup(Arc::new(autostart)),
            None => vm,
        };
        let vm = Shared(Arc::new(vm));
        let filled = vm.clone();
        spawn(async move {
            filled.set_fonts(crate::font_list::installed().await);
        });
        vm
    });
    let colors = use_hook(|| Shared(Arc::new(ColorSetEditor::new(session.color_sets.clone(), session.preferences.clone()))));
    // The settings page keeps its section and open cards while another page is shown.
    let settings_ui = use_context_provider(|| SettingsUi::starting_at(Section::Mail));
    let mut page = use_signal(|| Page::Mail);
    let nav_open = use_signal(|| false);
    // Names on every page open their card here, over the page; its buttons write, send files or set up a meeting.
    let cards = use_context_provider(|| CardHost(Signal::new(None)));
    // The command palette, and what it asks of the contacts page.
    let mut palette_open = use_signal(|| false);
    let new_contact = use_context_provider(|| NewContactAsked(Signal::new(false)));
    let photos = use_hook(|| Shared(Arc::new(session.photos.clone())));
    // The event dialog: the calendar's grid and details open it, and a card's "Toplantı ayarla" on any page.
    let editor = use_context_provider(|| Editor(Signal::new(Option::<EditorRequest>::None)));
    // "Kişilerime ekle" on a card: whom the contact dialog opens for, over any page.
    let mut adding = use_signal(|| Option::<MailboxAddress>::None);
    let actions = use_hook(|| card_actions(mail.clone(), calendar.clone(), editor, page, adding));
    let (m, a, s, c, k) = (mail.clone(), auto_reply.clone(), session.clone(), calendar.clone(), contacts.clone());
    let (told_settings, saver_for_restart) = (settings.clone(), saver.clone());
    // The calendar for other programs on this computer (local agents, the panel), as far as the preferences allow: on the bus
    // while the shell is shown, only in the app (not in previews or tests).
    let share = use_hook(|| CalendarShare::new(session.0.clone()));
    let share_for_watcher = share.clone();
    #[cfg(target_os = "linux")]
    let shown_calendar = calendar.clone();
    #[cfg(target_os = "linux")]
    let _shared = use_hook(move || {
        let startup = Startup::try_get()?;
        if startup.args.demo {
            static DEMO: std::sync::Once = std::sync::Once::new();
            DEMO.call_once(|| {
                tokio::spawn(crate::desktop::calendar_dbus::serve_demo());
            });
        }
        let (shows, mut shown) = tokio::sync::mpsc::unbounded_channel();
        spawn(async move {
            while let Some(show) = shown.recv().await {
                show_from_panel(show, &shown_calendar, page).await;
            }
        });
        Some(Rc::new(crate::desktop::calendar_dbus::hub().attach(share, shows)))
    });
    // Kept for as long as the shell is shown; dropping it stops the streaming connection.
    let _watcher = use_hook(move || {
        let (mail, auto_reply, session, calendar, contacts) = (m, a, s, c, k);
        let first = mail.clone();
        spawn(async move { first.initialize().await });
        let reply = auto_reply.clone();
        spawn(async move { reply.load().await });
        // A refused password, from the mail or the calendar, goes back to the sign-in page once.
        let refused = Arc::new(AtomicBool::new(false));
        let mut events = mail.events();
        let (shown, told) = (calendar.clone(), refused.clone());
        spawn(async move {
            while let Some(event) = crate::bind::next_event(&mut events).await {
                match event {
                    MailEvent::PasswordRefused => {
                        if !told.swap(true, Ordering::SeqCst) {
                            on_password_refused.call(());
                        }
                        break;
                    }
                    // "Takvimde göster" on a meeting message.
                    MailEvent::ShowInCalendar { item_id, start } => {
                        page.set(Page::Calendar);
                        let calendar = shown.clone();
                        spawn(async move {
                            calendar.initialize().await;
                            calendar.show_event(&item_id, start).await;
                        });
                    }
                    _ => {}
                }
            }
        });
        let mut contact_notices = contacts.notices();
        let told_contacts = refused.clone();
        spawn(async move {
            if let Some(ContactsNotice::PasswordRefused) = crate::bind::next_event(&mut contact_notices).await
                && !told_contacts.swap(true, Ordering::SeqCst)
            {
                on_password_refused.call(());
            }
        });
        let mut settings_notices = told_settings.notices();
        let restart_saver = saver_for_restart.clone();
        spawn(async move {
            while let Some(notice) = crate::bind::next_event(&mut settings_notices).await {
                match notice {
                    SettingsNotice::SignedOut => {
                        on_signed_out.call(());
                        break;
                    }
                    SettingsNotice::RestartRequested => {
                        // Returns only when the restart failed: told in the page's bar.
                        if let Err(message) = crate::restart::restart(&restart_saver, &Startup::get().args).await {
                            told_settings.show_error(message);
                        }
                    }
                }
            }
        });
        let mut notices = calendar.notices();
        spawn(async move {
            if let Some(CalendarNotice::PasswordRefused) = crate::bind::next_event(&mut notices).await
                && !refused.swap(true, Ordering::SeqCst)
            {
                on_password_refused.call(());
            }
        });
        // The poll: also loads what could not be loaded while offline.
        let (polled, polled_calendar) = (mail.clone(), calendar.clone());
        let interval = poll_interval(&session.preferences.snapshot());
        #[cfg(target_os = "linux")]
        let shared = share_for_watcher.clone();
        spawn(async move {
            let mut ticks = tokio::time::interval_at(tokio::time::Instant::now() + interval, interval);
            loop {
                ticks.tick().await;
                if polled.state().read(|s| s.is_offline) { polled.reconnect().await } else { polled.background_refresh().await; }
                // Nothing until the calendar was opened (its view model checks that itself).
                polled_calendar.background_refresh().await;
                #[cfg(target_os = "linux")]
                if shared.refresh_due() {
                    crate::desktop::calendar_dbus::hub().changed();
                }
            }
        });
        // Exchange's own notifications refresh at once; the poll above stays as the fallback.
        let watched = mail.0.as_ref().clone();
        let shared = share_for_watcher.clone();
        let watched_calendar = calendar.0.as_ref().clone();
        let watcher = Arc::new(MailboxWatcher::start(session.client.clone(), move |events| {
            if watched.concerns_mail(&events) {
                let mail = watched.clone();
                tokio::spawn(async move { mail.background_refresh().await });
            }
            let (calendar, shared) = (watched_calendar.clone(), shared.clone());
            tokio::spawn(async move {
                // What other programs were given is out of date, also when the calendar page was never opened.
                if shared.mailbox_changed(&calendar, &events).await {
                    #[cfg(target_os = "linux")]
                    crate::desktop::calendar_dbus::hub().changed();
                }
                if calendar.concerns_calendar(&events).await {
                    calendar.background_refresh().await;
                }
            });
        }));
        // A lost connection shows in the folder pane; when the server answers again, what could not load loads now.
        let mut reachability = session.client.reachability();
        let (reached, woken) = (mail.clone(), watcher.clone());
        reached.set_reachable(session.client.is_reachable());
        spawn(async move {
            while reachability.changed().await.is_ok() {
                let reachable = *reachability.borrow_and_update();
                let was_offline = reached.state().read(|s| s.is_offline);
                reached.set_reachable(reachable);
                if reachable && was_offline {
                    woken.wake();
                    reached.reconnect().await;
                }
            }
        });
        watcher
    });
    // New mail and reminder notifications, and what their clicks show; only in the app (not in previews or tests).
    let (nm, nc, ns) = (mail.clone(), calendar.clone(), session.clone());
    let _notices = use_hook(move || {
        let slot: Rc<RefCell<Option<NoticeSession>>> = Rc::default();
        let Some(startup) = Startup::try_get() else { return slot };
        let (filled, demo) = (slot.clone(), startup.args.demo);
        spawn(async move {
            let Some(desktop) = crate::notices::desktop().await else { return };
            let (notices, mut commands) =
                NoticeSession::start(ns.0.clone(), nm.0.as_ref().clone(), nm.events(), desktop.notifier.clone(), desktop.events(), demo);
            *filled.borrow_mut() = Some(notices);
            while let Some(activation) = commands.recv().await {
                show_notice(activation, &nm, &nc, page).await;
            }
        });
        slot
    });
    // The inbox's unread count goes on the launcher (not the demo's).
    let badge_mail = mail.clone();
    let _badge = use_hook(move || {
        let on = Startup::try_get().is_some_and(|s| !s.args.demo);
        if on {
            let mut changes = badge_mail.state().subscribe();
            spawn(async move {
                let mut shown = None;
                loop {
                    let count = badge_mail.state().read(|s| s.inbox_unread_count()).max(0) as u32;
                    if shown != Some(count) {
                        shown = Some(count);
                        #[cfg(target_os = "linux")]
                        crate::desktop::badge::set(count).await;
                    }
                    if changes.changed().await.is_err() {
                        break;
                    }
                }
            });
        }
        Rc::new(BadgeReset(on))
    });
    // The tray shows the inbox's unread count; its menu writes and checks for mail while signed in.
    let tray_mail = mail.clone();
    let _tray = use_hook(move || {
        let on = Startup::try_get().is_some_and(|s| s.tray_host);
        if on {
            let counted = tray_mail.clone();
            let mut changes = counted.state().subscribe();
            spawn(async move {
                let mut shown = None;
                loop {
                    let count = counted.state().read(|s| s.inbox_unread_count()).max(0) as u32;
                    if shown != Some(count) {
                        shown = Some(count);
                        crate::tray::update(move |m| {
                            m.signed_in = true;
                            m.unread = count;
                        })
                        .await;
                    }
                    if changes.changed().await.is_err() {
                        break;
                    }
                }
            });
            let mut clicks = crate::tray::subscribe();
            spawn(async move {
                loop {
                    match clicks.recv().await {
                        Ok((TrayCommand::NewMail, token)) => {
                            crate::window::bring_to_front(token);
                            crate::compose::window::open(tray_mail.new_mail());
                        }
                        Ok((TrayCommand::CheckMail, _)) => {
                            tray_mail.background_refresh().await;
                        }
                        Ok(_) | Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {}
                        Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                    }
                }
            });
        }
        Rc::new(TrayReset(on))
    });
    let reply_state = use_model(auto_reply.state());
    let to_inbox = mail.clone();
    let turn_off = auto_reply.clone();
    let on_key = move |e: KeyboardEvent| {
        let key = e.key().to_string();
        let mods = e.modifiers();
        let press = KeyPress { key: &key, ctrl: mods.ctrl(), shift: mods.shift(), alt: mods.alt() };
        let Some(command) = shortcuts::handle(press) else { return };
        e.prevent_default();
        match command {
            Command::GoTo(Page::Mail) => page.set(Page::Mail),
            Command::GoTo(Page::Calendar) => page.set(Page::Calendar),
            Command::GoTo(Page::Contacts) => page.set(Page::Contacts),
            Command::GoTo(Page::Settings) => page.set(Page::Settings),
            Command::GoToInbox => {
                page.set(Page::Mail);
                to_inbox.go_to_inbox();
            }
            Command::NextPane | Command::PreviousPane => {
                spawn(move_focus(command == Command::NextPane));
            }
            // Not over a dialog or a card.
            Command::Palette => {
                if editor.0.peek().is_none() && cards.0.peek().is_none() {
                    palette_open.set(true);
                }
            }
        }
    };
    let carry_out = {
        let (mail, calendar) = (mail.clone(), calendar.clone());
        move |action: Action| {
            palette_open.set(false);
            // First: what the action opens (a dialog, a page) then takes the focus from there.
            palette::give_focus_back();
            carry_out(action, &mail, &calendar, Rooms { page, editor, settings: settings_ui, new_contact });
        }
    };
    let account = (settings.account_email(), settings.account_description());
    rsx! {
        div { class: "shell", onkeydown: on_key,
            Rail { page, nav_open, on_palette: move |_| palette_open.set(true) }
            div { class: "page-area",
                if let Some(banner) = reply_state.banner_text() {
                    div { class: "bar warning", role: "status",
                        Icon { name: "triangle-alert", size: 16 }
                        span { class: "grow", "{banner}" }
                        if let Some(error) = &reply_state.error_message { span { class: "muted", "{error}" } }
                        button { class: "btn", disabled: !reply_state.can_turn_off(),
                            onclick: move |_| { let vm = turn_off.clone(); spawn(async move { vm.turn_off().await }); },
                            {text(S::AutoReply_TurnOff)} }
                    }
                }
                div { class: "page-host",
                    match page() {
                        Page::Mail => rsx! { MailPage { mail: mail.clone() } },
                        Page::Calendar => rsx! { CalendarPage { calendar: calendar.clone() } },
                        Page::Contacts => rsx! { ContactsPage { contacts: contacts.clone(), photos: Some(photos.clone()), actions } },
                        Page::Settings => rsx! { SettingsPage { settings: settings.clone(), auto_reply: auto_reply.clone(), colors: colors.clone() } },
                    }
                }
            }
            EditorLayer { calendar: calendar.clone() }
            CardLayer { session: session.clone(), photos: Some(photos.clone()), actions: Some(actions), mail: Some(mail.clone()) }
            if let Some(person) = adding() {
                ContactDialog { contacts: contacts.clone(), editing: None, person: Some(person),
                    on_close: move |_| {
                        adding.set(None);
                        document::eval(FOCUS_AFTER_ADDING);
                    } }
            }
            if palette_open() {
                Palette { mail: mail.clone(), page: page(), linux: linux_cards(&settings), account, on_pick: carry_out,
                    on_close: move |_| {
                        palette_open.set(false);
                        palette::give_focus_back();
                    } }
            }
        }
    }
}

/// The parts of the shell a palette's line can open.
#[derive(Clone, Copy)]
struct Rooms {
    page: Signal<Page>,
    editor: Editor,
    settings: SettingsUi,
    new_contact: NewContactAsked,
}

/// Does what a line of the command palette says.
fn carry_out(action: Action, mail: &Shared<MainViewModel>, calendar: &Shared<CalendarViewModel>, rooms: Rooms) {
    use crate::mail::{open_compose, print_open, ComposeKind};
    let Rooms { mut page, editor, settings, new_contact } = rooms;
    let m = mail.0.as_ref().clone();
    let mut show = move |to: Page| {
        if *page.peek() != to {
            page.set(to);
            palette::focus_when_there(".rail-item[aria-current=page]");
        }
    };
    match action {
        Action::NewMail => open_compose(mail, ComposeKind::New),
        Action::Reply => open_compose(mail, ComposeKind::Reply),
        Action::ReplyAll => open_compose(mail, ComposeKind::ReplyAll),
        Action::Forward => open_compose(mail, ComposeKind::Forward),
        Action::WriteTo(person) => crate::compose::window::open(mail.new_mail_to(&person, Vec::new())),
        Action::Print => print_open(mail),
        Action::Delete => {
            spawn(async move { m.delete().await });
        }
        Action::MarkRead => {
            spawn(async move { m.mark_read().await });
        }
        Action::MarkUnread => {
            spawn(async move { m.mark_unread().await });
        }
        Action::MoveTo(folder) => {
            spawn(async move { m.move_to(&folder).await });
        }
        Action::SendReceive => {
            spawn(async move { m.send_receive().await });
        }
        Action::OpenFolder(folder) => {
            page.set(Page::Mail);
            m.select_folder(&folder);
            // As after a click on it: the arrows go on from there.
            palette::focus_when_there(&format!("[id={}]", crate::mail::js_string(&format!("folder-{folder}"))));
        }
        Action::SearchMail(words) => {
            page.set(Page::Mail);
            palette::focus_when_there("#mail-search");
            spawn(async move { m.search(&words).await });
        }
        Action::NewEvent => editor.open_new(calendar),
        Action::NewContact => {
            page.set(Page::Contacts);
            let NewContactAsked(mut asked) = new_contact;
            asked.set(true);
        }
        Action::GoTo(place) => show(palette::page_of(place)),
        Action::GoToToday => {
            show(Page::Calendar);
            let calendar = calendar.clone();
            spawn(async move {
                calendar.initialize().await;
                calendar.go_to_today().await;
            });
        }
        Action::Setting(result) => {
            page.set(Page::Settings);
            crate::settings::search::open(settings, &result);
        }
    }
}

/// Signing out (or a refused password) takes the count off the launcher.
struct BadgeReset(bool);

impl Drop for BadgeReset {
    fn drop(&mut self) {
        #[cfg(target_os = "linux")]
        if self.0
            && let Ok(runtime) = tokio::runtime::Handle::try_current()
        {
            runtime.spawn(crate::desktop::badge::set(0));
        }
    }
}

/// Signing out (or a refused password): the tray's mail items grey out and its count goes.
struct TrayReset(bool);

impl Drop for TrayReset {
    fn drop(&mut self) {
        if self.0
            && let Ok(runtime) = tokio::runtime::Handle::try_current()
        {
            runtime.spawn(crate::tray::update(|m| {
                m.signed_in = false;
                m.unread = 0;
            }));
        }
    }
}

/// What a notification's click shows: the window comes to the front, then the page it is about.
async fn show_notice(activation: Activation, mail: &Shared<MainViewModel>, calendar: &Shared<CalendarViewModel>, mut page: Signal<Page>) {
    if activation.command.shows_window() {
        crate::window::bring_to_front(activation.token);
    }
    match activation.command {
        NoticeCommand::OpenMessage(id) => {
            page.set(Page::Mail);
            mail.open_inbox_message(&id).await;
        }
        NoticeCommand::OpenInbox => {
            page.set(Page::Mail);
            mail.go_to_inbox();
        }
        NoticeCommand::OpenCalendar => page.set(Page::Calendar),
        NoticeCommand::Prepare { id, start } => {
            page.set(Page::Calendar);
            calendar.initialize().await;
            calendar.show_event(&id, start).await;
        }
        NoticeCommand::Join(url) => {
            crate::desktop::open_uri(&url).await;
        }
        _ => {}
    }
}

/// Shows the event or day clicked in the panel.
#[cfg(target_os = "linux")]
async fn show_from_panel(show: crate::desktop::calendar_dbus::Show, calendar: &Shared<CalendarViewModel>, mut page: Signal<Page>) {
    use postaci_core::calendar_share::Shown;
    crate::window::bring_to_front(show.token);
    page.set(Page::Calendar);
    calendar.initialize().await;
    match show.what {
        Shown::Event { id, start } => calendar.show_event(&id, start).await,
        Shown::Day(day) => calendar.go_to_day(day).await,
    }
}

/// The rail at the window's left: the menu button, the pages and, at the bottom, the command palette and Settings.
#[component]
pub fn Rail(page: Signal<Page>, nav_open: Signal<bool>, #[props(default)] on_palette: EventHandler<()>) -> Element {
    let rail_class = if nav_open() { "rail open" } else { "rail" };
    let item = move |p: Page| if page() == p { "rail-item on" } else { "rail-item" };
    let current = move |p: Page| if page() == p { "page" } else { "false" };
    rsx! {
        nav { class: "{rail_class}", "data-pane": "navigation", "aria-label": text(S::Shortcuts_GroupNavigation),
            button { class: "rail-item", title: text(S::Nav_Toggle), "aria-label": text(S::Nav_Toggle),
                "aria-expanded": "{nav_open()}", onclick: move |_| nav_open.toggle(),
                span { class: "ic", dangerous_inner_html: svg("menu", 18) } }
            for (p, label, icon) in [(Page::Mail, S::Nav_Mail, "mail"), (Page::Calendar, S::Nav_Calendar, "calendar-days"), (Page::Contacts, S::Nav_Contacts, "users")] {
                button { class: item(p), title: text(label), "aria-current": current(p), onclick: move |_| page.set(p),
                    Icon { name: icon, size: 18 } span { class: "rail-label", {text(label)} } }
            }
            div { class: "grow" }
            button { class: "rail-item", title: "{text(S::Palette_LinuxTitle)} (Ctrl+K)", "aria-label": text(S::Palette_LinuxTitle),
                "aria-keyshortcuts": "Control+K", "aria-haspopup": "dialog", onclick: move |_| on_palette.call(()),
                Icon { name: "search", size: 18 } span { class: "rail-label", {text(S::Palette_LinuxTitle)} } }
            button { class: item(Page::Settings), title: text(S::Nav_Settings), "aria-current": current(Page::Settings),
                onclick: move |_| page.set(Page::Settings),
                Icon { name: "settings", size: 18 } span { class: "rail-label", {text(S::Nav_Settings)} } }
        }
    }
}

/// The focus goes back to the name the card was opened from once the contact dialog closes.
const BEFORE_ADDING: &str = "window.__addingFrom = document.activeElement;";
const FOCUS_AFTER_ADDING: &str = "const b = window.__addingFrom; window.__addingFrom = null; if (b && b.isConnected && b !== document.body) b.focus({ preventScroll: true });";

/// What a person card's buttons do (C# `MailPage.ShowPersonCard`, `ShellPage.SendFileToAsync`/`ScheduleWithAsync`).
fn card_actions(
    mail: Shared<MainViewModel>,
    calendar: Shared<CalendarViewModel>,
    editor: Editor,
    mut page: Signal<Page>,
    mut adding: Signal<Option<MailboxAddress>>,
) -> CardActions {
    let (writes, shows) = (mail.clone(), mail.clone());
    CardActions {
        mail: EventHandler::new(move |person: MailboxAddress| crate::compose::window::open(writes.new_mail_to(&person, Vec::new()))),
        send_file: EventHandler::new(move |person: MailboxAddress| {
            let mail = mail.clone();
            spawn(async move { send_file_to(&mail, &person).await });
        }),
        // Now, rounded up to the half hour, with the person invited; a failed save is told in the dialog itself.
        schedule: EventHandler::new(move |person: MailboxAddress| {
            let start = round_up_to_half_hour(calendar.session().clock.now().naive_local());
            editor.open(EditorRequest::New { start, attendees: Some(format!("{}; ", format_recipient(&person))) });
        }),
        add_contact: EventHandler::new(move |person: MailboxAddress| {
            document::eval(BEFORE_ADDING);
            adding.set(Some(person));
        }),
        open_mail: EventHandler::new(move |(person, item): (MailboxAddress, Option<String>)| {
            page.set(Page::Mail);
            let mail = shows.clone();
            spawn(async move { mail.show_messages_from(&person, item.as_deref()).await });
        }),
    }
}

/// "Dosya gönder": files from the desktop's picker in a new message to the person; a file that cannot be read is told
/// in the mail page's error bar, and with none read no message opens.
async fn send_file_to(mail: &Shared<MainViewModel>, person: &MailboxAddress) {
    let Some(picked) = rfd::AsyncFileDialog::new().pick_files().await else { return };
    let mut files = Vec::new();
    for file in picked {
        let path = file.path().to_path_buf();
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        match tokio::fs::read(&path).await {
            Ok(content) => files.push((name, content)),
            Err(e) => mail.show_error(fmt(S::Compose_AttachFailed, &[&name, &e.kind()])),
        }
    }
    if !files.is_empty() {
        crate::compose::window::open(mail.new_mail_to(person, files));
    }
}

/// F6 / Shift+F6: the page says which pane has the focus, the next one gets it.
async fn move_focus(forward: bool) {
    const PANES: [(Pane, &str); 9] = [
        (Pane::Navigation, "navigation"),
        (Pane::Folders, "folders"),
        (Pane::List, "list"),
        (Pane::Reading, "reading"),
        (Pane::Month, "month"),
        (Pane::Agenda, "agenda"),
        (Pane::Detail, "detail"),
        (Pane::Sections, "sections"),
        (Pane::Settings, "settings"),
    ];
    let mut eval = document::eval(
        "const p = document.activeElement && document.activeElement.closest('[data-pane]');
         const present = [...document.querySelectorAll('[data-pane]')].map(e => e.dataset.pane);
         dioxus.send([p ? p.dataset.pane : '', present]);
         const target = await dioxus.recv();
         const el = document.querySelector(`[data-pane=\"${target}\"]`);
         if (el) { (el.querySelector('[aria-current=page], [aria-selected=true], button:not(:disabled), [tabindex]') || el).focus(); }",
    );
    let Ok((current, present)) = eval.recv::<(String, Vec<String>)>().await else { return };
    let panes: Vec<Pane> = PANES.iter().filter(|(_, name)| present.iter().any(|p| p == name)).map(|(p, _)| *p).collect();
    if panes.is_empty() {
        return;
    }
    let current = PANES.iter().find(|(_, name)| *name == current).map_or(panes[panes.len() - 1], |(p, _)| *p);
    let next = shortcuts::next_pane(&panes, current, forward);
    let name = PANES.iter().find(|(p, _)| *p == next).map(|(_, n)| *n).unwrap_or("navigation");
    let _ = eval.send(name);
}
