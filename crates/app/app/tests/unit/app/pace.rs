use super::*;

/// A 60 Hz display's refresh.
const SIXTY: Duration = Duration::from_micros(16_667);

#[test]
fn the_first_frame_is_never_held() {
    let mut pace = FramePace::default();
    assert_eq!(pace.hold(Instant::now(), || Some(SIXTY)), None);
}

#[test]
fn a_frame_sooner_than_a_refresh_waits_for_it() {
    let mut pace = FramePace::default();
    let start = Instant::now();
    pace.shown(start);
    let due = start + SIXTY - SLACK;
    assert_eq!(pace.hold(start + Duration::from_millis(1), || Some(SIXTY)), Some(due));
    assert_eq!(pace.hold(start + Duration::from_millis(10), || Some(SIXTY)), Some(due));
    // Its refresh come: drawn.
    assert_eq!(pace.hold(due, || Some(SIXTY)), None);
    assert_eq!(pace.hold(start + Duration::from_millis(40), || Some(SIXTY)), None);
}

#[test]
fn the_display_is_asked_once_a_second() {
    let mut pace = FramePace::default();
    let start = Instant::now();
    pace.shown(start);
    let mut asked = 0;
    let mut read = || {
        asked += 1;
        Some(SIXTY)
    };
    pace.hold(start, &mut read);
    pace.hold(start + Duration::from_millis(5), &mut read);
    assert_eq!(asked, 1);
    // Later (another display maybe): asked again, its refresh followed.
    let later = start + READ_EVERY;
    pace.shown(later);
    let fast = Duration::from_micros(6_944);
    assert_eq!(pace.hold(later, || Some(fast)), Some(later + fast - SLACK));
}

#[test]
fn an_unknown_or_wrong_refresh_is_bounded() {
    let start = Instant::now();
    let held = |read: Option<Duration>| {
        let mut pace = FramePace::default();
        pace.shown(start);
        pace.hold(start, || read)
    };
    assert_eq!(held(None), Some(start + UNKNOWN_REFRESH - SLACK));
    assert_eq!(held(Some(Duration::from_secs(1))), Some(start + REFRESHES.1 - SLACK));
    assert_eq!(held(Some(Duration::ZERO)), Some(start + REFRESHES.0 - SLACK));
}
