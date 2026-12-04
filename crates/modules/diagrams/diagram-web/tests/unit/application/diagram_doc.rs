use super::*;
use kernel::work::AtOnce;
use reactive::Store;

fn scratch(text: &str) -> (kernel::Scratch, PathBuf) {
    let dir = std::env::temp_dir().join(format!("diagram-doc-{:032x}", kernel::id::new_uuid()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("flow.drawio");
    std::fs::write(&file, text).unwrap();
    (kernel::Scratch::adopt(dir), file)
}

fn settle(store: &mut Store<DiagramDoc>) {
    for _ in 0..6 {
        store.drain();
    }
}

/// Opened, the file is read once; a text the conversation wants written goes to the disk,
/// and the conversation is told.
#[test]
fn read_then_written() {
    let (_dir, file) = scratch("<a/>");
    let mut store = Store::run_by(DiagramDoc::default(), Arc::new(AtOnce));
    store.send(DocMessage::Open { path: file.clone(), config: serde_json::Value::Null });
    settle(&mut store);
    assert!(store.model().read_once);
    assert_eq!(store.model().session().on_disk().as_deref(), Some("<a/>"));
    store.send(DocMessage::Session(Box::new(|_| vec![Effect::Write(Arc::from("<b/>"))])));
    settle(&mut store);
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "<b/>");
    assert_eq!(store.model().session().on_disk().as_deref(), Some("<b/>"));
    let outs = store.model().take_out();
    assert!(outs.iter().any(|o| matches!(o, Out::Changed)), "the diagram changed");
    assert!(store.model().take_out().is_empty(), "taken once");
}

/// A look that isn't due moves nothing (no frame asked for it); an event about another
/// file reads nothing.
#[test]
fn nothing_due_moves_nothing() {
    let (_dir, file) = scratch("<a/>");
    let mut store = Store::run_by(DiagramDoc::default(), Arc::new(AtOnce));
    store.send(DocMessage::Open { path: file.clone(), config: serde_json::Value::Null });
    settle(&mut store);
    let now = Instant::now();
    store.send(DocMessage::Look(now));
    settle(&mut store);
    let before = store.generation();
    store.send(DocMessage::Look(now));
    store.send(DocMessage::DiskChanged(file.with_extension("other")));
    let drained = store.drain();
    assert!(!drained.changed);
    assert_eq!(store.generation(), before);
}

/// Renamed, it follows the file; an export is written and said.
#[test]
fn renamed_and_exported() {
    let (dir, file) = scratch("<a/>");
    let mut store = Store::run_by(DiagramDoc::default(), Arc::new(AtOnce));
    store.send(DocMessage::Open { path: file.clone(), config: serde_json::Value::Null });
    settle(&mut store);
    let to = dir.join("moved.drawio");
    store.send(DocMessage::Renamed { from: file, to: to.clone() });
    let png = dir.join("flow.png");
    store.send(DocMessage::Export { path: png.clone(), bytes: vec![1, 2, 3] });
    settle(&mut store);
    assert_eq!(store.model().path.get().as_ref(), Some(&to));
    assert_eq!(std::fs::read(&png).unwrap(), [1, 2, 3]);
    let outs = store.model().take_out();
    assert!(outs.iter().any(|o| matches!(o, Out::Notice(_))), "the export said");
}
