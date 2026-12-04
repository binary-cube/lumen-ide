use super::*;
use kernel::work::Manual;
use reactive::Store;
use std::sync::Arc;

fn store() -> Store<LayoutBuild> {
    // Nothing runs by itself: the answers are the test's.
    Store::run_by(LayoutBuild::default(), Arc::new(Manual::default()))
}

/// Lent, the caches are away until given back; a build asked while they're away asks
/// nothing.
#[test]
fn lent_caches_come_back() {
    let mut store = store();
    store.send(LayoutMessage::Lend);
    store.drain();
    assert!(!store.model().home());
    let (caches, text) = store.model().lent.get().as_ref().and_then(Handoff::take).unwrap();
    assert!(store.model().lent.get().as_ref().and_then(Handoff::take).is_none(), "once");
    store.send(LayoutMessage::Give(Box::new((caches, text))));
    store.drain();
    assert!(store.model().home());
}

/// A build that fell leaves the caches anew and remembers what it was for; a purge lets
/// the one on its way go.
#[test]
fn a_fallen_build_and_a_purge() {
    let mut store = store();
    let want =
        Want { version: 1, width: 600.0, scale: 1.0, wrap: false, palette: Palette::default() };
    let input = || Input { source: "# a".into(), dir: "/p".into(), toggled: Default::default() };
    store.send(LayoutMessage::Build(Box::new((want.clone(), input()))));
    store.drain();
    assert!(store.model().building.is_some() && !store.model().home(), "the caches went with it");
    store.send(LayoutMessage::Built(1, None));
    store.drain();
    assert!(store.model().home() && store.model().failed.is_some());
    store.send(LayoutMessage::Build(Box::new((want, input()))));
    store.drain();
    store.send(LayoutMessage::Purge);
    store.drain();
    assert!(store.model().home() && store.model().building.is_none());
    store.send(LayoutMessage::Built(2, None));
    store.drain();
    assert!(store.model().failed.is_some(), "the old answer changes nothing");
}
