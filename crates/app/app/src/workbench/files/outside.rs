//! The files open outside the project (or with none open): the project's watcher doesn't hear
//! them, so they're watched alone (`FileWatching::watch_files`: a stat of each now and then,
//! never their folders), a watcher made again only when the set of them changes — and their
//! tabs follow what another program writes as a project's do.

use super::*;

/// The files watched (sorted, each once) and their watcher.
#[derive(Debug)]
pub(in crate::workbench) struct OutsideWatch {
    files: Vec<PathBuf>,
    watcher: Box<dyn workspace::FileWatcher>,
    /// Which of `files` a tab still holds, asked each frame (kept: nothing made for it).
    held: Vec<bool>,
}

impl OutsideWatch {
    fn new(files: Vec<PathBuf>, watcher: Box<dyn workspace::FileWatcher>) -> Self {
        Self { files, watcher, held: Vec::new() }
    }

    /// `open` are exactly the files watched.
    fn watches<'a>(&mut self, open: impl Iterator<Item = &'a Path>) -> bool {
        self.held.clear();
        self.held.resize(self.files.len(), false);
        for path in open {
            match self.files.binary_search_by(|f| f.as_path().cmp(path)) {
                Ok(i) => self.held[i] = true,
                Err(_) => return false,
            }
        }
        self.held.iter().all(|h| *h)
    }
}

impl Workbench {
    /// The open files no project watches: the tabs' files outside its root, or all of them
    /// with none open (not a module's view, nor an untitled tab).
    fn files_outside(&self) -> impl Iterator<Item = &Path> {
        let root = self.project.as_ref().map(|p| p.root_path());
        all_tabs(&self.tabs, &self.editors.groups)
            .filter(|t| t.untitled.is_none())
            .filter_map(|t| t.doc.path())
            .filter(move |p| !disk::is_virtual(p) && root.is_none_or(|r| !p.starts_with(r)))
    }

    /// The files outside the project watched as the tabs are now: a watcher made only when
    /// they changed (nothing made each frame: the tabs compared with what's watched).
    pub(in crate::workbench) fn watch_outside_files(&mut self) {
        let mut watch = self.watchers.outside.take();
        let same = match &mut watch {
            Some(watch) => watch.watches(self.files_outside()),
            None => self.files_outside().next().is_none(),
        };
        if same {
            self.watchers.outside = watch;
            return;
        }
        // The old one goes first (its looks stop).
        drop(watch);
        let mut files: Vec<PathBuf> = self.files_outside().map(Path::to_path_buf).collect();
        files.sort();
        files.dedup();
        if files.is_empty() {
            return;
        }
        let waker: Arc<dyn Fn() + Send + Sync> = match &self.from_app.waker {
            Some(w) => Arc::clone(&w.0),
            None => Arc::new(|| {}),
        };
        // Can't be watched: kept as asked all the same, so it isn't tried again each frame.
        let watcher =
            self.ports.watching.watch_files(&files, waker).unwrap_or_else(|| Box::new(Unwatched));
        self.watchers.outside = Some(OutsideWatch::new(files, watcher));
    }

    /// What was written to the files outside the project: their tabs read again (all of them
    /// once the watching starts: what was written before it was missed). `true`: a redraw.
    pub(in crate::workbench) fn poll_outside_files(&mut self) -> bool {
        let Some(watch) = &self.watchers.outside else { return false };
        let written = if watch.watcher.take_rescan() {
            let _ = watch.watcher.drain_written();
            watch.files.clone()
        } else {
            watch.watcher.drain_written()
        };
        self.reload_written(&written)
    }
}

/// Files that can't be watched here: nothing ever heard.
#[derive(Debug)]
struct Unwatched;

impl workspace::FileWatcher for Unwatched {
    fn drain_changed(&self) -> Vec<PathBuf> {
        Vec::new()
    }

    fn drain_written(&self) -> Vec<PathBuf> {
        Vec::new()
    }

    fn take_rescan(&self) -> bool {
        false
    }

    fn take_vcs_changed(&self) -> bool {
        false
    }
}
