use super::*;
use std::time::{Duration, UNIX_EPOCH};

#[test]
fn the_output_s_clock_reads_as_a_date_and_a_time() {
    assert_eq!(utc_text(UNIX_EPOCH), "1970-01-01 00:00:00.000");
    let at = UNIX_EPOCH + Duration::from_millis(1_793_440_823_698);
    assert_eq!(utc_text(at), "2026-10-31 10:00:23.698");
    let leap = UNIX_EPOCH + Duration::from_secs(951_782_400);
    assert_eq!(utc_text(leap), "2000-02-29 00:00:00.000");
}

/// The app's clock is the local time of day: the same shape, its milliseconds kept (the
/// offset is the machine's).
#[test]
fn the_app_s_clock_is_the_local_time() {
    let at = UNIX_EPOCH + Duration::from_millis(1_793_440_823_698);
    let local = clock_text(at);
    assert_eq!(local.len(), "2026-10-31 10:00:23.698".len(), "{local}");
    assert!(local.ends_with(":23.698"), "{local}");
    let offset = chrono::Local::now().offset().local_minus_utc();
    if offset == 0 {
        assert_eq!(local, utc_text(at));
    }
}

/// Each project's consoles run on their own pool: one whose every worker is busy (a
/// project's long queries) never keeps another's job waiting.
#[test]
fn each_runtime_has_its_own_pool() {
    use std::sync::mpsc;
    let (busy, other) = (Runtime::pool(), Runtime::pool());
    let (release, held) = mpsc::channel::<()>();
    let held = std::sync::Arc::new(std::sync::Mutex::new(held));
    for _ in 0..kernel::work::default_limit() + 1 {
        let held = std::sync::Arc::clone(&held);
        busy.spawn(move || {
            let _ = held.lock().map(|h| h.recv_timeout(std::time::Duration::from_secs(10)));
        });
    }
    let (done, ran) = mpsc::channel();
    other.spawn(move || done.send(()).unwrap());
    let ran = ran.recv_timeout(std::time::Duration::from_secs(5));
    for _ in 0..kernel::work::default_limit() + 1 {
        let _ = release.send(());
    }
    assert!(ran.is_ok(), "another project's job waited for this one's pool");
}

/// As the framework's runner: a job runs where the runtime's do (here: when the test says),
/// one cancelled before it begins doesn't, a delayed one is queued at once (no clock of its
/// own), the time is the runtime's.
#[test]
fn the_runtime_is_the_framework_s_runner() {
    use kernel::work::{Cancel, Runner, Work};
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicUsize, Ordering};
    let queued: Arc<Mutex<Vec<Job>>> = Arc::default();
    let kept = Arc::clone(&queued);
    let at = Instant::now();
    let runtime = Runtime::new(move |job| kept.lock().unwrap().push(job), move || at, String::new);
    let ran = Arc::new(AtomicUsize::new(0));
    let counted = |n: usize| {
        let ran = Arc::clone(&ran);
        Box::new(move || {
            ran.fetch_add(n, Ordering::SeqCst);
        }) as kernel::work::Job
    };
    let cancel = Cancel::new();
    runtime.start(Work::on("test"), counted(1));
    runtime.start(Work::on("test").cancelled_by(&cancel), counted(10));
    let delayed = runtime.after(std::time::Duration::from_secs(60), Work::on("test"), counted(100));
    assert!(delayed.is_none(), "no clock of its own: queued at once");
    cancel.cancel();
    let jobs: Vec<Job> = std::mem::take(&mut *queued.lock().unwrap());
    assert_eq!(jobs.len(), 3);
    for job in jobs {
        job();
    }
    assert_eq!(ran.load(Ordering::SeqCst), 101, "the cancelled one skipped");
    assert_eq!(Runner::now(&runtime), at);
}
