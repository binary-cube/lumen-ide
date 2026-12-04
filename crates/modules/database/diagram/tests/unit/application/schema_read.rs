use super::*;
use kernel::work::Manual;
use reactive::Store;

fn store() -> Store<SchemaRead> {
    // Nothing runs by itself: the answers are the test's.
    Store::run_by(SchemaRead::default(), Arc::new(Manual::default()))
}

/// A layout asked comes back once, for what was asked; an older one, or one let go, never.
#[test]
fn a_layout_is_taken_once_and_an_older_one_let_go() {
    let mut store = store();
    let graph = Arc::new(SchemaGraph::new(Vec::new()));
    store.send(SchemaMessage::Lay(Shown::default(), Arc::clone(&graph)));
    store.send(SchemaMessage::Lay(Shown::default(), Arc::clone(&graph)));
    store.drain();
    store.send(SchemaMessage::LaidOut(1, Some(DiagramLayout::default())));
    store.drain();
    assert!(store.model().laid.get().is_none(), "layout 1 isn't the newest");
    store.send(SchemaMessage::LaidOut(2, Some(DiagramLayout::default())));
    store.drain();
    let laid = store.model().laid.get().as_ref().unwrap();
    assert!(laid.take().is_some() && laid.take().is_none(), "taken once");
    assert!(store.model().laying.is_none());

    store.send(SchemaMessage::Lay(Shown::default(), graph));
    store.send(SchemaMessage::StopLaying);
    store.drain();
    store.send(SchemaMessage::LaidOut(4, Some(DiagramLayout::default())));
    store.drain();
    assert!(store.model().laid.get().as_ref().unwrap().take().is_none(), "let go");
}
