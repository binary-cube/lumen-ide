//! Watching the project files ([`workspace::FileWatching`] on the local disk): creating,
//! deleting and renaming files and directories (for the tree), and files whose content
//! changed (open tabs are reloaded from them).

use kernel::sync::Locked;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use notify::{EventKind, RecursiveMode, Watcher, event::ModifyKind};
use workspace::{FileWatcher, FileWatching, WatchedDirs};

/// The local disk's watching (`notify`: FSEvents, inotify, ReadDirectoryChangesW).
#[derive(Debug, Default, Clone, Copy)]
pub struct LocalWatching;

impl FileWatching for LocalWatching {
    fn watch(
        &self,
        root: &Path,
        dirs: WatchedDirs,
        wake: Arc<dyn Fn() + Send + Sync>,
    ) -> Option<Box<dyn FileWatcher>> {
        TreeWatcher::start(root, dirs, wake).map(|w| Box::new(w) as Box<dyn FileWatcher>)
    }

    fn watch_files(
        &self,
        files: &[PathBuf],
        wake: Arc<dyn Fn() + Send + Sync>,
    ) -> Option<Box<dyn FileWatcher>> {
        crate::files_watch::FilesWatcher::start(files, wake)
            .map(|w| Box::new(w) as Box<dyn FileWatcher>)
    }
}

/// Paths kept between two looks (each once); past this many (a checkout, an install), they're
/// let go and everything is looked at again instead.
const KEPT: usize = 4096;

/// After too many paths, how long the events must stop before everything is looked at
/// again: once at the end of an install, not at each 4096 of its files.
const QUIET: std::time::Duration = std::time::Duration::from_secs(1);

/// Too many paths heard: when the last event came, and whether a look is waiting for the
/// quiet.
#[derive(Debug)]
struct Storm {
    last: Mutex<std::time::Instant>,
    waiting: AtomicBool,
}

impl Storm {
    fn new() -> Self {
        Self { last: Mutex::new(std::time::Instant::now()), waiting: AtomicBool::new(false) }
    }

    /// Another path past the limit: the look waits for the events to stop (`look`: asks
    /// for it then), on a worker of its own while the storm lasts.
    fn heard(self: &Arc<Self>, look: Arc<dyn Fn() + Send + Sync>) {
        *self.last.locked() = std::time::Instant::now();
        if self.waiting.swap(true, Ordering::AcqRel) {
            return;
        }
        let storm = Arc::clone(self);
        kernel::work::run("watch-quiet", move || {
            loop {
                let since = storm.last.locked().elapsed();
                if since >= QUIET {
                    break;
                }
                std::thread::sleep(QUIET - since);
            }
            storm.waiting.store(false, Ordering::Release);
            look();
        });
    }
}

/// Taken while a watcher registers. The system serves one process's registrations one after
/// another (FSEvents: each a request to `fseventsd`, its cost growing with the number of
/// entries in the executable's folder — ~250 ms beside 150k files, as in `target/debug/deps`),
/// so waiting here costs nothing more, and a project closed before its turn (switched away
/// from at once) is never registered at all instead of delaying the next one's.
// process-wide: the system serves one process's watchers.
static REGISTERING: Mutex<()> = Mutex::new(());

/// The watchers registered so far (what the tests count).
#[cfg(test)]
// process-wide: the system serves one process's watchers.
static REGISTERED: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// Paths heard, each once, until taken.
#[derive(Debug, Default)]
struct Heard(Mutex<BTreeSet<PathBuf>>);

impl Heard {
    /// Kept; `false` if there are too many (they're let go: look at everything again).
    fn add(&self, path: PathBuf) -> bool {
        let mut paths = self.0.locked();
        if paths.len() >= KEPT {
            paths.clear();
            return false;
        }
        paths.insert(path);
        true
    }

    fn take(&self) -> Vec<PathBuf> {
        std::mem::take(&mut *self.0.locked()).into_iter().collect()
    }
}

/// What happens to the tree (the affected paths), plus waking the UI.
pub struct TreeWatcher {
    /// Filled in the background (starting FSEvents blocks for a moment, not on the UI
    /// thread); dropped with the tree watcher.
    _watcher: Arc<Mutex<Option<notify::RecommendedWatcher>>>,
    changed: Arc<Heard>,
    /// Files written (their content may have changed: a download, another program).
    written: Arc<Heard>,
    /// Files right inside the project's own folder, written.
    own_written: Arc<Heard>,
    /// Something changed inside a repository's own folder (`.git`: a commit, a checkout):
    /// what's committed may differ.
    vcs: Arc<AtomicBool>,
    /// It just started watching (registering takes a while): what changed before may have
    /// been missed.
    started: Arc<AtomicBool>,
}

