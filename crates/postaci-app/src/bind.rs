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

/// The next event a view model sends; None once it is gone. A listener that fell behind skips what it missed and goes
/// on (a plain `recv` loop would stop for good, and a refused password would no longer reach the shell).
pub async fn next_event<T: Clone>(events: &mut tokio::sync::broadcast::Receiver<T>) -> Option<T> {
    loop {
        match events.recv().await {
            Ok(event) => return Some(event),
            Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
            Err(tokio::sync::broadcast::error::RecvError::Closed) => return None,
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
    // Reading the signal subscribes this component to it. The snapshot goes by the model's own count: a parent that heard
    // of the change first may draw this component before its signal has moved.
    version();
    let seen = model.version();
    let cache = use_hook(|| Rc::new(RefCell::new(SnapshotCache::default())));
    cache.borrow_mut().get(seen, || model.snapshot())
}

#[cfg(test)]
mod tests {
    use super::SnapshotCache;
    use std::rc::Rc;

    /// A window and the form in it follow one model. The window hears of a change first and draws the form with it: the
    /// form's text box must not be given its old text back then, as the caret would jump to the end and a letter typed
    /// meanwhile would be lost.
    #[tokio::test]
    async fn a_text_box_is_never_given_its_old_text_back() {
        use dioxus::dioxus_core::{AttributeValue, Mutation};
        use dioxus::prelude::*;
        use postaci_core::model::Model;
        #[component]
        fn Window(model: Model<String>) -> Element {
            let title = super::use_model(&model);
            rsx! { Form { model, title: title.to_string() } }
        }
        #[component]
        fn Form(model: Model<String>, title: String) -> Element {
            let subject = super::use_model(&model);
            rsx! { input { title, value: "{subject}" } }
        }
        let model = Model::new("plan".to_owned());
        let mut dom = VirtualDom::new_with_props(Window, WindowProps { model: model.clone() });
        dom.rebuild_in_place();
        dom.render_immediate_to_vec(); // the listeners start
        model.update(|s| s.push_str("lar"));
        let mut written = Vec::new();
        for _ in 0..4 {
            let _ = tokio::time::timeout(std::time::Duration::from_millis(50), dom.wait_for_work()).await;
            for edit in dom.render_immediate_to_vec().edits {
                if let Mutation::SetAttribute { name: "value", value: AttributeValue::Text(text), .. } = edit {
                    written.push(text);
                }
            }
        }
        assert!(!written.is_empty() && written.iter().all(|w| w == "planlar"), "{written:?}");
    }

    #[tokio::test]
    async fn a_listener_that_fell_behind_still_hears_what_comes_next() {
        let (tx, mut rx) = tokio::sync::broadcast::channel(2);
        for n in 0..5 {
            tx.send(n).unwrap();
        }
        assert_eq!(super::next_event(&mut rx).await, Some(3)); // the oldest kept one
        drop(tx);
        assert_eq!(super::next_event(&mut rx).await, Some(4));
        assert_eq!(super::next_event(&mut rx).await, None);
    }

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
