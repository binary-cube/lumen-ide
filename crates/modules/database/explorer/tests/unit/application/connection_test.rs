use super::*;
use kernel::work::{AtOnce, Manual};
use reactive::Store;
use std::sync::Arc;

/// A test says how it went; a cancel while it runs forgets it (its answer let go).
#[test]
fn a_test_says_how_it_went_unless_cancelled() {
    let mut store = Store::run_by(ConnectionTest::default(), Arc::new(AtOnce));
    store.send(TestMessage::Start(Box::new(|| Probe::Failed("refused".into()))));
    for _ in 0..4 {
        store.drain();
    }
    assert_eq!(*store.model().probe.get(), Probe::Failed("refused".into()));

    let mut store = Store::run_by(ConnectionTest::default(), Arc::new(Manual::default()));
    store.send(TestMessage::Start(Box::new(|| Probe::Failed("late".into()))));
    store.drain();
    assert_eq!(*store.model().probe.get(), Probe::Running);
    store.send(TestMessage::Cancel);
    store.send(TestMessage::Probed(1, Probe::Failed("late".into())));
    store.drain();
    assert_eq!(*store.model().probe.get(), Probe::Cancelled, "the old answer is forgotten");
}
