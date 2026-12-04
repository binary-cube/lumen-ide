use super::*;
use std::time::Duration;

/// A stopped clock stays still and moves only when told, on its own thread only; dropped, the
/// time is real again.
#[test]
fn a_stopped_clock_moves_only_when_told() {
    let clock = TestClock::stopped();
    let at = now();
    std::thread::sleep(Duration::from_millis(5));
    assert_eq!(now(), at, "still");
    clock.advance(Duration::from_secs(3));
    assert_eq!(now(), at + Duration::from_secs(3));
    assert_eq!(clock.now(), now());
    let elsewhere = std::thread::spawn(now).join().unwrap();
    assert!(elsewhere < at + Duration::from_secs(1), "another thread keeps the real time");
    drop(clock);
    assert!(now() < at + Duration::from_secs(1), "real again");
}
