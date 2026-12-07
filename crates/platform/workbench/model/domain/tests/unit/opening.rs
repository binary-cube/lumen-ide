use super::*;

/// The builder keeps what each step said; a file is kept unless asked to be browsed.
#[test]
fn a_file_opening_is_built_step_by_step() {
    let plain = FileOpening::of("/p/a.php");
    assert_eq!((plain.place, plain.opening), (None, Opening::Kept));
    let browsed = FileOpening::of("/p/a.php").at(3, Some(7)).provisional();
    assert_eq!(browsed.place, Some((3, Some(7))));
    assert!(browsed.is_provisional());
    assert_eq!(browsed.opening(Opening::Kept).place, Some((3, Some(7))));
    let glance = FileOpening::of("/p/a.php").glance();
    assert!(glance.glance && glance.is_provisional(), "a glance is browsed");
    assert!(!plain.glance);
}

/// One click browses, a double click keeps.
#[test]
fn clicks_say_how_a_row_opens() {
    assert_eq!(Opening::of_clicks(1), Opening::Provisional);
    assert_eq!(Opening::of_clicks(2), Opening::Kept);
    assert_eq!(Opening::of_clicks(3), Opening::Kept);
}

/// A place as written (1-based) is kept 0-based; none written, none asked.
#[test]
fn a_place_as_written_counts_from_one() {
    let at = |line, column| FileOpening::of("/p/a.php").written_at(line, column).place;
    assert_eq!(at(Some(12), Some(5)), Some((11, Some(4))));
    assert_eq!(at(Some(12), None), Some((11, None)));
    assert_eq!(at(Some(0), Some(0)), Some((0, Some(0))), "0 is the first");
    assert_eq!(at(None, Some(5)), None);
}
