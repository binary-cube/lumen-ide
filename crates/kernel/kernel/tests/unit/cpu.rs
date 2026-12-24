use super::*;

/// Work on this thread counts; waiting doesn't.
#[test]
fn a_thread_s_work_counts_and_its_sleep_does_not() {
    let start = thread_time().expect("the system tells a thread's CPU time");
    // Busy until the work shows as 30 ms (a machine busy with other programs gives the thread
    // less of each second: by the clock it may take longer); never counted, the deadline ends it.
    let mut x = 0u64;
    let deadline = std::time::Instant::now() + Duration::from_secs(10);
    let mut worked = Duration::ZERO;
    while worked < Duration::from_millis(30) && std::time::Instant::now() < deadline {
        for _ in 0..10_000 {
            x = std::hint::black_box(x.wrapping_mul(31).wrapping_add(7));
        }
        worked = thread_time().unwrap() - start;
    }
    assert!(worked >= Duration::from_millis(30), "busy: its work counted ({worked:?})");
    let before = thread_time().unwrap();
    std::thread::sleep(Duration::from_millis(60));
    let slept = thread_time().unwrap() - before;
    // Almost nothing: Windows counts a thread's time by its clock's ticks (15.6 ms), so a
    // tick or so may show; far less than the work's.
    assert!(slept < Duration::from_millis(32), "asleep: almost nothing ({slept:?})");
    assert!(slept < worked, "asleep less than at work ({slept:?} of {worked:?})");
}

/// A stopwatch counts its thread's work, not its sleep.
#[test]
fn a_stopwatch_counts_the_work_not_the_wait() {
    let spent = Spent::now();
    std::thread::sleep(Duration::from_millis(60));
    assert!(
        spent.took() < Duration::from_millis(32),
        "asleep: almost nothing ({:?})",
        spent.took()
    );
}
