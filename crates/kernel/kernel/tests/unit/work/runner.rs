use super::*;
use crate::work::Cancel;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

/// The manual runner keeps jobs until told, skips the cancelled, and its clock moves only
/// when the test says.
#[test]
fn the_manual_runner_runs_when_told_and_its_clock_moves_by_hand() {
    let manual = Manual::new();
    let ran = Arc::new(AtomicUsize::new(0));
    let (a, b) = (Arc::clone(&ran), Arc::clone(&ran));
    manual.start(
        Work::on("test"),
        Box::new(move || {
            a.fetch_add(1, Ordering::SeqCst);
        }),
    );
    let cancel = Cancel::new();
    manual.start(
        Work::on("test").cancelled_by(&cancel),
        Box::new(move || {
            b.fetch_add(10, Ordering::SeqCst);
        }),
    );
    cancel.cancel();
    assert_eq!((manual.waiting(), ran.load(Ordering::SeqCst)), (2, 0), "nothing until told");
    assert_eq!(manual.run_all(), 1);
    assert_eq!(ran.load(Ordering::SeqCst), 1, "the cancelled one skipped");
    let at = manual.now();
    assert_eq!(manual.now(), at, "it doesn't move by itself");
    manual.advance(Duration::from_secs(5));
    assert_eq!(manual.now(), at + Duration::from_secs(5));
}

/// A job asked after a delay waits for the manual clock to be moved past it.
#[test]
fn a_delayed_job_waits_for_the_clock() {
    let manual = Manual::new();
    let ran = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&ran);
    let kept = manual.after(
        std::time::Duration::from_millis(300),
        Work::on("test"),
        Box::new(move || {
            counted.fetch_add(1, Ordering::SeqCst);
        }),
    );
    assert!(kept.is_none(), "the manual clock keeps it itself");
    assert_eq!((manual.waiting(), manual.run_all()), (1, 0), "not due yet");
    manual.advance(std::time::Duration::from_millis(299));
    assert_eq!(manual.run_all(), 0);
    manual.advance(std::time::Duration::from_millis(1));
    assert_eq!(manual.run_all(), 1);
    assert_eq!((ran.load(Ordering::SeqCst), manual.waiting()), (1, 0));
}

/// At once: a job runs where it's started, a wait too.
#[test]
fn at_once_runs_where_it_is_started() {
    let ran = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let (a, b) = (std::sync::Arc::clone(&ran), std::sync::Arc::clone(&ran));
    AtOnce.start(
        Work::on("t"),
        Box::new(move || {
            a.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        }),
    );
    let waited = AtOnce.after(
        Duration::from_secs(60),
        Work::on("t"),
        Box::new(move || {
            b.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        }),
    );
    assert!(waited.is_none());
    assert_eq!(ran.load(std::sync::atomic::Ordering::SeqCst), 2);
}

/// Pools of one's own: a job goes to the pool its work names, else to the first.
#[test]
fn a_job_goes_to_the_pool_its_work_names() {
    let reads = super::super::Pool::new("test-reads", 1, super::super::IDLE);
    let blames = super::super::Pool::new("test-blames", 1, super::super::IDLE);
    let runner = OnPools {
        pools: vec![("test-reads", reads), ("test-blames", blames)],
        priority: super::super::Priority::Soon,
    };
    let (tx, rx) = std::sync::mpsc::channel();
    for name in ["test-blames", "elsewhere"] {
        let tx = tx.clone();
        runner.start(
            Work::on(name),
            Box::new(move || {
                let thread = std::thread::current().name().unwrap_or_default().to_owned();
                let _ = tx.send(thread);
            }),
        );
    }
    let mut threads: Vec<String> =
        (0..2).map(|_| rx.recv_timeout(std::time::Duration::from_secs(10)).unwrap()).collect();
    threads.sort();
    assert!(threads[0].starts_with("test-blames"), "{threads:?}");
    assert!(threads[1].starts_with("test-reads"), "the first for one not named: {threads:?}");
}
