use super::*;

/// Put by one clone, taken once by another.
#[test]
fn it_is_taken_once_whichever_clone_asks() {
    let slot = Slot::holding(7);
    let other = slot.clone();
    assert_eq!(other.take(), Some(7));
    assert_eq!(slot.take(), None);
    assert!(slot.is_empty());
    other.put(8);
    assert_eq!(slot.peek(), Some(8), "a look leaves it");
    slot.clear();
    assert!(other.is_empty());
}

/// Equal only to its own clones (the question it belongs to).
#[test]
fn it_equals_only_its_own_clones() {
    let slot = Slot::holding(1);
    assert_eq!(slot, slot.clone());
    assert_ne!(slot, Slot::holding(1));
}
