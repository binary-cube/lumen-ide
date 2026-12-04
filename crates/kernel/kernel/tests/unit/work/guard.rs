use super::super::{Kind, Pool};
use super::*;
use std::sync::mpsc;

/// How long a test waits for a worker before calling it stuck.
const PATIENCE: Duration = Duration::from_secs(30);

/// What the pools told, for the tests (the listener is the process's: set once, the same).
static HEARD: Mutex<Vec<Told>> = Mutex::new(Vec::new());

fn listen() {
    when_told(|told| HEARD.locked().push(told));
}

fn heard(pool: &str) -> Vec<Told> {
    HEARD
        .locked()
        .iter()
        .filter(|t| match t {
            Told::Stuck { pool: p, .. }
            | Told::NowTooLong { pool: p, .. }
            | Told::NoThread { pool: p } => *p == pool,
            Told::Over(_) => false,
        })
        .cloned()
        .collect()
}

/// A pool of one thread stuck in a job, a job waiting behind it: told stuck once, lent a spare
/// thread, and the job behind runs; once nothing is stuck, the spare is given back.
#[test]
fn a_blocked_pool_is_told_and_lent_a_spare_thread() {
    listen();
    let name = "test-guard-blocked";
    let pool = Pool::new(name, 1, Duration::from_millis(50));
    let (release, hold) = mpsc::channel::<()>();
    pool.spawn(Priority::Soon, None, move || {
        let _ = hold.recv_timeout(PATIENCE);
    });
    let started = Instant::now();
    crate::eventually::surely(
        "the condition",
        (PATIENCE).saturating_sub(started.elapsed()),
        || pool.running(),
    );
    let (behind, ran) = mpsc::channel();
    pool.spawn(Priority::Soon, None, move || {
        let _ = behind.send(());
    });
    // Looked at past its threshold (as the clock's look would, later).
    let later = Instant::now() + Kind::OPERATIONAL_STUCK + Duration::from_secs(1);
    assert!(pool.guard(later));
    assert!(ran.recv_timeout(PATIENCE).is_ok(), "the job behind ran on the spare thread");
    let told = heard(name);
    assert!(matches!(told.first(), Some(Told::Stuck { lent: true, .. })), "{told:?}");
    let _ = release.send(());
    let started = Instant::now();
    crate::eventually::surely(
        "the condition",
        (PATIENCE).saturating_sub(started.elapsed()),
        || !(pool.running()),
    );
    assert!(!pool.guard(Instant::now()), "nothing runs: the looks may stop");
    assert_eq!(pool.lock().spare, 0, "the spare given back");
}

/// A long-running pool's job is never called stuck.
#[test]
fn a_long_pool_s_job_is_never_stuck() {
    listen();
    let name = "test-guard-long";
    let pool = Pool::new(name, 1, Duration::from_millis(50));
    pool.set_kind(Kind::Long);
    let (release, hold) = mpsc::channel::<()>();
    pool.spawn(Priority::Background, None, move || {
        let _ = hold.recv_timeout(PATIENCE);
    });
    let started = Instant::now();
    crate::eventually::surely(
        "the condition",
        (PATIENCE).saturating_sub(started.elapsed()),
        || pool.running(),
    );
    assert!(pool.guard(Instant::now() + Duration::from_secs(3600)));
    assert!(heard(name).is_empty(), "a long job isn't stuck");
    let _ = release.send(());
}

/// A job asked at `Now` that takes long is told (once for its pool).
#[test]
fn a_long_job_at_now_is_told() {
    listen();
    let name = "test-guard-now";
    let pool = Pool::new(name, 1, Duration::from_millis(50));
    let (done, ended) = mpsc::channel();
    pool.spawn(Priority::Now, None, move || {
        std::thread::sleep(NOW_MOST + Duration::from_millis(50));
        let _ = done.send(());
    });
    assert!(ended.recv_timeout(PATIENCE).is_ok());
    crate::eventually::surely("never told", PATIENCE, || !heard(name).is_empty());
    assert!(matches!(heard(name)[0], Told::NowTooLong { .. }));
}
