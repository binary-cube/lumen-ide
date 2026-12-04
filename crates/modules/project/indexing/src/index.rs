//! A project's index as the editor asks it: what it shares between windows, when it rests and is let go, its searches, what it follows, what it reports.

use super::*;

/// The indexer, shared with the feed's thread.
pub(crate) struct Shared {
    pub(crate) indexer: ProjectIndexer,
    /// The project's identity (its parts in the Task Manager go by it).
    pub(crate) id: kernel::ProjectId,
    pub(crate) root: PathBuf,
    /// Its builds as operations (for the Task Manager), and the one followed now.
    pub(crate) activities: Activities,
    pub(crate) following: Mutex<Following>,
    /// What the feed's queue merged (filled once the feed runs).
    pub(crate) stats: Mutex<Option<kernel::SharedQueue<Work>>>,
    /// Behind another project's window, or left: its wait to let go of the index.
    pub(crate) behind: Mutex<Option<kernel::work::Later>>,
    pub(crate) me: Weak<Shared>,
}

/// How long a project stays behind another's before its index leaves the memory.
pub(crate) const REST_AFTER: std::time::Duration = std::time::Duration::from_secs(120);

/// How long a project's window stays left (another program in front, minimized) before its
/// index leaves the memory: longer, it may be the one the user comes back to.
pub(crate) const LEFT_AFTER: std::time::Duration = std::time::Duration::from_secs(600);

impl Shared {
    /// Its window came in front: its index back, the others' on their way out.
    pub(crate) fn brought_forward(&self) {
        for other in OPEN.all() {
            if other.id != self.id {
                other.rest_after(REST_AFTER);
            }
        }
        self.slot().take();
        self.indexer.wake();
    }

    /// Its window lost the keyboard.
    pub(crate) fn left(&self) {
        self.rest_after(LEFT_AFTER);
    }

    /// Its index leaves the memory after `wait` (unless it rests sooner already, or comes
    /// forward meanwhile).
    pub(crate) fn rest_after(&self, wait: std::time::Duration) {
        #[cfg(test)]
        let wait = tests::WAIT.with(std::cell::Cell::get).unwrap_or(wait);
        let me = self.me.clone();
        kernel::work::Later::sooner(
            &mut self.slot(),
            ("index-rest", wait, move || {
                if let Some(me) = me.upgrade() {
                    me.indexer.rest();
                }
            }),
        );
    }

    pub(crate) fn slot(&self) -> std::sync::MutexGuard<'_, Option<kernel::work::Later>> {
        self.behind.locked()
    }
}

impl Sink for Shared {
    fn wants(&self, path: &Path) -> bool {
        self.indexer.wants(path)
    }
    fn indexed_under(&self, dir: &Path) -> Vec<PathBuf> {
        let index = self.indexer.index();
        let Ok(index) = index.read() else { return Vec::new() };
        index.files().filter(|(p, _)| p.starts_with(dir)).map(|(p, _)| p.to_path_buf()).collect()
    }
    fn changed(&self, paths: Vec<PathBuf>) {
        self.indexer.changed(paths);
    }
    fn refresh(&self) {
        self.indexer.refresh();
    }
    fn rebuild(&self) {
        self.indexer.rebuild();
    }
    fn mark_busy(&self) {
        self.indexer.mark_busy();
    }
}

pub(crate) struct Index {
    /// The declarations and the text (with the feed keeping them up to date), if any
    /// language declares things.
    pub(crate) declarations: Option<(Arc<Shared>, Feed)>,
    pub(crate) paths: paths::Paths,
    /// The declarations without an indexer: none.
    // shared with workers: the type the `ProjectIndex` contract gives its readers.
    pub(crate) empty: Arc<RwLock<SymbolIndex>>,
    pub(crate) _forward_or_left: Vec<kernel::Subscription>,
    pub(crate) _marks_changed: Option<kernel::Subscription>,
    /// What the project's searches remember (held here: gone with the project).
    pub(crate) _search: Arc<search_view::SearchMemory>,
}

impl std::fmt::Debug for Index {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Index").field("paths", &self.paths).finish_non_exhaustive()
    }
}

impl Index {
    pub(crate) fn indexer(&self) -> Option<&ProjectIndexer> {
        self.declarations.as_ref().map(|(shared, _)| &shared.indexer)
    }
}

/// Searches nothing (no language declares things).
pub(crate) struct NoText;

impl CodeSearch for NoText {
    fn search(&self, _: &text_search::SearchQuery) -> Vec<text_search::Hit> {
        Vec::new()
    }
    fn related(&self, _: &str, _: u32, _: usize) -> Vec<text_search::Hit> {
        Vec::new()
    }
    fn is_semantic(&self) -> bool {
        false
    }
}

