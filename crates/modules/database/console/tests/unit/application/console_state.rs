use super::*;
use reactive::Store;

fn tab(id: ServiceId) -> ResultTab {
    ResultTab { id, title: "users".into(), pinned: false, loading: false, plan: false }
}

/// A publication's bar state is taken; a result whose tab is gone goes with it; the tabs
/// the same move nothing.
#[test]
fn a_publication_is_taken_and_gone_results_go() {
    let mut store = Store::new(ConsoleState::default());
    let id = ServiceId::new();
    let busy = Snapshot { busy: true, ..Snapshot::default() };
    let first = Publication { snapshot: busy, tabs: Some(vec![tab(id)]), ..Publication::default() };
    store.send(StateMessage::Published(Box::new(first)));
    store.drain();
    assert!(store.model().snapshot.get().busy);
    assert_eq!(store.model().tabs.get().len(), 1);
    let tabs = store.model().tabs.stamp();
    let same = Publication { tabs: Some(vec![tab(id)]), ..Publication::default() };
    store.send(StateMessage::Published(Box::new(same)));
    store.drain();
    assert_eq!(store.model().tabs.stamp(), tabs, "the same tabs move nothing");
    assert!(!store.model().snapshot.get().busy);
    let gone = Publication { tabs: Some(Vec::new()), ..Publication::default() };
    store.send(StateMessage::Published(Box::new(gone)));
    store.drain();
    assert!(store.model().tabs.get().is_empty() && store.model().result_generation(id).is_none());
}
