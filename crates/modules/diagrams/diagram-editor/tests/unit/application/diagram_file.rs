use super::*;
use diagram_editor_domain::Unwired;
use kernel::work::AtOnce;
use reactive::Store;

fn settle(store: &mut Store<DiagramFile>) {
    for _ in 0..4 {
        store.drain();
    }
}

/// No disk: the read is said as an error, the load over; an export fails, said, and the
/// next one goes.
#[test]
fn a_read_and_exports_end_their_wait() {
    let file = DiagramFile::new(Arc::new(Unwired), "/p/a.drawio".into());
    let mut store = Store::run_by(file, Arc::new(AtOnce));
    store.send(FileMessage::Read);
    settle(&mut store);
    assert!(!store.model().loading);
    let read = store.model().read.get().as_ref().and_then(Handoff::take);
    assert!(matches!(read, Some(Err(_))));
    let page = || Page::new("Page-1", "p1");
    for name in ["a.svg", "b.svg"] {
        let to = PathBuf::from("/p").join(name);
        store.send(FileMessage::Export(Export { page: page(), format: Format::Svg, to }));
    }
    settle(&mut store);
    assert_eq!(store.model().exported.get().len(), 2, "one after the other, none lost");
}

/// A save makes a read started before it old: its answer is let go.
#[test]
fn a_read_before_a_save_is_let_go() {
    let file = DiagramFile::new(Arc::new(Unwired), "/p/a.drawio".into());
    let mut store = Store::run_by(file, Arc::new(kernel::work::Manual::default()));
    store.send(FileMessage::Read);
    store.send(FileMessage::Saved);
    store.drain();
    store.send(FileMessage::ReadEnded(1, Err("old".into())));
    store.drain();
    assert!(store.model().read.get().is_none());
}