impl std::fmt::Debug for TreeWatcher {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("TreeWatcher")
    }
}

/// An event that only tells of a file opened or read (Linux hears those; the other systems
/// don't): a file closed after it was written still is a write.
fn only_read(kind: &EventKind) -> bool {
    use notify::event::{AccessKind, AccessMode};
    matches!(kind, EventKind::Access(access) if *access != AccessKind::Close(AccessMode::Write))
}

impl TreeWatcher {
    /// Watches `root`; `dirs`: the repositories' own folders (`.git`, from the version
    /// control modules), and those of the project's own folder that are the user's.
    pub fn start(
        root: &Path,
        dirs: WatchedDirs,
        waker: Arc<dyn Fn() + Send + Sync>,
    ) -> Option<Self> {
        let (watcher, handler) = Self::hearing(root, dirs, Arc::clone(&waker));
        let weak = Arc::downgrade(&watcher._watcher);
        let root = root.to_path_buf();
        let live = Arc::clone(&watcher.started);
        // own thread: the disk's changes under the open project, for as long as it's open.
        #[allow(clippy::disallowed_methods)]
        let spawned = std::thread::Builder::new().name("tree-watch".into()).spawn(move || {
            // One registration at a time, the project still open when its turn comes.
            let _turn = REGISTERING.locked();
            let slot = weak.upgrade()?;
            let mut system = notify::recommended_watcher(handler)
                .inspect_err(|e| tracing::warn!(error = %e, "can't watch the tree"))
                .ok()?;
            system
                .watch(&root, RecursiveMode::Recursive)
                .inspect_err(|e| tracing::warn!(root = %root.display(), error = %e, "can't watch"))
                .ok()?;
            #[cfg(test)]
            REGISTERED.fetch_add(1, Ordering::SeqCst);
            // Closed meanwhile: the watcher drops here, with the last handle on its slot.
            *slot.lock().ok()? = Some(system);
            live.store(true, Ordering::Relaxed);
            waker();
            Some(())
        });
        spawned.ok()?;
        Some(watcher)
    }

    /// The watcher, not yet watching, and what hears the system's events for it (what
    /// [`Self::start`] registers; the tests give it events of their own).
    fn hearing(
        root: &Path,
        dirs: WatchedDirs,
        waker: Arc<dyn Fn() + Send + Sync>,
    ) -> (Self, impl Fn(notify::Result<notify::Event>) + Send + 'static) {
        let (changed, written) = (Arc::<Heard>::default(), Arc::<Heard>::default());
        let own_written = Arc::<Heard>::default();
        let vcs = Arc::new(AtomicBool::new(false));
        let started = Arc::new(AtomicBool::new(false));
        let overflowed = Arc::clone(&started);
        let storm_waker = Arc::clone(&waker);
        let look: Arc<dyn Fn() + Send + Sync> = Arc::new(move || {
            overflowed.store(true, Ordering::Relaxed);
            storm_waker();
        });
        let hearer = Hearer {
            changed: Arc::clone(&changed),
            written: Arc::clone(&written),
            own_written: Arc::clone(&own_written),
            vcs: Arc::clone(&vcs),
            rescan: Arc::clone(&started),
            storm: Arc::new(Storm::new()),
            look,
            waker,
            dirs,
            inside: root.to_path_buf(),
        };
        let handler = move |event: notify::Result<notify::Event>| hearer.hear(event);
        let slot = Arc::new(Mutex::new(None));
        (Self { _watcher: slot, changed, written, own_written, vcs, started }, handler)
    }
}

/// What hears the system's events for a watcher: where it keeps what it heard (changed,
/// written, written in our own folders), whether the repository's folder changed, whether
/// everything is to be looked at again (events dropped, too many heard), and what it wakes.
struct Hearer {
    changed: Arc<Heard>,
    written: Arc<Heard>,
    own_written: Arc<Heard>,
    vcs: Arc<AtomicBool>,
    rescan: Arc<AtomicBool>,
    storm: Arc<Storm>,
    /// Looks at everything again (too many heard at once).
    look: Arc<dyn Fn() + Send + Sync>,
    waker: Arc<dyn Fn() + Send + Sync>,
    dirs: WatchedDirs,
    inside: PathBuf,
}

