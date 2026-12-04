use super::*;
use extensions::ModuleSelection;

/// Runs the test `name` of this binary alone, in a process of its own (`EDITOR_TEST_ALONE`
/// set there): what a module keeps in memory is the process's (PHP's stubs are one static),
/// and the tests running beside it in this one load it meanwhile. `true` in that process:
/// the caller does the test's work.
pub(crate) fn alone(name: &str) -> bool {
    if std::env::var_os("EDITOR_TEST_ALONE").is_some() {
        return true;
    }
    let status = std::process::Command::new(std::env::current_exe().unwrap())
        .args([name, "--exact", "--test-threads=1", "--nocapture"])
        .env("EDITOR_TEST_ALONE", "1")
        .status()
        .unwrap();
    assert!(status.success(), "{name}, alone: {status}");
    false
}

/// The release thread's wait (`startup` mode) when the manager was stopped just before it
/// cleared the flag (the stop's wake gone with it): it ends at once rather than waiting for
/// a wake that never comes; a change of mode wakes it to look again.
#[test]
fn a_stop_just_before_the_wait_ends_it_at_once() {
    use std::sync::atomic::{AtomicBool, Ordering};
    let signal = Arc::new((Mutex::new(true), Condvar::new()));
    let started = std::time::Instant::now();
    assert!(!wait_for_change(&signal, || true, || true), "stopped: it ends");
    assert!(started.elapsed() < std::time::Duration::from_secs(1));
    // Not stopped: it waits until a change sets the flag, then looks again.
    let changed = Arc::clone(&signal);
    let woke = Arc::new(AtomicBool::new(false));
    let seen = Arc::clone(&woke);
    let waiting = std::thread::spawn(move || {
        let again = wait_for_change(&changed, || false, || true);
        seen.store(true, Ordering::SeqCst);
        again
    });
    std::thread::sleep(std::time::Duration::from_millis(50));
    assert!(!woke.load(Ordering::SeqCst), "waiting");
    *signal.0.lock().unwrap() = true;
    signal.1.notify_all();
    assert!(waiting.join().unwrap(), "woken: it looks again");
}

/// The tests needing a module of their own (plan 109).
#[path = "../integration/module_manager.rs"]
mod integration;