impl ProjectIndex for Index {
    // shared with workers: the contract's own type (the indexer writes it, its readers read).
    fn symbols(&self) -> Arc<RwLock<SymbolIndex>> {
        self.indexer().map_or_else(|| Arc::clone(&self.empty), ProjectIndexer::index)
    }
    fn text(&self) -> Arc<dyn CodeSearch> {
        self.indexer()
            .map_or_else(|| Arc::new(NoText) as Arc<dyn CodeSearch>, ProjectIndexer::search_api)
    }
    fn is_busy(&self) -> bool {
        self.indexer().is_some_and(ProjectIndexer::is_busy)
    }
    fn take_updated(&self) -> Vec<std::path::PathBuf> {
        self.indexer().map(ProjectIndexer::take_updated).unwrap_or_default()
    }
    fn builds_finished(&self) -> u64 {
        self.indexer().map_or(0, |i| i.usage().built.load(std::sync::atomic::Ordering::Relaxed))
    }
    fn sync_model(&self) -> bool {
        let Some(indexer) = self.indexer() else { return false };
        let model = semantic::model();
        if indexer.is_semantic() && model.is_none() {
            // Turned off, or let go while unused: the index drops it too (only then is its
            // memory released).
            indexer.release_embedder();
            // Now the model's last holder let it go: its memory can return to the system.
            kernel::memory::release_free();
            return true;
        }
        match model {
            Some(model) if !indexer.is_semantic() => {
                indexer.set_embedder(model);
                true
            }
            _ => false,
        }
    }
    fn stats(&self) -> QueueStats {
        self.declarations.as_ref().map(|(_, feed)| feed.stats()).unwrap_or_default()
    }
    fn ensure_paths(&self) -> bool {
        self.paths.ensure()
    }
    fn take_paths_built(&self) -> bool {
        self.paths.take_built()
    }
    fn take_search_ready(&self) -> bool {
        self.declarations.as_ref().is_some_and(|(shared, _)| shared.indexer.take_search_loaded())
    }
    fn paths_first_build(&self) -> bool {
        self.paths.first_build()
    }
    fn find_paths(&self, query: &workspace::PathQuery<'_>) -> workspace::PathResults {
        self.paths.find(query)
    }
    fn files(&self) -> Option<Arc<Vec<String>>> {
        self.paths.files()
    }
    fn peek_files(&self) -> Option<Arc<Vec<String>>> {
        self.paths.peek()
    }
    fn peek_folders(&self) -> Option<Arc<Vec<String>>> {
        self.paths.peek_folders()
    }
    fn peek_ignored(&self) -> Option<Arc<Vec<String>>> {
        self.paths.peek_ignored()
    }
    fn release_idle(&self) -> bool {
        let model = semantic::release_if_idle();
        if model {
            tracing::debug!("the semantic model released (no searches)");
        }
        let paths = self.paths.release_if_idle();
        if paths {
            tracing::debug!("the file index released (unused)");
        }
        model || paths
    }
}

/// The indexer's builds followed as operations: the last build seen, and the one running
/// (its operation, the files counted so far).
#[derive(Debug, Default)]
pub(crate) struct Following {
    pub(crate) builds: u64,
    pub(crate) current: Option<(u128, u64)>,
}

impl Shared {
    /// The indexer's builds since the last look, as operations: one started (a quick one
    /// started and ended between two looks is shown ended), advanced, ended.
    pub(crate) fn follow_builds(&self, usage: &indexer::Usage, name: &str) {
        use std::sync::atomic::Ordering::Relaxed;
        let Ok(mut following) = self.following.lock() else { return };
        let (builds, built) = (usage.builds.load(Relaxed), usage.built.load(Relaxed));
        if builds > following.builds {
            if let Some((id, _)) = following.current.take() {
                self.activities.end(id, Outcome::Done);
            }
            let total = Some(usage.files.load(Relaxed)).filter(|t| *t > 0);
            let id = self
                .activities
                .start((Some(self.id), ActivityKind::Index), (name, ActivityUnit::Files, total));
            following.current = Some((id, 0));
            following.builds = builds;
        }
        if let Some((id, counted)) = following.current {
            let done = usage.files_done.load(Relaxed);
            if done > counted {
                self.activities.advance(id, done - counted);
                following.current = Some((id, done));
            }
            if built >= builds {
                self.activities.end(id, Outcome::Done);
                following.current = None;
            }
        }
    }
}

/// What the open indexes hold (files, declarations) and what their queues merged; what
/// each read and wrote, its CPU (its own thread's: the project's), its builds.
#[derive(Debug)]
pub(crate) struct Reporter;

impl ResourceReporter for Reporter {
    fn report(&self) -> Vec<ResourceUse> {
        OPEN.all()
            .iter()
            .map(|shared| {
                let name = shared.root.file_name().map(|n| n.to_string_lossy().into_owned());
                let name = i18n::tr!("tasks.project_index", project = name.unwrap_or_default());
                let project = shared.root.file_name().map(|n| n.to_string_lossy().into_owned());
                let mut part = ResourceUse::new(name, MANIFEST.id.as_str());
                part.threads = vec!["indexer", "index-queue"];
                part.group = workbench_model::resources::INDEXING;
                part.project = Some(shared.id);
                let usage = shared.indexer.usage();
                let load =
                    |a: &std::sync::atomic::AtomicU64| a.load(std::sync::atomic::Ordering::Relaxed);
                part.read = Some(load(&usage.read));
                part.written = Some(load(&usage.written));
                part.cpu = Some(std::time::Duration::from_nanos(load(&usage.cpu)));
                shared.follow_builds(&usage, &project.unwrap_or_default());
                shared.activities.report(&mut part);
                let files = shared.indexer.index().read().map_or(0, |i| i.files().count());
                let stats = shared
                    .stats
                    .lock()
                    .ok()
                    .and_then(|q| q.as_ref().map(kernel::SharedQueue::stats))
                    .unwrap_or_default();
                part.detail = i18n::tr!(
                    "tasks.project_index_detail",
                    files = files,
                    merged = stats.merged,
                    received = stats.received
                );
                part
            })
            .collect()
    }
}
