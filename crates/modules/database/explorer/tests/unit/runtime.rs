use super::*;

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
    let runtime = Runtime::new(move |job| kept.lock().unwrap().push(job), move || at);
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
