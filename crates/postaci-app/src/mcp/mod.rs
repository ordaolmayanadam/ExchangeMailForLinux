//! `postaci mcp`: the calendar for local agents, as a Model Context Protocol server on standard input and output
//! (stage 9). It keeps nothing and decides nothing: every call goes over the session bus to the running Postacı, which
//! answers as far as its settings allow. It opens no window, reads no settings and does not know the account.

pub mod bus;
pub mod protocol;
pub mod tools;

use std::io::{BufRead, Write};
use std::path::Path;

/// The command that connects Claude Code to `program` (this program's file, [`crate::desktop::appimage::this_program`]).
pub fn connect_command(program: Option<&Path>, demo: bool) -> String {
    let path = program.map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
    // What /proc adds to a file that an update replaced.
    let path = path.strip_suffix(" (deleted)").unwrap_or(&path);
    let program = if path.is_empty() || path == "/usr/bin/postaci" { "postaci".to_owned() } else { shell_word(path) };
    let (name, option) = if demo { ("postaci-demo", " --demo") } else { ("postaci", "") };
    format!("claude mcp add --scope user {name} -- {program} mcp{option}")
}

/// `word` as a shell reads it back: quoted unless it is plain.
fn shell_word(word: &str) -> String {
    if word.chars().all(|c| c.is_alphanumeric() || "/._-+".contains(c)) {
        return word.to_owned();
    }
    format!("'{}'", word.replace('\'', r"'\''"))
}

/// Answers on standard output until standard input ends.
pub fn run(demo: bool) -> std::io::Result<()> {
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build()?;
    let mut server = protocol::Server::new(tools::CalendarTools::new(bus::BusCalendar::new(demo)));
    let (mut input, mut output) = (std::io::stdin().lock(), std::io::stdout().lock());
    let mut line = Vec::new();
    loop {
        line.clear();
        if input.read_until(b'\n', &mut line)? == 0 {
            return Ok(());
        }
        let text = String::from_utf8_lossy(&line);
        if text.trim().is_empty() {
            continue;
        }
        if let Some(answer) = runtime.block_on(server.handle(&text)) {
            writeln!(output, "{answer}")?;
            output.flush()?;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn command(program: &str) -> String {
        connect_command(Some(Path::new(program)), false)
    }

    #[test]
    fn the_command_names_the_program_so_that_a_shell_finds_it() {
        // Installed by a package: on the path.
        assert_eq!(command("/usr/bin/postaci"), "claude mcp add --scope user postaci -- postaci mcp");
        assert_eq!(connect_command(None, false), "claude mcp add --scope user postaci -- postaci mcp");
        // Replaced by an update while it runs, as /proc tells it.
        assert_eq!(command("/usr/bin/postaci (deleted)"), "claude mcp add --scope user postaci -- postaci mcp");
        // An AppImage, or the developers' install: its full path, quoted when the shell needs it.
        assert_eq!(command("/home/a/.local/bin/postaci"), "claude mcp add --scope user postaci -- /home/a/.local/bin/postaci mcp");
        assert_eq!(command("/home/a/My Apps/it's.AppImage"), r"claude mcp add --scope user postaci -- '/home/a/My Apps/it'\''s.AppImage' mcp");
        // The demo's calendar has a name of its own.
        assert_eq!(connect_command(None, true), "claude mcp add --scope user postaci-demo -- postaci mcp --demo");
    }
}
