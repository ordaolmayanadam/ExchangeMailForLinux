//! Instant new mail (C# `MailboxWatcher`): an EWS streaming subscription kept open so changes arrive within seconds
//! instead of at the next poll. It reconnects when the server closes the connection, subscribes again when the
//! subscription is lost and backs off while the server cannot be reached; the regular poll keeps working the whole
//! time as a safety net.

use crate::diagnostics;
use crate::error_text::kind;
use postaci_ews::model::MailboxEvent;
use postaci_ews::{EwsClient, EwsError};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::Notify;
use tokio::task::JoinHandle;

/// Exchange closes a streaming connection after this many minutes; the watcher connects again right away.
pub const CONNECTION_MINUTES: i32 = 10;
pub const FIRST_RETRY_DELAY: Duration = Duration::from_secs(15);
pub const MAX_RETRY_DELAY: Duration = Duration::from_secs(5 * 60);

/// The watcher at work; dropping it stops it.
pub struct MailboxWatcher {
    task: JoinHandle<()>,
    wake: Arc<Notify>,
    connected: Arc<AtomicBool>,
}

impl MailboxWatcher {
    /// Starts watching. `on_events` gets each batch of changes; an empty batch after a reconnect means changes may
    /// have been missed while disconnected, so the listener should check anyway.
    pub fn start(client: EwsClient, on_events: impl Fn(Vec<MailboxEvent>) + Send + Sync + 'static) -> MailboxWatcher {
        let wake = Arc::new(Notify::new());
        let connected = Arc::new(AtomicBool::new(false));
        let task = tokio::spawn(run(client, Arc::new(on_events), wake.clone(), connected.clone()));
        MailboxWatcher { task, wake, connected }
    }

    /// The network came back or the computer woke up: connects again now instead of after the back-off, and drops a
    /// connection that may have died during sleep.
    pub fn wake(&self) {
        self.wake.notify_one();
    }

    pub fn is_connected(&self) -> bool {
        self.connected.load(Ordering::SeqCst)
    }

    /// It gave up for good (the password was refused); signing in again starts a new one.
    pub fn is_stopped(&self) -> bool {
        self.task.is_finished()
    }
}

impl Drop for MailboxWatcher {
    fn drop(&mut self) {
        self.task.abort();
    }
}

async fn run(client: EwsClient, on_events: Arc<dyn Fn(Vec<MailboxEvent>) + Send + Sync>, wake: Arc<Notify>, connected: Arc<AtomicBool>) {
    let mut delay = FIRST_RETRY_DELAY;
    let mut had_outage = false;
    loop {
        let mut subscribed = false;
        let round = async {
            let subscription = client.subscribe_to_streaming().await?;
            subscribed = true;
            connected.store(true, Ordering::SeqCst);
            diagnostics::log("Streaming notifications connected", "");
            if had_outage {
                on_events(Vec::new());
            }
            loop {
                let events = on_events.clone();
                client.receive_streaming_events(&subscription, CONNECTION_MINUTES, move |batch| events(batch)).await?;
            }
            #[allow(unreachable_code)]
            Ok::<(), EwsError>(())
        };
        let mut woken = false;
        tokio::select! {
            result = round => match result {
                // The password was refused: trying again could lock the account.
                Err(EwsError::PasswordRefused) => {
                    diagnostics::log("Streaming notifications stopped", "PasswordRefused");
                    break;
                }
                // Lost subscription, server restart, network, or a proxy that cuts long requests: again later.
                Err(e) => diagnostics::log("Streaming notifications (retrying)", &kind(&e)),
                Ok(()) => {}
            },
            _ = wake.notified() => woken = true,
        }
        if subscribed {
            delay = FIRST_RETRY_DELAY;
        }
        connected.store(false, Ordering::SeqCst);
        had_outage = true;
        if !woken {
            tokio::select! {
                _ = tokio::time::sleep(delay) => delay = (delay * 2).min(MAX_RETRY_DELAY),
                _ = wake.notified() => woken = true,
            }
        }
        if woken {
            diagnostics::log("Streaming notifications: reconnecting now", "");
            delay = FIRST_RETRY_DELAY;
        }
    }
    connected.store(false, Ordering::SeqCst);
}

#[cfg(test)]
mod tests {
    use super::*;
    use postaci_ews::fake::{ok_body, FakeEwsServer, FakeReply};
    use postaci_ews::model::MailboxEventKind;
    use std::sync::{Arc, Mutex};
    use tokio::time::Instant;

