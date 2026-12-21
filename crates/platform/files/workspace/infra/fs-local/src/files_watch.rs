//! Files open outside any project watched alone ([`workspace::FileWatching::watch_files`]):
//! looked at every [`EVERY`] on the process's clock (`kernel::work::every`), a stat each —
//! a file written, or another put over it, is told as written. Never their folders: on
//! macOS a folder is heard with all that's under it (a file of the home folder would hear
//! every write of the user's), so a stat of the few files open costs least everywhere.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use kernel::sync::Locked;
use kernel::work::{Deadline, Work};
use workspace::FileWatcher;

/// How often the files are looked at: a write shows within it.
pub const EVERY: Duration = Duration::from_secs(1);
/// The pool the looks run on.
const POOL: &str = "files-watch";

/// What a file's stat says of its content: its length, when it was written, when it was
/// made (another file put over it is made anew, even with the same length and time).
type Seen = Option<(u64, Option<SystemTime>, Option<SystemTime>)>;

/// The files watched, their writes heard until taken.
pub struct FilesWatcher {
    /// Its looks; dropped with it, they stop.
    _looks: Deadline,
    written: Arc<Mutex<Vec<PathBuf>>>,
    /// The first look done: what was written before it may have been missed.
    started: Arc<AtomicBool>,
}

impl std::fmt::Debug for FilesWatcher {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("FilesWatcher")
    }
}

/// `path`'s stat (`None`: not there).
fn seen(path: &std::path::Path) -> Seen {
    let meta = std::fs::metadata(path).ok()?;
    Some((meta.len(), meta.modified().ok(), meta.created().ok()))
}

impl FilesWatcher {
    /// Watches `files`; `waker` called when one is written (from a worker). `None`: no file.
    pub fn start(files: &[PathBuf], waker: Arc<dyn Fn() + Send + Sync>) -> Option<Self> {
        if files.is_empty() {
            return None;
        }
        let written = Arc::new(Mutex::new(Vec::new()));
        let started = Arc::new(AtomicBool::new(false));
        let (heard, first) = (Arc::clone(&written), Arc::clone(&started));
        let files = files.to_vec();
        // Each file's last stat; `None` until the first look.
        let known: Mutex<Option<Vec<Seen>>> = Mutex::new(None);
        let looks = kernel::work::every(EVERY, Work::on(POOL), move || {
            let now: Vec<Seen> = files.iter().map(|f| seen(f)).collect();
            let changed: Vec<PathBuf> = {
                let mut known = known.locked();
                let before = known.replace(now.clone());
                let Some(before) = before else {
                    first.store(true, Ordering::Release);
                    drop(known);
                    waker();
                    return;
                };
                files
                    .iter()
                    .zip(before.iter().zip(&now))
                    .filter(|(_, (was, is))| was != is && is.is_some())
                    .map(|(file, _)| file.clone())
                    .collect()
            };
            if changed.is_empty() {
                return;
            }
            {
                let mut heard = heard.locked();
                for file in changed {
                    if !heard.contains(&file) {
                        heard.push(file);
                    }
                }
            }
            waker();
        });
        Some(Self { _looks: looks, written, started })
    }
}

impl FileWatcher for FilesWatcher {
    fn drain_changed(&self) -> Vec<PathBuf> {
        Vec::new()
    }

    fn drain_written(&self) -> Vec<PathBuf> {
        std::mem::take(&mut *self.written.locked())
    }

    fn take_rescan(&self) -> bool {
        self.started.swap(false, Ordering::AcqRel)
    }

    fn take_vcs_changed(&self) -> bool {
        false
    }
}

#[cfg(test)]
#[path = "../tests/unit/files_watch.rs"]
mod tests;
