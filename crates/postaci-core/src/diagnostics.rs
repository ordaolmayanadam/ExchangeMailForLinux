//! A small local log of errors the app otherwise survives quietly (C# `Diagnostics`). Only the operation, its result
//! and the error kind are written: never an address, a subject, a body or a password. The file stays on this computer
//! (`$XDG_STATE_HOME/postaci/postaci.log`).

use chrono::NaiveDateTime;
use std::io::Write;
use std::path::Path;
use std::sync::Mutex;

/// Past this size the log becomes postaci.log.1 (replacing an older one) and a new one starts.
pub(crate) const MAX_BYTES: u64 = 1024 * 1024;

static GATE: Mutex<()> = Mutex::new(());

/// Writes "`operation`: `detail`" with the local time. `detail` is a result or an error kind
/// ("Unreachable(Timeout)", "401", "1.2 s"), never mail content or a name.
pub fn log(operation: &str, detail: &str) {
    #[cfg(test)]
    {
        // Tests never write to the real log; a test reads what its own thread would have written.
        TEST_LINES.with(|lines| lines.borrow_mut().push(format!("{operation}: {detail}")));
        return;
    }
    // Another crate's tests write only into a folder of their own: their fake servers' failures in the user's log
    // read as the app's (a reminder check failing five times at once, every test run).
    #[cfg(all(feature = "test-log", not(test)))]
    if std::env::var_os("POSTACI_HOME").is_none() {
        return;
    }
    #[allow(unreachable_code)]
    write_to(&crate::paths::state_dir(), chrono::Local::now().naive_local(), &format!("{operation}: {detail}"));
}

#[cfg(test)]
thread_local! {
    static TEST_LINES: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// What this test's thread logged since the last call.
#[cfg(test)]
pub(crate) fn take_test_lines() -> Vec<String> {
    TEST_LINES.with(|lines| std::mem::take(&mut *lines.borrow_mut()))
}

pub(crate) fn write_to(dir: &Path, at: NaiveDateTime, text: &str) {
    let _gate = GATE.lock().unwrap_or_else(|e| e.into_inner());
    // Logging must never be the reason something fails: every error is dropped.
    let _ = (|| -> std::io::Result<()> {
        std::fs::create_dir_all(dir)?;
        let path = dir.join("postaci.log");
        if std::fs::metadata(&path).is_ok_and(|m| m.len() > MAX_BYTES) {
            std::fs::rename(&path, dir.join("postaci.log.1"))?;
        }
        let mut file = std::fs::OpenOptions::new().create(true).append(true).open(&path)?;
        writeln!(file, "{} {text}", at.format("%Y-%m-%d %H:%M:%S%.3f"))
    })();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_dir::TestDir;
    use chrono::NaiveDate;

    fn at() -> chrono::NaiveDateTime {
        NaiveDate::from_ymd_opt(2026, 12, 3).unwrap().and_hms_milli_opt(14, 5, 9, 42).unwrap()
    }

    #[test]
    fn a_log_line_has_the_time_and_the_text() {
        let dir = TestDir::new();
        write_to(dir.path(), at(), "find_item: Unreachable(Timeout)");
        let text = std::fs::read_to_string(dir.path().join("postaci.log")).unwrap();
        assert_eq!(text, "2026-12-03 14:05:09.042 find_item: Unreachable(Timeout)\n");
    }

    #[test]
    fn a_full_log_keeps_one_older_file() {
        let dir = TestDir::new();
        let path = dir.path().join("postaci.log");
        std::fs::write(&path, vec![b'x'; MAX_BYTES as usize + 1]).unwrap();
        write_to(dir.path(), at(), "sonra");
        assert_eq!(std::fs::metadata(dir.path().join("postaci.log.1")).unwrap().len(), MAX_BYTES + 1);
        assert!(std::fs::read_to_string(&path).unwrap().ends_with("sonra\n"));
    }

    #[test]
    fn a_log_that_cannot_be_written_is_skipped() {
        let dir = TestDir::new();
        let file = dir.path().join("dosya");
        std::fs::write(&file, "").unwrap();
        write_to(&file, at(), "yazılamaz"); // a file where the folder should be: nothing happens, nothing panics
    }
}
