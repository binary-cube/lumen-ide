//! The pools listed while they live, with what their jobs did.

use super::super::{Cancel, Priority};
use super::*;
use std::time::Instant;

/// How long a test waits for a worker before calling it stuck.
const PATIENCE: Duration = Duration::from_secs(30);

fn listed(name: &str) -> Option<PoolStats> {
    pools().into_iter().find(|p| p.name == name)
}

/// Until `done` holds for the pool named `name` (or stuck).
fn until(name: &str, done: impl Fn(&PoolStats) -> bool) -> PoolStats {
    crate::eventually::Wait::up_to(PATIENCE)
        .every(Duration::from_millis(1))
        .saying(|| format!("the pool, stuck: {:?}", listed(name)))
        .found(|| listed(name).filter(|s| done(s)))
}

/// How long the counted job works: past Windows' clock tick (about 15.6 ms), the step a
/// thread's CPU time is counted by there — a shorter one reads as none.
const BUSY: Duration = Duration::from_millis(40);

/// A pool is listed while it lives and leaves when dropped; its jobs are counted with their
/// time, and one cancelled before it started counts as dropped.
#[test]
fn a_pool_is_listed_while_it_lives_with_what_its_jobs_did() {
    let name = "test-pools-listed";
    let pool = Pool::new(name, 2, Duration::from_millis(50));
    let stats = listed(name).expect("listed once made");
    assert_eq!((stats.limit, stats.jobs, stats.dropped), (2, 0, 0));
    pool.spawn(Priority::Soon, None, || {
        let until = Instant::now() + BUSY;
        while Instant::now() < until {
            std::hint::black_box(0u64);
        }
    });
    let cancel = Cancel::new();
    cancel.cancel();
    pool.spawn(Priority::Background, Some(&cancel), || panic!("cancelled: never runs"));
    let stats = until(name, |s| s.jobs == 1 && s.dropped == 1);
    assert!(stats.longest >= BUSY, "{stats:?}");
    assert!(stats.cpu > Duration::ZERO || crate::cpu::thread_time().is_none(), "{stats:?}");
    drop(pool);
    let started = Instant::now();
    crate::eventually::surely(
        "a dropped pool leaves the list",
        (PATIENCE).saturating_sub(started.elapsed()),
        || listed(name).is_none(),
    );
}

/// The named pools `run` uses are listed and kept: one name, one pool.
#[test]
fn a_named_pool_is_made_once_and_listed() {
    let name = "test-pools-named";
    super::super::run(name, || {});
    super::super::run(name, || {});
    let stats = until(name, |s| s.jobs == 2);
    assert_eq!(pools().iter().filter(|p| p.name == name).count(), 1, "{stats:?}");
}

/// What counting a job costs (its two CPU clock reads, the atomics, the probes off): far
/// below a 1 ms job's 1 % (10 µs).
#[test]
#[ignore = "a measurement"]
fn counting_a_job_costs_little() {
    const N: u32 = 100_000;
    let done = Done::default();
    let started = Instant::now();
    for _ in 0..N {
        let (at, cpu) = (Instant::now(), crate::cpu::thread_time());
        let _timed = crate::probe::time("test", "job");
        let used = cpu.zip(crate::cpu::thread_time()).map(|(a, b)| b.saturating_sub(a));
        done.ran(at.elapsed(), used);
        crate::probe::count("test", "jobs", 1);
    }
    let each = started.elapsed() / N;
    println!("counting a job: {each:?}");
    assert!(each < Duration::from_micros(10));
}

/// A name's declared limit holds: its pool never has more threads.
#[test]
fn a_name_s_declared_limit_holds() {
    let name = "test-pools-limit";
    super::super::limit(name, 1);
    let (release, hold) = std::sync::mpsc::channel::<()>();
    let hold = std::sync::Arc::new(std::sync::Mutex::new(hold));
    for _ in 0..4 {
        let hold = std::sync::Arc::clone(&hold);
        super::super::run(name, move || {
            let _ = hold.lock().map(|h| h.recv_timeout(PATIENCE));
        });
    }
    std::thread::sleep(Duration::from_millis(20));
    let stats = listed(name).expect("listed");
    assert_eq!((stats.limit, stats.workers), (1, 1), "{stats:?}");
    for _ in 0..4 {
        let _ = release.send(());
    }
    until(name, |s| s.jobs == 4);
}

/// Work started in the background goes after the interactive work waiting on its pool.
#[test]
fn work_the_user_waits_for_goes_first() {
    let name = "test-pools-priority";
    super::super::limit(name, 1);
    let (release, hold) = std::sync::mpsc::channel::<()>();
    super::super::run(name, move || {
        let _ = hold.recv_timeout(PATIENCE);
    });
    let order = std::sync::Arc::new(Mutex::new(Vec::new()));
    let (first, second) = (std::sync::Arc::clone(&order), std::sync::Arc::clone(&order));
    super::super::start(super::super::Work::on(name).in_background(), move || {
        first.locked().push("background");
    });
    super::super::start(super::super::Work::on(name), move || second.locked().push("interactive"));
    let _ = release.send(());
    until(name, |s| s.jobs == 3);
    assert_eq!(*order.locked(), ["interactive", "background"]);
}
