//! The project's paths index (files and folders: Go to File, the home screen's search, the
//! project search's folders, the filtered file lists): built on a thread of its own
//! (`file-index`) when first asked, marked out of date by the project's events (entries made,
//! removed, renamed; a rescan; a batch of changes ended) and rebuilt on its next use (the old
//! one serving meanwhile), let go after a while unused.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use kernel::{EventBus, Subscription};
use workspace::events::{
    BulkChangeEnded, EntriesChanged, EntriesDeleted, EntriesRescan, FileRenamed, ReindexRequested,
};
use workspace::{PathIndex, PathQuery, PathResults};

/// How many files are indexed at most.
pub const LIMIT: usize = workspace::search::FILE_LIMIT;
/// How long the index is kept unused before it's let go (rebuilt on the next search).
const IDLE: Duration = Duration::from_secs(10 * 60);

#[derive(Default)]
struct State {
    files: Option<Arc<Vec<String>>>,
    folders: Option<Arc<Vec<String>>>,
    /// The files `.gitignore` leaves out (found by name only).
    ignored: Option<Arc<Vec<String>>>,
    building: kernel::work::Pending<PathIndex>,
    used: Option<Instant>,
    /// Entries were made / removed since it was built: rebuilt on its next use.
    stale: bool,
    /// A build finished since [`Paths::take_built`] was last asked.
    built: bool,
}

pub struct Paths {
    root: PathBuf,
    wake: kernel::Wake,
    marks: workspace::marks::ProjectMarks,
    state: Mutex<State>,
    /// What the project's events said since the state was last looked at, taken then.
    heard: Arc<Heard>,
    _subscriptions: Vec<Subscription>,
}

/// What the project's events tell the index (on whoever publishes them): flags only, the
/// state taking them in when it's next looked at.
#[derive(Default)]
struct Heard {
    /// Entries were made, removed or renamed: rebuilt on its next use.
    stale: AtomicBool,
    /// A reindex from scratch was asked: forgotten.
    forget: AtomicBool,
}

impl std::fmt::Debug for Paths {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Paths").field("root", &self.root).finish_non_exhaustive()
    }
}

/// `path` is a `.gitignore`: it says what the index lists.
fn is_rules(path: &Path) -> bool {
    path.file_name().is_some_and(|name| name == ".gitignore")
}

impl Paths {
    /// The index of `root`'s paths, marked out of date by `events`.
    pub fn new(
        (root, marks): (&Path, workspace::marks::ProjectMarks),
        (events, wake): (&EventBus, kernel::Wake),
    ) -> Self {
        let heard: Arc<Heard> = Arc::default();
        let stale = |heard: &Arc<Heard>| {
            let heard = Arc::clone(heard);
            move || heard.stale.store(true, Ordering::Release)
        };
        let (saved, written) = (stale(&heard), stale(&heard));
        let (changed, deleted, renamed, rescan, ended, remarked) = (
            stale(&heard),
            stale(&heard),
            stale(&heard),
            stale(&heard),
            stale(&heard),
            stale(&heard),
        );
        let forget = Arc::clone(&heard);
        // The project's own events (its bus): nothing of another project's comes here.
        let subscriptions = vec![
            events.subscribe(move |_: &EntriesChanged| changed()),
            events.subscribe(move |_: &EntriesDeleted| deleted()),
            events.subscribe(move |_: &FileRenamed| renamed()),
            events.subscribe(move |_: &EntriesRescan| rescan()),
            // What's left out of the list changed: saved here, or written by another program.
            events.subscribe(move |e: &document::events::FileSaved| {
                if is_rules(&e.path) {
                    saved();
                }
            }),
            events.subscribe(move |e: &workspace::events::FilesWritten| {
                if e.paths.iter().any(|p| is_rules(p)) {
                    written();
                }
            }),
            events.subscribe(move |_: &BulkChangeEnded| ended()),
            events.subscribe(move |_: &workspace::events::PathMarksChanged| remarked()),
            // From scratch: forgotten, built again when asked.
            events.subscribe(move |_: &ReindexRequested| {
                forget.forget.store(true, Ordering::Release)
            }),
        ];
        let state = Mutex::default();
        Self { marks, root: root.to_path_buf(), wake, state, heard, _subscriptions: subscriptions }
    }

