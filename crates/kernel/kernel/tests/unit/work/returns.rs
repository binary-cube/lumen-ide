use super::*;
use std::sync::atomic::AtomicUsize;

/// What the workers send arrives in order, and the window is woken once per batch.
#[test]
fn results_arrive_in_order_and_wake_once_per_batch() {
    let returns: Returns<u32> = Returns::default();
    let woken = Arc::new(AtomicUsize::new(0));
    let count = Arc::clone(&woken);
    let to = returns.to(Arc::new(move || {
        count.fetch_add(1, Ordering::Relaxed);
    }));
    assert!(to.send(1) && to.send(2) && to.send(3));
    assert_eq!(woken.load(Ordering::Relaxed), 1, "one wake for the batch");
    assert_eq!(returns.drain(), [1, 2, 3]);
    assert!(returns.drain().is_empty(), "taken once");
    assert!(to.send(4));
    assert_eq!(woken.load(Ordering::Relaxed), 2, "a new batch wakes again");
    drop(returns);
    assert!(!to.send(5), "the box gone: the worker hears it");
}
