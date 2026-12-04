use super::*;
use crate::{Tracked, Write};

#[derive(Default)]
struct Rows {
    count: Tracked<usize>,
}

impl Model for Rows {
    type Message = usize;
    const NAME: &'static str = "test-rows";

    fn apply(&mut self, message: usize, write: &mut Write) {
        self.count.set(write, message);
    }
}

/// A service and a view share one store: what one sends the other reads after the drain.
#[test]
fn a_service_and_a_view_share_one_store() {
    let service = Shared::new(Rows::default());
    let view = service.clone();
    view.send(3);
    assert!(service.drain().changed);
    assert_eq!(view.read(|s| *s.model().count.get()), 3);
}

/// A store written from another thread than its owner's is found by the tests.
#[test]
#[should_panic(expected = "store written from another thread")]
fn a_store_written_from_another_thread_is_a_bug() {
    let shared = Shared::new(Rows::default());
    shared.drain();
    let elsewhere = shared;
    #[allow(clippy::disallowed_methods)] // The test's other thread: what the check finds.
    let written = std::thread::spawn(move || elsewhere.send(1)).join();
    if let Err(panic) = written {
        std::panic::resume_unwind(panic);
    }
}

/// Each part reading the store is woken when something arrives, until it lets go.
#[test]
fn each_reader_is_woken_until_it_lets_go() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let shared = Shared::new(Rows::default());
    let woken = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&woken);
    let subscription = shared.add_waker(Arc::new(move || {
        counted.fetch_add(1, Ordering::Relaxed);
    }));
    shared.inbox().send(1);
    assert_eq!(woken.load(Ordering::Relaxed), 1);
    drop(subscription);
    shared.inbox().send(2);
    assert_eq!(woken.load(Ordering::Relaxed), 1, "let go: not woken");
}
