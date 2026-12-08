use std::sync::atomic::AtomicUsize;

use super::*;

/// A folder held twice is watched once; a change tells both; it's let go with the last.
#[test]
fn a_folder_is_watched_once_for_its_holders() {
    let scratch = kernel::Scratch::new("folder-watch");
    let dir = scratch.path().join("templates");
    std::fs::create_dir_all(&dir).unwrap();
    let before = watched();
    let count = Arc::new(AtomicUsize::new(0));
    let holder = |count: &Arc<AtomicUsize>| -> Told {
        let count = Arc::clone(count);
        Arc::new(move || {
            count.fetch_add(1, Ordering::Relaxed);
        })
    };
    let first = watch_folder(&dir, holder(&count)).unwrap();
    let second = watch_folder(&dir, holder(&count)).unwrap();
    assert_eq!(watched(), before + 1, "one watcher");
    tell(&dir);
    assert_eq!(count.load(Ordering::Relaxed), 2, "both told");
    drop(first);
    assert_eq!(watched(), before + 1, "still held");
    drop(second);
    assert_eq!(watched(), before, "let go with the last");
    assert!(watch_folder(&scratch.path().join("missing"), holder(&count)).is_none());
}
