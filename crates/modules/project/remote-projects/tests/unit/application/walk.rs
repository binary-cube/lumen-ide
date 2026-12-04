use super::*;
use kernel::work::{AtOnce, Manual};
use reactive::Store;
use std::sync::Arc;

/// A walk finds what its job says, once; heard stale meanwhile, it says so until the next.
#[test]
fn a_walk_finds_once_and_goes_stale() {
    let mut store = Store::run_by(Walk::<u32>::default(), Arc::new(AtOnce));
    store.send(WalkMessage::Walk(Box::new(|| 7)));
    for _ in 0..4 {
        store.drain();
    }
    assert!(!store.model().reading);
    let found = store.model().found.get().as_ref().and_then(Handoff::take);
    assert_eq!(found, Some(7));
    store.send(WalkMessage::Stale);
    store.drain();
    assert!(store.model().stale);
}

/// An older walk's answer is let go.
#[test]
fn an_older_walk_is_let_go() {
    let mut store = Store::run_by(Walk::<u32>::default(), Arc::new(Manual::default()));
    store.send(WalkMessage::Walk(Box::new(|| 1)));
    store.send(WalkMessage::Walk(Box::new(|| 2)));
    store.drain();
    store.send(WalkMessage::Found(1, Some(1)));
    store.drain();
    assert!(store.model().reading && store.model().found.get().is_none());
}
