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
