//! A data view's source and its tables: listed through its worker once opened, a change of
//! the file our own write made never read again, another one read again, the sizes read in
//! the background, a late read of one before let go.

use super::*;
use crate::fake::{FakeDb, FakeDriver, Manual, counted_wake};
use crate::runtime::Runtime;
use database::DataSourceId;
use kernel::work::Runner;
use reactive::Store;

/// A view's model opened on a fake source (file `file` followed), its effects run by hand.
fn opened(file: Option<PathBuf>) -> (Manual, Arc<kernel::work::Manual>, Store<TableData>) {
    let manual = Manual::new();
    let driver = FakeDriver::new(FakeDb::users(3), true);
    let worker =
        SessionWorker::new(driver.source(DataSourceId::new()), (manual.runtime(), None), None);
    let root = std::env::temp_dir();
    let sessions = Sessions::new(
        (kernel::ProjectId::new(), &root),
        (kernel::EventBus::new(), Runtime::pool()),
        None,
    );
    let effects = Arc::new(kernel::work::Manual::new());
    let mut store = Store::run_by(TableData::loading(), Arc::clone(&effects) as Arc<dyn Runner>);
    let client = worker.client(counted_wake().0);
    let asked =
        OpenedAsk { sessions, worker, client, lease: None, watches: Vec::new(), file, cheap: None };
    store.send(TableMessage::Open(Box::new(asked)));
    store.drain();
    (manual, effects, store)
}

#[test]
fn opened_its_tables_are_listed_once_and_handed_over() {
    let (manual, effects, mut store) = opened(None);
    assert!(*store.model().loading.get());
    manual.run_all();
    store.send(TableMessage::Take);
    store.drain();
    assert!(!*store.model().loading.get());
    assert_eq!(store.model().tables.get().len(), 1);
    let listed = store.model().listed.get().as_ref().and_then(Handoff::take);
    assert!(listed.is_some_and(|l| l.before.is_empty() && l.reselect.is_none()));
    assert!(store.model().listed.get().as_ref().and_then(Handoff::take).is_none(), "once");
    // Its sizes read in the background, never here.
    assert_eq!(effects.run_all(), 1);
}

#[test]
fn a_change_our_own_write_made_is_not_read_again() {
    let file = std::env::temp_dir().join(format!("table-data-{:x}.db", kernel::id::new_uuid()));
    std::fs::write(&file, b"x").unwrap();
    let (manual, effects, mut store) = opened(Some(file.clone()));
    manual.run_all();
    store.send(TableMessage::Take);
    store.drain();
    effects.run_all();
    store.drain();
    // Our write: its stamp noted (in the background).
    store.send(TableMessage::NoteOwn);
    store.drain();
    assert_eq!(effects.run_all(), 1);
    store.drain();
    // The disk tells of it: the same stamp, nothing read again.
    store.send(TableMessage::DiskChanged);
    store.drain();
    assert_eq!(effects.run_all(), 1);
    store.drain();
    assert!(!*store.model().loading.get(), "our own write");
    // Another program writes: read again.
    std::fs::write(&file, b"changed by another").unwrap();
    store.send(TableMessage::DiskChanged);
    store.drain();
    effects.run_all();
    store.drain();
    assert!(*store.model().loading.get(), "listed again");
    let _ = std::fs::remove_file(file);
}

#[test]
fn a_late_read_of_one_before_is_let_go() {
    let (_manual, _effects, mut store) = opened(None);
    store.send(TableMessage::Sized(7, Some(99), false));
    store.drain();
    assert_eq!(*store.model().file_bytes.get(), None);
}
