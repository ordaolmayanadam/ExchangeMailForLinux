//! Components follow the core's view models: a `Model<S>` counts its changes, and a component that reads one through
//! [`use_model`] is drawn again whenever the count moves.

use dioxus::prelude::*;
use postaci_core::model::Model;
use std::cell::RefCell;
use std::rc::Rc;

/// The last snapshot of a model and the change count it was taken at: drawing again without a change (a scroll, a
/// hover) reuses it instead of copying the whole state.
pub struct SnapshotCache<S> {
    last: Option<(u64, Rc<S>)>,
}

impl<S> Default for SnapshotCache<S> {
    fn default() -> Self {
        SnapshotCache { last: None }
    }
}

impl<S> SnapshotCache<S> {
    pub fn get(&mut self, version: u64, take: impl FnOnce() -> S) -> Rc<S> {
        match &self.last {
            Some((seen, s)) if *seen == version => s.clone(),
            _ => {
                let s = Rc::new(take());
                self.last = Some((version, s.clone()));
                s
            }
        }
    }
}

/// The model's state as it is now; the component is drawn again on every change.
pub fn use_model<S: Clone + Send + Sync + 'static>(model: &Model<S>) -> Rc<S> {
    let mut version = use_signal(|| 0u64);
    let watched = model.clone();
    use_hook(move || {
        let mut changes = watched.subscribe();
        spawn(async move {
            while changes.changed().await.is_ok() {
                let v = *changes.borrow_and_update();
                version.set(v);
            }
        });
    });
    // Reading the signal subscribes this component to it.
    let seen = version();
    let cache = use_hook(|| Rc::new(RefCell::new(SnapshotCache::default())));
    cache.borrow_mut().get(seen, || model.snapshot())
}

#[cfg(test)]
mod tests {
    use super::SnapshotCache;
    use std::rc::Rc;

    #[test]
    fn a_snapshot_is_taken_again_only_when_the_model_changed() {
        let mut cache = SnapshotCache::default();
        let mut taken = 0;
        let a = cache.get(3, || {
            taken += 1;
            vec![1, 2, 3]
        });
        let b = cache.get(3, || {
            taken += 1;
            vec![9]
        });
        assert!(Rc::ptr_eq(&a, &b));
        let c = cache.get(4, || {
            taken += 1;
            vec![4]
        });
        assert_eq!(*c, vec![4]);
        assert_eq!(taken, 2);
    }
}
