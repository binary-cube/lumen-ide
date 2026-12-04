//! A recording's model alone: no window, no thread (a manual runner).

use std::sync::Arc;

use kernel::work::{Manual, Runner};
use profiling::{Recording, Sample, System};
use reactive::Store;

use super::*;

fn store(path: PathBuf) -> (Store<Reading>, Arc<Manual>) {
    let manual = Arc::new(Manual::new());
    let runner = Arc::clone(&manual) as Arc<dyn Runner>;
    (
        Store::run_by(
            Reading::new(path, std::sync::Arc::new(profiling_collect::recordings::LocalRecordings)),
            runner,
        ),
        manual,
    )
}

/// Asked once, read once on a worker: the page, and the flame graph's nodes until the view
/// took them (then let go here).
#[test]
fn a_recording_is_read_once_and_its_flame_nodes_handed_over() {
    let dir = std::env::temp_dir().join(format!("profile-model-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut recording = Recording::new("2026-11-20T10:00:00Z".into(), 100, System::default());
    recording.push(Sample { span_ms: 100, ..Sample::default() });
    let path = dir.join("profile-20261120-100000.json");
    std::fs::write(&path, recording.to_json()).unwrap();
    let (mut store, manual) = store(path);
    store.send(ReadingMessage::Ask);
    store.drain();
    store.send(ReadingMessage::Ask);
    store.drain();
    assert_eq!(manual.waiting(), 1, "asked twice, read once");
    manual.run_all();
    store.drain();
    assert!(matches!(store.model().read.get(), Some(Ok(_))));
    assert!(store.model().flame.get().is_some(), "the nodes, for the view");
    store.send(ReadingMessage::FlameTaken);
    store.drain();
    assert!(store.model().flame.get().is_none(), "let go once taken");
    assert!(!store.model().busy());
    kernel::scratch::remove_all(&dir);
}

/// A file that isn't there: why, shown in place of the page.
#[test]
fn an_unreadable_recording_says_why() {
    let (mut store, manual) = store(std::env::temp_dir().join("profile-missing.json"));
    store.send(ReadingMessage::Ask);
    store.drain();
    manual.run_all();
    store.drain();
    assert!(matches!(store.model().read.get(), Some(Err(_))));
}
