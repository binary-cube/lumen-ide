use super::*;
use std::time::Duration;

/// A tab opened grows from nothing to its width, one closed leaves its room closing; the
/// first paint and a change of several tabs don't move; at rest, no frames.
#[test]
fn a_tab_grows_in_and_its_room_closes_when_it_goes() {
    let now = Instant::now();
    let later = now + Duration::from_secs(1);
    let mut m = TabMotion::default();
    assert_eq!(m.follow(&["a", "b"], &[50.0, 60.0], now), None, "the first paint");
    let grown = m.follow(&["a", "new", "b"], &[50.0, 80.0, 60.0], now);
    assert_eq!(grown, Some(Moving::Growing { at: 1, width: 0.0, whole: 80.0 }));
    assert!(m.animating(now) && !m.animating(later));
    assert_eq!(m.follow(&["a", "new", "b"], &[50.0, 80.0, 60.0], later), None, "grown");
    let closing = m.follow(&["a", "b"], &[50.0, 60.0], later);
    assert_eq!(closing, Some(Moving::Closing { at: 1, width: 80.0 }));
    assert_eq!(m.follow(&["x", "y", "z", "w"], &[1.0; 4], later), None, "not one tab");
}
