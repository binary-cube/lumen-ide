use super::*;

/// On never stands still, off always, "as the system" follows it.
#[test]
fn the_choice_says_when_the_interface_stands_still() {
    CHOSEN.store(place("on"), Ordering::Relaxed);
    assert!(!still(true));
    CHOSEN.store(place("off"), Ordering::Relaxed);
    assert!(still(false));
    CHOSEN.store(place("system"), Ordering::Relaxed);
    assert!(still(true) && !still(false));
    assert_eq!(place("unknown"), 0, "an unknown value: as the system");
}
