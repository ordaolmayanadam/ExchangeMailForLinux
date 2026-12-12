//! Components follow the core's view models: a `Model<S>` counts its changes, and a component that reads one through
//! [`use_model`] is drawn again whenever the count moves.

use dioxus::prelude::*;
use postaci_core::model::Model;

/// The model's state as it is now; the component is drawn again on every change.
pub fn use_model<S: Clone + Send + Sync + 'static>(model: &Model<S>) -> S {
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
    let _ = version();
    model.snapshot()
}
