use super::*;
use history_fs::DiskHistory;

use history::application::keep;
use history::{Retention, RevisionKind};
use kernel::work::Manual;
use reactive::Store;

/// A store with two versions of `a.php` and the file on disk, in the temp dir.
fn folder(name: &str) -> (PathBuf, Arc<DiskHistory>) {
    let base =
        std::env::temp_dir().join(format!("history-versions-{name}-{}", uuid::Uuid::new_v4()));
    kernel::scratch::remove_all(&base);
    std::fs::create_dir_all(&base).unwrap();
    std::fs::write(base.join("a.php"), "v2").unwrap();
    let store = Arc::new(DiskHistory::new(base.join("history")));
    for (text, kind, at) in
        [("v1", RevisionKind::BeforeSave, 1_000), ("v2", RevisionKind::Saved, 2_000)]
    {
        keep((store.as_ref(), &Retention::default()), ("a.php", text.as_bytes(), kind), at)
            .unwrap();
    }
    (base, store)
}

fn listed(store: &Store<Versions>) -> Option<Listed> {
    store.model().file("a.php").map(|w| w.listed.get().clone())
}

/// A file watched is read once on the worker; a version kept reads it again; the last view
/// gone lets it go.
#[test]
fn a_watched_file_is_read_and_read_again_when_a_version_is_kept() {
    let (base, disk) = folder("kept");
    let runner = Arc::new(Manual::new());
    let mut store = Store::run_by(
        Versions::new(disk, std::sync::Arc::new(history_fs::LocalFiles { disk: &crate::DISK })),
        runner.clone(),
    );
    store.send(VersionsMessage::Watch { path: "a.php".into(), file: base.join("a.php") });
    store.drain();
    assert!(store.model().file("a.php").is_some_and(Watched::reading));
    assert_eq!(runner.run_all(), 1, "one read started");
    store.drain();
    let first = listed(&store).unwrap();
    assert_eq!(first.revisions.len(), 2);
    assert_eq!(first.current, Some(first.revisions[0].hash), "the file now: the newest");
    assert!(!store.model().file("a.php").is_some_and(Watched::reading));
    // A version kept (as the service tells it): read again.
    std::fs::write(base.join("a.php"), "v3").unwrap();
    store.inbox().send(VersionsMessage::Kept { path: "a.php".into() });
    store.drain();
    assert_eq!(runner.run_all(), 1, "read again");
    store.drain();
    assert_ne!(listed(&store).unwrap().current, first.current);
    // Another file's version kept: nothing read.
    store.inbox().send(VersionsMessage::Kept { path: "b.php".into() });
    store.drain();
    assert_eq!(runner.run_all(), 0);
    store.send(VersionsMessage::Unwatch { path: "a.php".into() });
    store.drain();
    assert!(store.model().file("a.php").is_none(), "no view shows it: let go");
    kernel::scratch::remove_all(&base);
}

/// Two views of one file share it: it's let go only when both went.
#[test]
fn a_file_two_views_show_stays_until_both_go() {
    let (base, disk) = folder("two");
    let runner = Arc::new(Manual::new());
    let mut store = Store::run_by(
        Versions::new(disk, std::sync::Arc::new(history_fs::LocalFiles { disk: &crate::DISK })),
        runner.clone(),
    );
    for _ in 0..2 {
        store.send(VersionsMessage::Watch { path: "a.php".into(), file: base.join("a.php") });
    }
    store.drain();
    assert_eq!(runner.run_all(), 1, "read once for both");
    store.send(VersionsMessage::Unwatch { path: "a.php".into() });
    store.drain();
    assert!(store.model().file("a.php").is_some());
    store.send(VersionsMessage::Unwatch { path: "a.php".into() });
    store.drain();
    assert!(store.model().file("a.php").is_none());
    kernel::scratch::remove_all(&base);
}
