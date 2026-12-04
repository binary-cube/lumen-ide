use super::*;
use std::sync::atomic::{AtomicU64, Ordering};

#[derive(Debug)]
struct Fake(&'static str, AtomicU64);

impl ProfileSource for Fake {
    fn owner(&self) -> &'static str {
        self.0
    }

    fn read(&self) -> Vec<Reading> {
        vec![Reading::new("waiting", ReadingKind::Level, self.1.load(Ordering::Relaxed))]
    }

    fn started(&self) {
        self.1.store(7, Ordering::Relaxed);
    }
}

/// A load's sources: one per owner (the last contributed kept), told when a recording
/// starts, read.
#[test]
fn sources_are_kept_by_owner_and_read() {
    let found = by_owner(vec![
        Arc::new(Fake("tests.one", AtomicU64::new(0))),
        Arc::new(Fake("tests.two", AtomicU64::new(5))),
        Arc::new(Fake("tests.one", AtomicU64::new(1))),
    ]);
    let owners: Vec<&str> = found.iter().map(|s| s.owner()).collect();
    assert_eq!(owners, ["tests.two", "tests.one"], "replaced, not added");
    let one = &found[1];
    assert_eq!(one.read()[0].value, 1, "the last contributed");
    one.started();
    assert_eq!(one.read(), [Reading::new("waiting", ReadingKind::Level, 7)]);
    assert_eq!(ReadingKind::Micros.unit(), "us");
}
