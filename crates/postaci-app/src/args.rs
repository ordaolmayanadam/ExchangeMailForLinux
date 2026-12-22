//! The command line (C# `DemoMode`): `--demo` opens the made-up mailbox instead of signing in, with its settings in a
//! folder of its own, so the real account is neither read nor changed. Optional: `--demo-language=tr|en`,
//! `--demo-theme=light|dark`, `--demo-login` (stays on the sign-in page, which has no saved account there),
//! `--demo-offline` (the mailbox stops answering 8 seconds after start) and `--demo-incoming=seconds` (a new message
//! arrives that often, the oldest of the arrived ones goes; no notifications then). `--demo-large` adds an Archive folder
//! of 10,000 messages; `--measure` prints start-up, scrolling and memory numbers. `postaci mcp` opens no window: it gives
//! the running app's calendar to a local agent (`postaci mcp --demo`: the running demo's).

use std::time::Duration;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Args {
    pub demo: bool,
    pub demo_language: Option<String>,
    pub demo_theme: Option<String>,
    pub demo_login: bool,
    pub demo_offline: bool,
    pub demo_incoming: Option<Duration>,
    /// `--demo-large`: an Archive folder of 10,000 messages in the demo mailbox.
    pub demo_large: bool,
    /// `--measure`: prints start-up, scrolling and memory numbers (see [`crate::measure`]).
    pub measure: bool,
    /// `--tray`: started at login, the window stays hidden and the app waits in the tray.
    pub tray: bool,
    /// `--version`: prints [`version_line`] and leaves without a window (for the packages' checks).
    pub version: bool,
    /// `--remove-desktop-entry`: takes away the desktop entry and icon an AppImage put, and leaves.
    pub remove_desktop_entry: bool,
    /// `postaci mcp`: no window, the calendar for a local agent on standard input and output (see `crate::mcp`).
    pub mcp: bool,
    /// Every demo answer comes this much later; set by the window tests to have a slow server, not on the command line.
    pub demo_latency: Duration,
}

/// What `--version` prints: "Postacı 1.0.0".
pub fn version_line() -> String {
    format!("{} {}", postaci_core::app_info::NAME, postaci_core::app_info::VERSION)
}

/// How long after start `--demo-offline` cuts the mailbox off.
pub const DEMO_OFFLINE_AFTER: Duration = Duration::from_secs(8);

impl Args {
    pub fn parse(args: impl IntoIterator<Item = String>) -> Args {
        let args: Vec<String> = args.into_iter().collect();
        let has = |name: &str| args.iter().any(|a| a == name);
        let value = |name: &str| {
            let prefix = format!("{name}=");
            args.iter().find_map(|a| a.strip_prefix(&prefix)).map(str::to_owned)
        };
        let demo = has("--demo");
        Args {
            demo,
            demo_language: value("--demo-language"),
            demo_theme: value("--demo-theme"),
            demo_login: demo && has("--demo-login"),
            demo_offline: has("--demo-offline"),
            demo_incoming: value("--demo-incoming").and_then(|s| s.parse::<u64>().ok()).filter(|s| *s > 0).map(Duration::from_secs),
            demo_large: demo && has("--demo-large"),
            measure: has("--measure"),
            tray: has("--tray"),
            version: has("--version"),
            remove_desktop_entry: has("--remove-desktop-entry"),
            mcp: args.first().is_some_and(|a| a == "mcp"),
            demo_latency: Duration::ZERO,
        }
    }

    /// The command line that parses back to these arguments, for a restart (`demo_latency` is the window tests' own
    /// and has none).
    pub fn to_args(&self) -> Vec<String> {
        let mut out = Vec::new();
        let mut flag = |on: bool, name: &str| {
            if on {
                out.push(name.to_owned());
            }
        };
        flag(self.demo, "--demo");
        flag(self.demo_login, "--demo-login");
        flag(self.demo_offline, "--demo-offline");
        flag(self.demo_large, "--demo-large");
        flag(self.measure, "--measure");
        if let Some(language) = &self.demo_language {
            out.push(format!("--demo-language={language}"));
        }
        if let Some(theme) = &self.demo_theme {
            out.push(format!("--demo-theme={theme}"));
        }
        if let Some(every) = self.demo_incoming {
            out.push(format!("--demo-incoming={}", every.as_secs()));
        }
        // The order the command line usually has: --demo first, the values after the flags.
        out.sort_by_key(|a| (a != "--demo", a.contains('=')));
        out
    }

    pub fn from_env() -> Args {
        Args::parse(std::env::args().skip(1))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(line: &str) -> Args {
        Args::parse(line.split_whitespace().map(str::to_owned))
    }

    #[test]
    fn demo_arguments_parse_like_windows() {
        assert_eq!(parse(""), Args::default());
        let a = parse("--demo --demo-language=en --demo-theme=dark --demo-login --demo-offline --demo-incoming=30");
        assert!(a.demo && a.demo_login && a.demo_offline);
        assert_eq!(a.demo_language.as_deref(), Some("en"));
        assert_eq!(a.demo_theme.as_deref(), Some("dark"));
        assert_eq!(a.demo_incoming, Some(Duration::from_secs(30)));
        // --demo-login means nothing without --demo; a bad or zero interval brings no mail.
        assert!(!parse("--demo-login").demo_login);
        assert_eq!(parse("--demo --demo-incoming=0").demo_incoming, None);
        assert_eq!(parse("--demo --demo-incoming=sık").demo_incoming, None);
    }

    #[test]
    fn measuring_and_the_large_demo_folder_are_asked_for_by_name() {
        let a = parse("--demo --demo-large --measure");
        assert!(a.demo_large && a.measure);
        assert!(!parse("--demo-large").demo_large); // only with the demo
    }

    #[test]
    fn tray_is_read_and_not_passed_on_to_a_restart() {
        let a = parse("--tray");
        assert!(a.tray);
        // A restart opens the window: the user asked for it there.
        assert!(a.to_args().is_empty());
        assert!(!Args::parse(parse("--demo --tray").to_args()).tray);
    }

    #[test]
    fn version_is_asked_for_by_name_and_not_passed_on() {
        let a = parse("--version");
        assert!(a.version);
        assert!(a.to_args().is_empty());
        assert_eq!(version_line(), format!("Postacı {}", env!("CARGO_PKG_VERSION")));
        let r = parse("--remove-desktop-entry");
        assert!(r.remove_desktop_entry && r.to_args().is_empty());
    }

    #[test]
    fn mcp_is_a_command_the_first_word_only() {
        assert!(parse("mcp").mcp && !parse("mcp").demo);
        assert!(parse("mcp --demo").mcp && parse("mcp --demo").demo);
        assert!(!parse("--demo mcp").mcp);
        assert!(parse("mcp").to_args().is_empty());
    }

    #[test]
    fn restart_keeps_the_arguments() {
        let all = parse("--demo --demo-language=en --demo-theme=dark --demo-login --demo-offline --demo-incoming=30 --demo-large --measure");
        assert_eq!(Args::parse(all.to_args()), all);
        assert_eq!(Args::parse(parse("--demo").to_args()), parse("--demo"));
        assert!(Args::default().to_args().is_empty(), "the real account: no arguments");
    }
}
