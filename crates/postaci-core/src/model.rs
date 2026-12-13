//! Shared view model state that the interface watches.

use std::sync::{Arc, Mutex, MutexGuard};
use tokio::sync::watch;

/// A view model's state, shared by the view model and the interface: the view model changes it with [`update`],
/// the interface reads it and waits on [`subscribe`] for the next change. The lock is never held across an await.
///
/// [`update`]: Model::update
/// [`subscribe`]: Model::subscribe
pub struct Model<S> {
    state: Arc<Mutex<S>>,
    changes: Arc<watch::Sender<u64>>,
}

impl<S> Clone for Model<S> {
    fn clone(&self) -> Self {
        Model { state: self.state.clone(), changes: self.changes.clone() }
    }
}

impl<S> Model<S> {
    pub fn new(state: S) -> Model<S> {
        Model { state: Arc::new(Mutex::new(state)), changes: Arc::new(watch::Sender::new(0)) }
    }

    fn lock(&self) -> MutexGuard<'_, S> {
        // A panic while changing the state leaves it as it was then; showing that beats taking the app down.
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn read<R>(&self, f: impl FnOnce(&S) -> R) -> R {
        f(&self.lock())
    }

    pub fn snapshot(&self) -> S
    where
        S: Clone,
    {
        self.lock().clone()
    }

    /// Changes the state and tells the subscribers.
    pub fn update<R>(&self, f: impl FnOnce(&mut S) -> R) -> R {
        let result = f(&mut self.lock());
        self.changes.send_modify(|n| *n = n.wrapping_add(1));
        result
    }

    /// Wakes on every [`update`](Model::update) after this call.
    pub fn subscribe(&self) -> watch::Receiver<u64> {
        self.changes.subscribe()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone, Default)]
    struct Counter {
        value: u32,
    }

    #[tokio::test]
    async fn model_update_notifies_subscribers() {
        let model = Model::new(Counter::default());
        let mut changes = model.subscribe();
        model.update(|s| s.value = 7);
        changes.changed().await.unwrap();
        assert_eq!(model.read(|s| s.value), 7);
        assert_eq!(model.snapshot().value, 7);
        let other = model.clone();
        other.update(|s| s.value += 1);
        assert!(changes.has_changed().unwrap());
        assert_eq!(model.read(|s| s.value), 8);
    }

    #[test]
    fn model_read_does_not_notify() {
        let model = Model::new(Counter { value: 1 });
        let changes = model.subscribe();
        assert_eq!(model.read(|s| s.value), 1);
        let _ = model.snapshot();
        assert!(!changes.has_changed().unwrap());
    }
}
