use super::*;
use std::sync::atomic::{AtomicUsize, Ordering};

fn counting() -> (Wake, Arc<AtomicUsize>) {
    let count = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&count);
    (Arc::new(move || _ = counter.fetch_add(1, Ordering::SeqCst)), count)
}

/// Empty, a wake does nothing; a waker handed out before one was set wakes it once it is.
#[test]
fn a_waker_handed_out_early_wakes_the_one_set_later() {
    let slot = WakeSlot::default();
    let early = slot.waker();
    early();
    assert!(!slot.is_set());
    let (wake, count) = counting();
    slot.set(Some(&wake));
    early();
    slot.wake();
    assert_eq!(count.load(Ordering::SeqCst), 2);
}

/// The latest waker given wins (another window); `None` keeps it.
#[test]
fn the_latest_waker_wins() {
    let slot = WakeSlot::default();
    let (first, firsts) = counting();
    let (second, seconds) = counting();
    slot.set(Some(&first));
    slot.set(Some(&second));
    slot.set(None);
    slot.wake();
    assert_eq!((firsts.load(Ordering::SeqCst), seconds.load(Ordering::SeqCst)), (0, 1));
}

/// A waker that sets the slot again doesn't deadlock: the wake runs after the lock is let go.
#[test]
fn a_wake_runs_outside_the_lock() {
    let slot = WakeSlot::default();
    let inner = slot.clone();
    let again: Wake = Arc::new(move || inner.set(None));
    slot.set(Some(&again));
    slot.wake();
}
