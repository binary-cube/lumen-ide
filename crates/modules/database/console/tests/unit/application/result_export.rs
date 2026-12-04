use super::*;
use kernel::work::AtOnce;
use reactive::Store;
use std::sync::atomic::Ordering;

/// An export runs, counting its rows, and its end is taken once; one asked while it runs
/// waits for nothing (one at a time).
#[test]
fn an_export_ends_once() {
    let mut store = Store::run_by(ResultExport::default(), Arc::new(AtOnce));
    store.send(ExportMessage::Start(Box::new(|_, rows| {
        rows.fetch_add(3, Ordering::Relaxed);
        ExportOutcome::Cancelled
    })));
    for _ in 0..4 {
        store.drain();
    }
    assert!(store.model().going.is_none());
    let ended = store.model().ended.get().as_ref().and_then(Handoff::take);
    assert_eq!(ended, Some(ExportOutcome::Cancelled));
    assert!(store.model().ended.get().as_ref().and_then(Handoff::take).is_none(), "once");
}

/// Stopped while it goes: its job sees the stop; a second one isn't started meanwhile.
#[test]
fn an_export_is_stopped_and_runs_alone() {
    let mut store =
        Store::run_by(ResultExport::default(), Arc::new(kernel::work::Manual::default()));
    store.send(ExportMessage::Start(Box::new(|_, _| ExportOutcome::Cancelled)));
    store.drain();
    let (cancel, _) = store.model().going.clone().unwrap();
    store.send(ExportMessage::Start(Box::new(|_, _| ExportOutcome::Failed("no".into()))));
    store.send(ExportMessage::Stop);
    store.drain();
    assert!(cancel.is_cancelled(), "the one going was told to stop");
    store.send(ExportMessage::Ended(1, ExportOutcome::Cancelled));
    store.drain();
    assert!(store.model().going.is_none());
}
