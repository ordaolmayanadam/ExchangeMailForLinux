//! The command line (C# `DemoMode`): `--demo` opens the made-up mailbox instead of signing in, with its settings in a
//! folder of its own, so the real account is neither read nor changed. Optional: `--demo-language=tr|en`,
//! `--demo-theme=light|dark`, `--demo-login` (stays on the sign-in page, which has no saved account there),
//! `--demo-offline` (the mailbox stops answering 8 seconds after start) and `--demo-incoming=seconds` (a new message
//! arrives that often, the oldest of the arrived ones goes; no notifications then). `--demo-large` adds an Archive folder
//! of 10,000 messages; `--measure` prints start-up, scrolling and memory numbers.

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
    /// Every demo answer comes this much later; set by the window tests to have a slow server, not on the command line.
    pub demo_latency: Duration,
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
            demo_latency: Duration::ZERO,
        }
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
}
