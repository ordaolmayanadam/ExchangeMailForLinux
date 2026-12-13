//! `--measure`: once the mail page has its list, prints how long the window took, how the list scrolls and how much
//! memory the app and its web processes hold. Numbers only, never anything from the mailbox.

use dioxus::prelude::document;
use postaci_core::mail::main::MainViewModel;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

static START: OnceLock<Instant> = OnceLock::new();

/// Called first thing in `main`: the clock the times count from.
pub fn start() {
    START.get_or_init(Instant::now);
}

/// Milliseconds since [`start`].
pub fn elapsed_ms() -> u128 {
    START.get().map_or(0, |s| s.elapsed().as_millis())
}

fn kb_field(text: &str, field: &str) -> u64 {
    text.lines().find_map(|l| l.strip_prefix(field)).and_then(|v| v.split_whitespace().next()?.parse().ok()).unwrap_or(0)
}

/// The resident memory a `/proc/<pid>/status` file gives, in kB; 0 without it.
pub fn rss_kb_of(status: &str) -> u64 {
    kb_field(status, "VmRSS:")
}

/// The proportional memory a `/proc/<pid>/smaps_rollup` file gives (shared pages split between the processes that
/// share them), in kB; 0 without it.
pub fn pss_kb_of(rollup: &str) -> u64 {
    kb_field(rollup, "Pss:")
}

/// A process and all its children (the web content and network processes).
fn tree(pid: u32) -> Vec<u32> {
    let children: Vec<u32> = std::fs::read_dir(format!("/proc/{pid}/task"))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|t| std::fs::read_to_string(t.path().join("children")).ok())
        .flat_map(|c| c.split_whitespace().filter_map(|p| p.parse().ok()).collect::<Vec<u32>>())
        .collect();
    std::iter::once(pid).chain(children.into_iter().flat_map(tree)).collect()
}

/// The resident memory of a process and its children, in kB (shared libraries counted in each).
pub fn tree_rss_kb(pid: u32) -> u64 {
    tree(pid).into_iter().map(|p| std::fs::read_to_string(format!("/proc/{p}/status")).map_or(0, |s| rss_kb_of(&s))).sum()
}

/// The proportional memory of a process and its children, in kB.
pub fn tree_pss_kb(pid: u32) -> u64 {
    tree(pid).into_iter().map(|p| std::fs::read_to_string(format!("/proc/{p}/smaps_rollup")).map_or(0, |s| pss_kb_of(&s))).sum()
}

/// Counts frames for a second without doing anything (what the window manages at all), then scrolls the message list
/// for three seconds, a step every frame, wrapping at the end; gives both frame rates, the longest frame and how many
/// rows the page holds.
const SCROLL: &str = r#"
const el = document.getElementById('mail-items');
if (!el) return 'scroll=none';
const idle = await new Promise(done => {
  let n = 0; const s = performance.now();
  const f = t => { n++; if (t - s < 1000) requestAnimationFrame(f); else done(Math.round(n / ((t - s) / 1000))); };
  requestAnimationFrame(f);
});
return 'idle_fps=' + idle + ' ' + await new Promise(done => {
  let frames = 0, worst = 0, start = performance.now(), last = start, most = 0;
  const step = t => {
    frames++; worst = Math.max(worst, t - last); last = t;
    most = Math.max(most, el.querySelectorAll('[role=option]').length);
    el.scrollTop = el.scrollTop + el.clientHeight >= el.scrollHeight - 2 ? 0 : el.scrollTop + 240;
    if (t - start < 3000) requestAnimationFrame(step);
    else done('scroll_fps=' + Math.round(frames / ((t - start) / 1000)) + ' worst_frame_ms=' + Math.round(worst) + ' dom_rows_max=' + most + ' list_px=' + el.scrollHeight);
  };
  requestAnimationFrame(step);
});
"#;

async fn until(mail: &MainViewModel, done: impl Fn(&postaci_core::mail::list::MailState) -> bool) {
    while !mail.state().read(&done) {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

/// Waits for the first list, (with the large demo folder) opens it and loads all of it, then scrolls the list; prints
/// one line of numbers.
pub async fn run(mail: MainViewModel, first_paint_ms: u128, large: bool) {
    until(&mail, |s| !s.is_loading_list && !s.messages.is_empty()).await;
    let mut line = format!("measure: first_paint_ms={first_paint_ms} first_list_ms={}", elapsed_ms());
    if large {
        mail.select_folder("archive");
        until(&mail, |s| s.selected_folder.as_deref() == Some("archive") && !s.is_loading_list && !s.messages.is_empty()).await;
        let loading = Instant::now();
        while mail.state().read(|s| s.has_more) {
            mail.load_more().await;
        }
        let rows = mail.state().read(|s| s.messages.len());
        line += &format!(" archive_rows={rows} load_all_ms={}", loading.elapsed().as_millis());
    }
    tokio::time::sleep(Duration::from_millis(500)).await;
    match document::eval(SCROLL).join::<String>().await {
        Ok(scroll) => line += &format!(" {scroll}"),
        Err(_) => line += " scroll=failed",
    }
    let pid = std::process::id();
    line += &format!(" rss_kb={} pss_kb={}", tree_rss_kb(pid), tree_pss_kb(pid));
    println!("{line}");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resident_memory_is_read_from_the_status_file() {
        let status = "Name:\tpostaci\nVmPeak:\t  900000 kB\nVmRSS:\t  123456 kB\nThreads:\t12\n";
        assert_eq!(rss_kb_of(status), 123_456);
        assert_eq!(rss_kb_of("Name:\tx\n"), 0);
    }

    #[test]
    fn proportional_memory_is_read_from_the_rollup_file() {
        let rollup = "55d0-7ffc [rollup]\nRss:              123456 kB\nPss:               98765 kB\nPss_Anon:          50000 kB\n";
        assert_eq!(pss_kb_of(rollup), 98_765);
        assert_eq!(pss_kb_of(""), 0);
    }

    #[test]
    fn this_process_and_its_children_hold_some_memory() {
        assert!(tree_rss_kb(std::process::id()) > 0);
    }
}