    fn subscribe_failed() -> String {
        r#"<m:SubscribeResponse><m:ResponseMessages><m:SubscribeResponseMessage ResponseClass="Error"><m:MessageText>yok</m:MessageText><m:ResponseCode>ErrorInvalidSubscription</m:ResponseCode></m:SubscribeResponseMessage></m:ResponseMessages></m:SubscribeResponse>"#.to_owned()
    }

    fn subscribed() -> String {
        ok_body("Subscribe", "<m:SubscriptionId>SUB1</m:SubscriptionId><m:Watermark>W</m:Watermark>")
    }

    fn new_mail_batch() -> Vec<u8> {
        let body = ok_body(
            "GetStreamingEvents",
            r#"<m:Notifications><t:Notification><t:SubscriptionId>SUB1</t:SubscriptionId><t:NewMailEvent><t:TimeStamp>2026-10-20T09:00:00Z</t:TimeStamp><t:ItemId Id="N1" /><t:ParentFolderId Id="INBOX" /></t:NewMailEvent></t:Notification></m:Notifications><m:ConnectionStatus>OK</m:ConnectionStatus>"#,
        );
        postaci_ews::fake::envelope(&body).into_bytes()
    }

    #[tokio::test(start_paused = true)]
    async fn the_watcher_backs_off_from_15_seconds_to_5_minutes() {
        let server = FakeEwsServer::new();
        let times: Arc<Mutex<Vec<Instant>>> = Arc::default();
        for _ in 0..8 {
            let times = times.clone();
            server.on_fn("Subscribe", move |_| {
                times.lock().unwrap().push(Instant::now());
                subscribe_failed()
            });
        }
        let watcher = MailboxWatcher::start(server.client(), |_| {});
        tokio::time::sleep(Duration::from_secs(1200)).await;

        let times = times.lock().unwrap();
        let gaps: Vec<u64> = times.windows(2).map(|w| (w[1] - w[0]).as_secs()).collect();
        assert_eq!(gaps, [15, 30, 60, 120, 240, 300, 300]);
        assert!(!watcher.is_connected());
    }

    #[tokio::test(start_paused = true)]
    async fn changes_arrive_and_a_reconnect_reports_an_empty_batch() {
        let server = FakeEwsServer::new();
        server.on("Subscribe", &subscribed()).on_stream("GetStreamingEvents", 200, vec![new_mail_batch()]).on("Subscribe", &subscribed());
        let batches: Arc<Mutex<Vec<Vec<MailboxEvent>>>> = Arc::default();
        let seen = batches.clone();
        let _watcher = MailboxWatcher::start(server.client(), move |events| seen.lock().unwrap().push(events));
        tokio::time::sleep(Duration::from_secs(20)).await;

        let batches = batches.lock().unwrap();
        assert_eq!(batches[0].len(), 1);
        assert_eq!(batches[0][0].kind, MailboxEventKind::NewMail);
        // The second connection failed; after the wait it subscribed again and said changes may have been missed.
        assert!(batches[1].is_empty());
        assert_eq!(server.operations().iter().filter(|o| *o == "Subscribe").count(), 2);
    }

    #[tokio::test(start_paused = true)]
    async fn waking_connects_again_at_once() {
        let server = FakeEwsServer::new();
        server.on("Subscribe", &subscribe_failed()).on("Subscribe", &subscribed());
        let watcher = MailboxWatcher::start(server.client(), |_| {});
        tokio::time::sleep(Duration::from_secs(1)).await;
        assert_eq!(server.operations().iter().filter(|o| *o == "Subscribe").count(), 1);
        watcher.wake();
        tokio::time::sleep(Duration::from_millis(10)).await;
        assert_eq!(server.operations().iter().filter(|o| *o == "Subscribe").count(), 2);
    }

    #[tokio::test(start_paused = true)]
    async fn a_refused_password_stops_the_watcher() {
        let server = FakeEwsServer::new();
        server.on_reply("Subscribe", FakeReply::Status(401, String::new()));
        let watcher = MailboxWatcher::start(server.client(), |_| {});
        tokio::time::sleep(Duration::from_secs(3600)).await;
        assert_eq!(server.operations().iter().filter(|o| *o == "Subscribe").count(), 1); // trying again could lock the account
        assert!(watcher.is_stopped());
    }
}
