//! `postaci mcp` as an agent starts it: the real program, without a display and without a session bus.
#![cfg(target_os = "linux")]

use std::io::Write;
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};

fn mcp(input: &str) -> Output {
    let home = std::env::temp_dir().join(format!("postaci-mcp-test-{}-{}", std::process::id(), input.len()));
    let mut child = Command::new(env!("CARGO_BIN_EXE_postaci"))
        .arg("mcp")
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .env("DBUS_SESSION_BUS_ADDRESS", "unix:path=/nonexistent/bus")
        .env("POSTACI_HOME", &home)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // Written and closed: the end of the input ends the program.
    let _ = child.stdin.take().unwrap().write_all(input.as_bytes());
    let started = Instant::now();
    while child.try_wait().unwrap().is_none() {
        if started.elapsed() > Duration::from_secs(20) {
            child.kill().unwrap();
            panic!("still running after its input ended");
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(!home.exists(), "it keeps nothing");
    child.wait_with_output().unwrap()
}

#[test]
fn it_opens_no_window_and_ends_with_its_input() {
    let out = mcp("");
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    assert!(out.stdout.is_empty() && out.stderr.is_empty());
}

#[test]
fn it_answers_line_by_line_and_says_when_there_is_no_session() {
    let out = mcp(concat!(
        r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"t","version":"1"}}}"#, "\n",
        r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#, "\n\n",
        r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"list_events","arguments":{"start":"2026-12-22","end":"2026-12-23"}}}"#, "\n",
    ));
    assert!(out.status.success());
    let text = String::from_utf8(out.stdout).unwrap();
    let lines: Vec<serde_json::Value> = text.lines().map(|l| serde_json::from_str(l).unwrap()).collect();
    assert_eq!(lines.len(), 2, "{text}");
    assert_eq!(lines[0]["result"]["serverInfo"]["name"], "postaci");
    assert_eq!(lines[1]["result"]["isError"], true);
    assert!(lines[1]["result"]["content"][0]["text"].as_str().unwrap().contains("no desktop session bus"));
}
