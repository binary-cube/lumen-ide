//! A folder's sizes as a model, on a pool the test runs: nothing kept, measured; a folder
//! gone into and back up; a new measure keeping the folders gone into.

use super::*;

use kernel::work::{Manual, Runner};
use reactive::Store;

fn node(name: &str, size: u64, children: Vec<Node>) -> Node {
    Node { name: name.into(), size, files: 1, dir: !children.is_empty(), other: false, children }
}

fn report(at: i64) -> Report {
    let inner = node("inner", 5, vec![node("x.bin", 5, Vec::new())]);
    let root = node("root", 15, vec![node("big", 10, vec![inner]), node("b.txt", 5, Vec::new())]);
    Report { path: PathBuf::from("/p"), at, took_ms: 1, partial: false, unreadable: 0, root }
}

/// Nothing kept: measured at once; a measure's result shown, then gone into and back.
#[test]
fn a_folder_is_measured_and_gone_into() {
    let manual = Arc::new(Manual::new());
    let mut store = Store::run_by(Sizes::default(), Arc::clone(&manual) as Arc<dyn Runner>);
    store.send(SizesMessage::Open(SizesData { folder: PathBuf::from("/p"), storage: None }));
    store.drain();
    assert!(store.model().progress.get().is_some() && store.model().busy(), "measuring");
    store.send(SizesMessage::Measured(Some(report(1))));
    store.drain();
    assert!(!store.model().busy());
    store.send(SizesMessage::Enter(0));
    store.send(SizesMessage::Enter(0));
    store.drain();
    assert_eq!(store.model().crumb_names(), ["root", "big", "inner"]);
    store.send(SizesMessage::Enter(9));
    store.send(SizesMessage::Up(1));
    store.drain();
    assert_eq!(store.model().crumb_names(), ["root", "big"]);
}

/// Measured again: the folders gone into stay (found by name); a failed measure with nothing
/// shown says so.
#[test]
fn a_new_measure_keeps_the_folders_gone_into() {
    let mut store = Store::new(Sizes::default());
    store.send(SizesMessage::Measured(Some(report(1))));
    store.send(SizesMessage::Enter(0));
    store.send(SizesMessage::Measured(Some(report(2))));
    store.drain();
    assert_eq!(store.model().crumb_names(), ["root", "big"]);
    let mut empty = Store::new(Sizes::default());
    empty.send(SizesMessage::Measured(None));
    empty.drain();
    assert!(*empty.model().failed.get());
}
