//! Authenticated connections kept per host (scheme + host + port), at most six of them, as a browser does.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use tokio::sync::Semaphore;

use super::auth::Scheme;
use super::conn::Conn;

pub(crate) const MAX_PER_HOST: usize = 6;

struct Host {
    idle: Vec<Conn>,
    /// One permit per connection in use; a request holds one from before it takes a connection until it
    /// gives the connection back (or drops it).
    permits: Arc<Semaphore>,
    /// What the server asked for the first time: later connections start with it instead of a probe.
    scheme: Option<Scheme>,
    /// Until one handshake to the host has worked, handshakes go one at a time: a wrong password is then tried once,
    /// not once per request that started together.
    auth_gate: Arc<Semaphore>,
    authenticated: bool,
}

#[derive(Default)]
pub(crate) struct Pool {
    hosts: Mutex<HashMap<String, Host>>,
}

impl Pool {
    fn with<R>(&self, origin: &str, f: impl FnOnce(&mut Host) -> R) -> R {
        let mut hosts = self.hosts.lock().unwrap_or_else(|e| e.into_inner());
        let host = hosts.entry(origin.to_owned()).or_insert_with(|| Host {
            idle: Vec::new(),
            permits: Arc::new(Semaphore::new(MAX_PER_HOST)),
            scheme: None,
            auth_gate: Arc::new(Semaphore::new(1)),
            authenticated: false,
        });
        f(host)
    }

    pub(crate) fn permits(&self, origin: &str) -> Arc<Semaphore> {
        self.with(origin, |h| h.permits.clone())
    }

    /// The most recently used connection that is still usable; the others that are not are dropped.
    pub(crate) fn take_idle(&self, origin: &str) -> Option<Conn> {
        self.with(origin, |h| {
            h.idle.retain(Conn::is_usable);
            h.idle.pop()
        })
    }

    pub(crate) fn put_idle(&self, origin: &str, conn: Conn) {
        self.with(origin, |h| h.idle.push(conn));
    }

    /// The gate a new handshake waits at, while no handshake to the host has worked yet.
    pub(crate) fn auth_gate(&self, origin: &str) -> Option<Arc<Semaphore>> {
        self.with(origin, |h| (!h.authenticated).then(|| h.auth_gate.clone()))
    }

    pub(crate) fn is_authenticated(&self, origin: &str) -> bool {
        self.with(origin, |h| h.authenticated)
    }

    pub(crate) fn set_authenticated(&self, origin: &str) {
        self.with(origin, |h| h.authenticated = true);
    }

    pub(crate) fn scheme(&self, origin: &str) -> Option<Scheme> {
        self.with(origin, |h| h.scheme)
    }

    pub(crate) fn set_scheme(&self, origin: &str, scheme: Scheme) {
        self.with(origin, |h| h.scheme = Some(scheme));
    }
}
