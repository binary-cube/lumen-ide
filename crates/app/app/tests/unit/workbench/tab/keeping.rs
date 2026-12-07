use super::*;

const KEPT: TabFacts = TabFacts { provisional: false, dirty: false, empty_untitled: false };
const BROWSED: TabFacts = TabFacts { provisional: true, ..KEPT };

/// A file browsed takes the provisional tab's place, unless it was changed; a kept one goes
/// beside the active tab, leaving the provisional one alone; an empty untitled tab alone is
/// replaced by the first file, either way.
#[test]
fn a_new_tab_goes_where_its_opening_says() {
    assert_eq!(placement(&[KEPT, BROWSED, KEPT], true), Placement::Replace(1));
    assert_eq!(placement(&[KEPT, BROWSED], false), Placement::Insert, "kept: one more");
    assert_eq!(placement(&[KEPT, KEPT], true), Placement::Insert, "no provisional yet");
    let changed = TabFacts { dirty: true, ..BROWSED };
    assert_eq!(placement(&[changed], true), Placement::Insert, "changed: never recycled");
    let untitled = TabFacts { empty_untitled: true, ..KEPT };
    assert_eq!(placement(&[untitled], true), Placement::Replace(0));
    assert_eq!(placement(&[untitled], false), Placement::Replace(0));
    assert_eq!(placement(&[untitled, KEPT], false), Placement::Insert, "not alone: kept");
    assert_eq!(placement(&[], true), Placement::Insert);
}
