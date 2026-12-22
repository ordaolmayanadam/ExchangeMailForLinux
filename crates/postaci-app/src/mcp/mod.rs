//! `postaci mcp`: the calendar for local agents, as a Model Context Protocol server on standard input and output
//! (stage 9). It keeps nothing and decides nothing: every call goes over the session bus to the running Postacı, which
//! answers as far as its settings allow. It opens no window, reads no settings and does not know the account.

pub mod bus;
pub mod protocol;
pub mod tools;

use std::io::{BufRead, Write};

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