impl Hearer {
    /// An event heard (only what was kept wakes the loop: our own folders' writes — the
    /// repository's index refreshed by our `git status`, the sessions, the caches — wake
    /// nothing).
    fn hear(&self, event: notify::Result<notify::Event>) {
        let Ok(mut event) = event else { return };
        // A file opened or read changes nothing; on Linux they are heard too, and reading
        // `.git` (its `HEAD`, its refs) would be heard as a change of it, read again: a loop
        // that never ends.
        if only_read(&event.kind) {
            return;
        }
        // The system dropped events (too many at once, under load): everything is looked at
        // again, as when watching starts.
        if event.need_rescan() {
            self.rescan.store(true, Ordering::Relaxed);
            (self.waker)();
            return;
        }
        // A save's temporary file is nothing to anyone.
        event.paths.retain(|p| !crate::own_saves::is_temporary(p));
        if event.paths.is_empty() {
            return;
        }
        if self.in_vcs(&event.paths) && !self.vcs.swap(true, Ordering::Relaxed) {
            (self.waker)();
        }
        let structural = matches!(
            event.kind,
            EventKind::Create(_) | EventKind::Remove(_) | EventKind::Modify(ModifyKind::Name(_))
        );
        // Written in place or put there (a temporary file renamed over it).
        let written = matches!(event.kind, EventKind::Create(_) | EventKind::Modify(_));
        let mut heard = written && self.heard_written(&event.paths);
        if written && !structural && heard {
            (self.waker)();
        }
        if !structural {
            return;
        }
        heard |= self.heard_entries(event.paths);
        if heard {
            (self.waker)();
        }
    }

    /// `.git/HEAD`, refs, the index: the gutter's committed texts may be out of date (a lock
    /// being written isn't a change yet).
    fn in_vcs(&self, paths: &[PathBuf]) -> bool {
        let in_vcs_dir =
            |c: std::path::Component<'_>| self.dirs.vcs.iter().any(|d| c.as_os_str() == *d);
        paths
            .iter()
            .any(|p| p.components().any(in_vcs_dir) && !p.extension().is_some_and(|e| e == "lock"))
    }

    /// The repository's folder and our own change often (but for the user's files in ours:
    /// the consoles').
    fn internal(&self, path: &Path) -> bool {
        self.dirs.internal(path.strip_prefix(&self.inside).unwrap_or(path))
    }

    /// `path` kept in `heard`; too many to keep: everything is looked at again instead.
    fn kept(&self, heard: &Heard, path: PathBuf) {
        if !heard.add(path) {
            self.storm.heard(Arc::clone(&self.look));
        }
    }

    /// Files written: only files (a folder is "modified" when an entry in it comes or goes —
    /// our save's temporary file renamed in it —, which writes nothing of anyone's; its
    /// entries are told as such), asked on this thread; our own folders' files apart (too
    /// many of these is no reason to look at the whole project again). Whether any was kept.
    fn heard_written(&self, paths: &[PathBuf]) -> bool {
        let mut heard = false;
        for path in paths.iter().filter(|p| !self.internal(p) && !p.is_dir()) {
            self.kept(&self.written, path.clone());
            heard = true;
        }
        for path in paths {
            let relative = path.strip_prefix(&self.inside).unwrap_or(path);
            if workspace::WatchedDirs::own_file(relative) && self.internal(path) {
                self.own_written.add(path.clone());
                heard = true;
            }
        }
        heard
    }

    /// Entries that came, went or were renamed: kept unless internal, or a file a save of
    /// ours put in its own place (written, above; the same entry) or the folder it's in (the
    /// same entries). Whether any was kept.
    fn heard_entries(&self, paths: Vec<PathBuf>) -> bool {
        let mut heard = false;
        for path in paths {
            let ours = matches!(
                crate::own_saves::heard(&path),
                crate::own_saves::Heard::Replaced | crate::own_saves::Heard::Holder
            );
            if !self.internal(&path) && !ours {
                self.kept(&self.changed, path);
                heard = true;
            }
        }
        heard
    }
}

impl FileWatcher for TreeWatcher {
    fn drain_written(&self) -> Vec<PathBuf> {
        self.written.take()
    }

    fn drain_own_written(&self) -> Vec<PathBuf> {
        self.own_written.take()
    }

    fn take_rescan(&self) -> bool {
        self.started.swap(false, Ordering::Relaxed)
    }

    fn take_vcs_changed(&self) -> bool {
        self.vcs.swap(false, Ordering::Relaxed)
    }

    fn drain_changed(&self) -> Vec<PathBuf> {
        self.changed.take()
    }
}

#[cfg(test)]
#[path = "../tests/unit/watch.rs"]
mod tests;
