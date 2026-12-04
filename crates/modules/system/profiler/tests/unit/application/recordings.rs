//! The list's model alone: no window, no thread, no time (a manual runner).

use std::sync::Arc;

use kernel::work::{Manual, Runner};
use reactive::Store;

use super::*;

fn store(folder: Option<PathBuf>) -> (Store<Recordings>, Arc<Manual>) {
    let manual = Arc::new(Manual::new());
    let runner = Arc::clone(&manual) as Arc<dyn Runner>;
    (
        Store::run_by(
            Recordings::new(
                folder,
                std::sync::Arc::new(profiling_collect::recordings::LocalRecordings),
            ),
            runner,
        ),
        manual,
    )
}

fn folder_with(names: &[&str]) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("profiles-model-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    for name in names {
        std::fs::write(dir.join(name), "{}").unwrap();
    }
    dir
}

/// Asked, the folder is listed on a worker; the rows come back once it ran.
#[test]
fn the_recordings_are_listed_on_a_worker() {
    let dir = folder_with(&["profile-20261120-100000.json", "notes.json"]);
    let (mut store, manual) = store(Some(dir.clone()));
    store.send(RecordingsMessage::List);
    store.drain();
    assert!(store.running() == 1 && store.model().rows.get().is_none(), "nothing read here");
    assert_eq!(manual.run_all(), 1);
    assert!(store.drain().changed);
    let rows = store.model().rows.get().as_ref().expect("listed");
    assert_eq!(
        rows.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(),
        ["profile-20261120-100000.json"]
    );
    assert_eq!(store.running(), 0);
    kernel::scratch::remove_all(&dir);
}

/// Asked again before the first listing ran: only the newest is listed (the first never runs).
#[test]
fn asked_twice_only_the_newest_listing_runs() {
    let dir = folder_with(&[]);
    let (mut store, manual) = store(Some(dir.clone()));
    store.send(RecordingsMessage::List);
    store.drain();
    store.send(RecordingsMessage::List);
    store.drain();
    assert_eq!(manual.run_all(), 1, "the older one cancelled before it began");
    store.drain();
    assert_eq!(store.model().rows.get().as_deref(), Some(&[][..]));
    kernel::scratch::remove_all(&dir);
}

/// No folder (no app data folder): nothing to list, at once, without a worker.
#[test]
fn without_a_folder_the_list_is_empty_at_once() {
    let (mut store, manual) = store(None);
    store.send(RecordingsMessage::List);
    store.drain();
    assert_eq!((store.model().rows.get().as_deref(), manual.waiting()), (Some(&[][..]), 0));
}

/// A summary read for the clipboard on a worker; an unreadable file gives none.
#[test]
fn a_summary_is_read_on_a_worker_and_an_unreadable_one_gives_none() {
    let dir = folder_with(&["profile-20261120-100000.json"]);
    let (mut store, manual) = store(Some(dir.clone()));
    store.send(RecordingsMessage::Copy(dir.join("profile-20261120-100000.json")));
    store.drain();
    assert_eq!(store.running(), 1);
    manual.run_all();
    store.drain();
    assert!(store.model().copied.get().is_none(), "'{{}}' isn't a recording");
    assert_eq!(store.running(), 0);
    kernel::scratch::remove_all(&dir);
}
