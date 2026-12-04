use super::*;
use crate::Seen;

/// A write stamps the value with its batch's generation; an equal value through
/// `set_if_changed` moves nothing.
#[test]
fn a_write_stamps_and_an_equal_one_doesn_t() {
    let mut rows = Tracked::new(vec![1]);
    assert_eq!(rows.stamp(), Generation::ZERO);
    let mut write = Write::new(Generation::ZERO.next());
    rows.update(&mut write, |r| r.push(2));
    assert!(write.wrote());
    assert_eq!((rows.get().as_slice(), rows.stamp()), ([1, 2].as_slice(), write.generation()));
    let mut again = Write::new(write.generation().next());
    rows.set_if_changed(&mut again, vec![1, 2]);
    assert!(!again.wrote(), "an equal value moves nothing");
    assert_eq!(rows.stamp(), write.generation());
    rows.set(&mut again, vec![3]);
    assert_eq!(rows.stamp(), again.generation());
}

/// What a reader saw: a stamp differs once, then it's seen.
#[test]
fn a_reader_sees_a_change_once() {
    let mut seen = Seen::new();
    assert!(seen.differs(Generation::ZERO) && seen.changed(Generation::ZERO), "first look");
    assert!(!seen.changed(Generation::ZERO));
    assert!(seen.changed(Generation::ZERO.next()));
}
