//! The process's clock: deadlines in order, cancelled when dropped, given to their pool, the
//! clock's thread gone with no deadline left.

use super::*;
use std::sync::mpsc;

/// How long a test waits for the clock before calling it stuck.
const PATIENCE: Duration = Duration::from_secs(30);

/// Deadlines come in their order, whatever the order they were set in; each job runs on its
/// pool's thread (named after it), never on the clock's. The pool runs one job at a time, so
/// the jobs run in the order the clock hands them over, even when a slow machine makes them
/// all due at once.
#[test]
fn deadlines_come_in_order_on_their_pools() {
    crate::work::limit("test-timers-order", 1);
    let (tx, rx) = mpsc::channel();
    let mut kept = Vec::new();
    for (delay, label) in [(300, "third"), (100, "first"), (200, "second")] {
        let tx = tx.clone();
        kept.push(after(Duration::from_millis(delay), Work::on("test-timers-order"), move || {
            let thread = std::thread::current().name().map(str::to_owned);
            let _ = tx.send((label, thread));
        }));
    }
    let got: Vec<_> = (0..3).filter_map(|_| rx.recv_timeout(PATIENCE).ok()).collect();
    let labels: Vec<_> = got.iter().map(|g| g.0).collect();
    assert_eq!(labels, ["first", "second", "third"]);
    assert!(got.iter().all(|g| g.1.as_deref() == Some("test-timers-order")), "{got:?}");
}

/// A deadline dropped before it comes never runs; a repeating one runs until dropped.
#[test]
fn a_deadline_dropped_is_cancelled_and_one_repeating_stops() {
    let (tx, rx) = mpsc::channel();
    let gone = tx.clone();
    drop(after(Duration::from_millis(10), Work::on("test-timers-cancel"), move || {
        let _ = gone.send("cancelled");
    }));
    let ticks = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let counted = std::sync::Arc::clone(&ticks);
    let repeating = every(Duration::from_millis(5), Work::on("test-timers-cancel"), move || {
        counted.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    });
    let started = Instant::now();
    crate::eventually::surely(
        "it never repeated",
        (PATIENCE).saturating_sub(started.elapsed()),
        || !(ticks.load(std::sync::atomic::Ordering::SeqCst) < 3),
    );
    drop(repeating);
    // A tick already given to the pool may still land: let it, then nothing more.
    std::thread::sleep(Duration::from_millis(30));
    let stopped = ticks.load(std::sync::atomic::Ordering::SeqCst);
    std::thread::sleep(Duration::from_millis(40));
    assert_eq!(ticks.load(std::sync::atomic::Ordering::SeqCst), stopped, "stopped once dropped");
    assert!(rx.recv_timeout(Duration::from_millis(30)).is_err(), "the dropped one never ran");
    drop(tx);
}

/// With no deadline left, the clock's thread ends (another test's may still wait: then it's
/// alive for that one).
#[test]
fn the_clock_s_thread_ends_with_no_deadline_left() {
    let (tx, rx) = mpsc::channel();
    let _once = after(Duration::from_millis(5), Work::on("test-timers-end"), move || {
        let _ = tx.send(());
    });
    assert!(rx.recv_timeout(PATIENCE).is_ok());
    crate::eventually::surely("the clock's thread never ended", PATIENCE, || !(running()));
}

/// A deadline on a pool of one's own: its job runs on that pool's thread when it comes.
#[test]
fn a_deadline_on_a_pool_of_its_own() {
    let pool = super::super::Pool::new("test-timers-own-pool", 1, Duration::from_secs(1));
    let (tx, rx) = mpsc::channel();
    let _later =
        pool.after(Duration::from_millis(10), super::super::Priority::Background, move || {
            let _ = tx.send(std::thread::current().name().map(str::to_owned));
        });
    assert_eq!(rx.recv_timeout(PATIENCE), Ok(Some("test-timers-own-pool".to_owned())));
}
