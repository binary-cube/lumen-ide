use super::*;
use crate::{Generation, Tracked, Write};
use std::cell::Cell;

/// Made again only when one of its stamps moves; purged, made at the next read.
#[test]
fn a_derived_value_is_made_again_only_when_a_stamp_moves() {
    let (mut rows, mut filter) = (Tracked::new(vec![3, 1, 2]), Tracked::new(1));
    let mut sorted: Derived<(Generation, Generation), Vec<i32>> = Derived::default();
    let made = Cell::new(0);
    let read = |rows: &Tracked<Vec<i32>>, filter: &Tracked<i32>, sorted: &mut Derived<_, _>| {
        sorted
            .get((rows.stamp(), filter.stamp()), || {
                made.set(made.get() + 1);
                let mut kept: Vec<i32> =
                    rows.get().iter().copied().filter(|r| r > filter.get()).collect();
                kept.sort_unstable();
                kept
            })
            .clone()
    };
    assert_eq!(read(&rows, &filter, &mut sorted), [2, 3]);
    assert_eq!(read(&rows, &filter, &mut sorted), [2, 3]);
    assert_eq!(made.get(), 1, "nothing moved: kept");
    let mut write = Write::new(Generation::ZERO.next());
    filter.set(&mut write, 2);
    assert_eq!(read(&rows, &filter, &mut sorted), [3]);
    assert_eq!(made.get(), 2, "the filter moved: made again");
    rows.update(&mut write, |r| r.push(5));
    assert_eq!(read(&rows, &filter, &mut sorted), [3, 5]);
    assert_eq!(made.get(), 3, "the rows moved: made again");
    sorted.purge();
    assert_eq!(read(&rows, &filter, &mut sorted), [3, 5]);
    assert_eq!(made.get(), 4, "purged: made again");
}

/// The value as last made is read without making it; let go, there's none.
#[test]
fn the_last_value_is_read_without_making_it() {
    use kernel::cache::Purge;
    let mut derived: Derived<u64, String> = Derived::default();
    assert!(derived.last().is_none());
    derived.get(1, || "one".to_owned());
    assert_eq!(derived.last().map(String::as_str), Some("one"));
    derived.purge();
    assert!(derived.last().is_none());
}
