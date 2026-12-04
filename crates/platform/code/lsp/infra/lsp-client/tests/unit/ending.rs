use super::*;
use std::sync::Arc;
use std::time::Duration;

/// Waited for, it's told as soon as it ends; not ending, the wait gives up at its deadline.
#[test]
fn a_wait_ends_when_told_or_at_its_deadline() {
    let ending = Arc::new(Ending::default());
    assert!(!ending.wait_until(Instant::now() + Duration::from_millis(20)), "gave up");
    let told = Arc::clone(&ending);
    #[allow(clippy::disallowed_methods)] // The test's own thread ending it.
    let ender = std::thread::spawn(move || told.end());
    assert!(ending.wait_until(Instant::now() + Duration::from_secs(30)));
    assert!(ending.ended());
    let _ = ender.join();
}