    /// The state, with what the events said since taken in.
    fn state(&self) -> Option<MutexGuard<'_, State>> {
        let mut state = self.state.lock().ok()?;
        if self.heard.forget.swap(false, Ordering::AcqRel) {
            *state = State::default();
        }
        if self.heard.stale.swap(false, Ordering::AcqRel) {
            state.stale = true;
        }
        Some(state)
    }

    /// Starts building the index in the background, if it's missing or out of date (and not
    /// being built already). `true` if a build started.
    pub fn ensure(&self) -> bool {
        let Some(mut state) = self.state() else { return false };
        state.used = Some(Instant::now());
        if (state.files.is_some() && !state.stale) || state.building.is_busy() {
            return false;
        }
        state.stale = false;
        let root = self.root.clone();
        let marks = self.marks.get();
        state.building.set_waker(&Some(Arc::clone(&self.wake)));
        state.building.start("file-index", move || {
            let started = Instant::now();
            let found = workspace::search::index_marked(
                (&root, &fs_local::LocalFileSystem),
                (LIMIT, &marks),
            );
            let index = found.unwrap_or_else(|e| {
                tracing::warn!(root = %root.display(), error = %e, "can't index");
                PathIndex::default()
            });
            tracing::debug!(
                files = index.files.len(),
                folders = index.folders.len(),
                elapsed = ?started.elapsed(),
                "files indexed"
            );
            index
        });
        true
    }

    /// A build finished since the last call (taken in: what shows paths refreshes).
    pub fn take_built(&self) -> bool {
        let Some(mut state) = self.state() else { return false };
        if let Some(index) = state.building.take() {
            state.files = Some(Arc::new(index.files));
            state.folders = Some(Arc::new(index.folders));
            state.ignored = Some(Arc::new(index.ignored));
            state.built = true;
        }
        std::mem::take(&mut state.built)
    }

    /// Being built, with nothing to serve yet (the search shows "indexing…").
    pub fn first_build(&self) -> bool {
        self.state().is_some_and(|s| s.building.is_busy() && s.files.is_none())
    }

    /// The project's files (relative, with `/`), if indexed; counts as a use.
    pub fn files(&self) -> Option<Arc<Vec<String>>> {
        let mut state = self.state()?;
        if state.files.is_some() {
            state.used = Some(Instant::now());
        }
        state.files.clone()
    }

    /// The files without counting as a use.
    pub fn peek(&self) -> Option<Arc<Vec<String>>> {
        self.state()?.files.clone()
    }

    /// The folders without counting as a use.
    pub fn peek_folders(&self) -> Option<Arc<Vec<String>>> {
        self.state()?.folders.clone()
    }

    /// The files `.gitignore` leaves out, without counting as a use.
    pub fn peek_ignored(&self) -> Option<Arc<Vec<String>>> {
        self.state()?.ignored.clone()
    }

    /// The one path search (folders and files, fuzzy; the ignored files by name too):
    /// empty until indexed.
    pub fn find(&self, query: &PathQuery<'_>) -> PathResults {
        let Some(files) = self.files() else { return PathResults::default() };
        let folders = self.peek_folders().unwrap_or_default();
        let ignored = self.peek_ignored().unwrap_or_default();
        workspace::search_paths_with((&files, &ignored, &folders), query)
    }

    /// Lets the index go after a while unused. `true` if it did.
    pub fn release_if_idle(&self) -> bool {
        let Some(mut state) = self.state() else { return false };
        if state.used.is_some_and(|t| t.elapsed() > IDLE) && !state.building.is_busy() {
            *state = State::default();
            return true;
        }
        false
    }
}

#[cfg(test)]
#[path = "../tests/unit/paths.rs"]
mod tests;
