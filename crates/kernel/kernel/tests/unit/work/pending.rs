//! A result made on a worker, taken once by a poll; the app woken when it's ready; the last
//! start wins; a job that panics ends the wait.

use super::*;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

/// How long a test waits for a worker before calling it stuck.
const PATIENCE: Duration = Duration::from_secs(30);

/// The result once the wait ends (`None`: it ended without one).
fn ended<T: Send + 'static>(pending: &mut Pending<T>) -> Option<T> {
    crate::eventually::Wait::up_to(PATIENCE)
        .every(Duration::from_millis(1))
        .for_("the wait to end")
        .found(|| match pending.take() {
            Some(value) => Some(Some(value)),
            None => (!pending.is_busy()).then_some(None),
        })
}

#[test]
fn a_result_is_taken_once_and_wakes_the_app() {
    let woken = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&woken);
    let wake: Wake = Arc::new(move || {
        counter.fetch_add(1, Ordering::SeqCst);
    });
    let mut pending = Pending::default();
    pending.set_waker(&Some(wake));
    assert!(pending.take().is_none(), "nothing started");
    pending.start("test-pending", || 42);
    assert_eq!(ended(&mut pending), Some(42));
    assert!(pending.take().is_none() && !pending.is_busy(), "once");
    let started = Instant::now();
    crate::eventually::until((PATIENCE).saturating_sub(started.elapsed()), || {
        !(woken.load(Ordering::SeqCst) == 0)
    });
    assert_eq!(woken.load(Ordering::SeqCst), 1, "woken when it was ready");
}

/// A start over another: only the newer's result is taken, the older's dropped.
#[test]
fn the_last_start_wins() {
    let (release, hold) = std::sync::mpsc::channel::<()>();
    let mut pending = Pending::default();
    pending.start("test-pending-last", move || {
        let _ = hold.recv_timeout(PATIENCE);
        "first"
    });
    pending.start("test-pending-last", || "second");
    let _ = release.send(());
    assert_eq!(ended(&mut pending), Some("second"));
    std::thread::sleep(Duration::from_millis(20));
    assert!(pending.take().is_none(), "the older one's result never comes");
}

/// A job that panics: the wait ends, with nothing.
#[test]
fn a_job_that_panics_ends_the_wait() {
    let mut pending: Pending<u32> = Pending::default();
    pending.start("test-pending-panic", || panic!("on purpose"));
    assert_eq!(ended(&mut pending), None);
    assert!(!pending.is_busy());
}

/// How a wait ended: a result, or a job gone without one (told apart from a result).
#[test]
fn finished_tells_a_result_from_a_job_gone_without_one() {
    let mut pending: Pending<u32> = Pending::default();
    assert!(pending.finished().is_none(), "nothing started");
    pending.start("test-pending-finished", || 7);
    let got = crate::eventually::Wait::up_to(PATIENCE)
        .every(Duration::from_millis(1))
        .for_("the end")
        .found(|| pending.finished());
    assert_eq!(got, Some(7));
    pending.start("test-pending-finished", || panic!("on purpose"));
    let got = crate::eventually::Wait::up_to(PATIENCE)
        .every(Duration::from_millis(1))
        .for_("the end")
        .found(|| pending.finished());
    assert_eq!(got, None, "gone without a result");
}

/// A job gone without a result (it panicked) still wakes whoever waits, and its wait ends.
#[test]
fn a_job_gone_without_a_result_still_wakes() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let woken = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&woken);
    let mut pending: Pending<u32> = Pending::default();
    pending.set_waker(&Some(Arc::new(move || {
        counted.fetch_add(1, Ordering::SeqCst);
    })));
    pending.start("test-pending-falls", || std::panic::panic_any("fell"));
    let started = std::time::Instant::now();
    while woken.load(Ordering::SeqCst) == 0 {
        assert!(started.elapsed() < std::time::Duration::from_secs(30), "never woken");
        std::thread::yield_now();
    }
    assert_eq!(pending.finished(), Some(None), "ended without a result");
}

/// A job kept (a write) runs even when nobody waits for it any more: replaced and dropped,
/// only its result is let go.
#[test]
fn a_kept_job_runs_when_nobody_waits_any_more() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let pool = "test-pending-kept";
    super::super::limit(pool, 1);
    let ran = Arc::new(AtomicUsize::new(0));
    let (release, hold) = std::sync::mpsc::channel::<()>();
    let mut blocker: Pending<()> = Pending::default();
    blocker.start_kept(pool, move || {
        let _ = hold.recv_timeout(std::time::Duration::from_secs(30));
    });
    let counted = Arc::clone(&ran);
    let mut write: Pending<()> = Pending::default();
    write.start_kept(pool, move || {
        counted.fetch_add(1, Ordering::SeqCst);
    });
    // Nobody waits any more, the write not begun yet (its pool busy).
    drop(write);
    let _ = release.send(());
    let started = std::time::Instant::now();
    while ran.load(Ordering::SeqCst) == 0 {
        assert!(started.elapsed() < std::time::Duration::from_secs(30), "never ran");
        std::thread::yield_now();
    }
}

/// A wait for at most a while: what isn't done in time stays waited for; what ends is taken.
#[test]
fn a_wait_takes_what_ends_in_time() {
    let mut pending = Pending::default();
    assert!(pending.wait(Duration::from_millis(1)).is_none(), "nothing started");
    let (go, gate) = std::sync::mpsc::channel::<()>();
    pending.start_kept("test-pending-wait", move || {
        let _ = gate.recv();
        7
    });
    assert!(pending.wait(Duration::from_millis(20)).is_none(), "not done yet");
    assert!(pending.is_busy());
    let _ = go.send(());
    assert_eq!(pending.wait(PATIENCE), Some(Some(7)));
    assert!(!pending.is_busy());
}

/// A job on a pool of the caller's own (its limit its own): taken as any other.
#[test]
fn a_job_runs_on_a_pool_of_its_own() {
    let own = Pool::new("test-pending-own", 1, crate::work::IDLE);
    let mut pending = Pending::default();
    pending.start_on((&own, Priority::Soon), || "made");
    assert_eq!(ended(&mut pending), Some("made"));
}
