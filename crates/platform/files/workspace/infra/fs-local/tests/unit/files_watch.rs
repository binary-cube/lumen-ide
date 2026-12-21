use super::*;

/// The open file's writes are heard (written in place, or another renamed over it), its
/// neighbours' never; gone, nothing.
#[test]
fn only_the_files_writes_are_heard() {
    let scratch = kernel::Scratch::new("files-watch");
    let dir = std::fs::canonicalize(scratch.path()).unwrap();
    std::fs::create_dir_all(dir.join("under")).unwrap();
    let file = dir.join("open.txt");
    std::fs::write(&file, "one").unwrap();
    let watcher = FilesWatcher::start(std::slice::from_ref(&file), Arc::new(|| {})).unwrap();
    let wait = std::time::Duration::from_secs(10);
    assert!(kernel::eventually::until(wait, || watcher.take_rescan()), "registered");
    std::fs::write(dir.join("other.txt"), "x").unwrap();
    std::fs::write(dir.join("under/deep.txt"), "x").unwrap();
    std::fs::write(&file, "two").unwrap();
    let mut heard = Vec::new();
    assert!(kernel::eventually::until(wait, || {
        heard.extend(watcher.drain_written());
        heard.contains(&file)
    }));
    assert!(heard.iter().all(|p| *p == file), "{heard:?}");
    let swap = dir.join("swap.tmp");
    std::fs::write(&swap, "three").unwrap();
    std::fs::rename(&swap, &file).unwrap();
    assert!(kernel::eventually::until(wait, || watcher.drain_written().contains(&file)));
    std::fs::remove_file(&file).unwrap();
    kernel::eventually::Wait::up_to(EVERY * 2)
        .holds("gone: nothing to read", || watcher.drain_written().is_empty());
    assert!(FilesWatcher::start(&[], Arc::new(|| {})).is_none(), "nothing to watch");
}
