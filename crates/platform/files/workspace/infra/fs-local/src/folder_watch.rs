//! A folder outside any project (the config folder's templates) watched once for the whole
//! process: every holder is told when something in it changes (from the watcher's thread),
//! and the system's watcher goes with the last holder. Two modules following the same kind of
//! folder share this instead of each keeping its own watcher.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use kernel::Subscription;
use kernel::sync::Locked;
use workspace::{FileWatcher, WatchedDirs};

use crate::watch::TreeWatcher;

/// What a holder is told by: called from the watcher's thread, so it only asks for work
/// (a reading, a wake), never does it.
pub type Told = Arc<dyn Fn() + Send + Sync>;

/// A folder watched, and those holding it.
struct Watched {
    dir: PathBuf,
    watcher: Box<dyn FileWatcher>,
    holders: Vec<(u64, Told)>,
}

// process-wide: the system serves one process's watchers; a folder is watched once for all.
static WATCHED: Mutex<Vec<Watched>> = Mutex::new(Vec::new());

// process-wide: the holders' identities, never repeated in the process.
static NEXT_HOLDER: AtomicU64 = AtomicU64::new(1);

/// Folder `dir` watched (made once, shared): `told` called at each change, until the
/// subscription returned goes. `None`: it isn't a folder, or it can't be watched.
pub fn watch_folder(dir: &Path, told: Told) -> Option<Subscription> {
    if !dir.is_dir() {
        return None;
    }
    let id = NEXT_HOLDER.fetch_add(1, Ordering::Relaxed);
    let mut all = WATCHED.locked();
    if !all.iter().any(|w| w.dir == dir) {
        let heard = dir.to_path_buf();
        let wake: Arc<dyn Fn() + Send + Sync> = Arc::new(move || tell(&heard));
        let watcher = TreeWatcher::start(dir, WatchedDirs::default(), wake)?;
        all.push(Watched {
            dir: dir.to_path_buf(),
            watcher: Box::new(watcher),
            holders: Vec::new(),
        });
    }
    if let Some(watched) = all.iter_mut().find(|w| w.dir == dir) {
        watched.holders.push((id, told));
    }
    Some(Subscription::on_end(move || {
        let gone: Vec<Watched> = {
            let mut all = WATCHED.locked();
            for watched in all.iter_mut() {
                watched.holders.retain(|(h, _)| *h != id);
            }
            let (gone, kept) =
                std::mem::take(&mut *all).into_iter().partition(|w| w.holders.is_empty());
            *all = kept;
            gone
        };
        // The system's watcher stopped outside the lock.
        drop(gone);
    }))
}

/// Something changed in `dir`: what was heard let go, its holders told (outside the lock).
fn tell(dir: &Path) {
    let told: Vec<Told> = {
        let all = WATCHED.locked();
        let Some(watched) = all.iter().find(|w| w.dir == dir) else { return };
        let _ = watched.watcher.drain_changed();
        let _ = watched.watcher.drain_written();
        watched.holders.iter().map(|(_, t)| Arc::clone(t)).collect()
    };
    for told in told {
        told();
    }
}

/// How many folders are watched now (the tests count).
#[cfg(test)]
fn watched() -> usize {
    WATCHED.locked().len()
}

#[cfg(test)]
#[path = "../tests/unit/folder_watch.rs"]
mod tests;
