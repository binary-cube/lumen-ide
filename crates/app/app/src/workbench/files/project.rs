//! A project opened and closed in the window: its data made and let go, its services attached.

use super::*;

impl Workbench {
    pub fn open_project(&mut self, root: &Path) -> io::Result<()> {
        let started = std::time::Instant::now();
        let root = simplify_path(self.ports.disk.canonical(root)?);
        let tree = open_project(
            root,
            &listing::ListedFs::new(&*self.ports.disk, &self.support.project_services),
        )?;
        tracing::info!(root = %tree.root_path().display(), "project opened");
        if self.keeping.remember_projects {
            slow("recent", || {
                crate::recent::add(tree.root_path());
                self.home.recent = self.recent_projects();
            });
        }
        slow("previous project", || self.drop_project_data());
        // Its own settings, in its folder (`<project dir>/project.toml`, the other tables kept).
        let file = kernel::paths::project_data(tree.root_path()).join("project.toml");
        let store = (self.ports.project_settings)(file);
        self.data.settings = Some(Arc::new(settings_model::SettingsService::new(store)));
        // The project's files changing, counted (what's gathered from them follows).
        let vcs_dirs = self.support.vcs.iter().filter_map(|v| v.metadata_dir()).collect();
        let counted = self.data.generations.follow(&self.data.events, tree.root_path(), vcs_dirs);
        self.data.subscriptions.extend(counted);
        let reads = self.data.disk_reads.follow(&self.data.events);
        self.data.subscriptions.extend(reads);
        slow("symbol index", || self.start_symbol_index(tree.root_path().to_path_buf()));
        slow("repository", || self.open_repository(tree.root_path()));
        let waker: Arc<dyn Fn() + Send + Sync> = match &self.from_app.waker {
            Some(w) => Arc::clone(&w.0),
            None => Arc::new(|| {}),
        };
        let dirs = workspace::WatchedDirs {
            vcs: self.support.vcs.iter().filter_map(|v| v.metadata_dir()).collect(),
            own: self.support.project_services.iter().flat_map(|s| s.own_dirs()).copied().collect(),
        };
        self.watchers.tree =
            slow("watcher", || self.ports.watching.watch(tree.root_path(), dirs, waker));
        self.data.described = Some(slow("described", || crate::recent::describe(tree.root_path())));
        self.project = Some(tree);
        let root = self.project.as_ref().map(|p| p.root_path().to_path_buf());
        if let Some(root) = root.as_ref() {
            slow("project services attached", || self.attach_project_services(root));
            // What the services know beyond the disk (a remote project's files), in the app's
            // tree. Not announced: the project panel lists it after this, the services
            // attached, and an announced root would have the indexes walk the whole project
            // again (they start with their own walk).
            slow("own entries", || self.relist_own(root));
        }
        if let Some(root) = root {
            slow("levels", || self.load_levels(&root));
            slow("frameworks", || self.load_frameworks(&root));
        }
        self.data.recent_files = self
            .project
            .as_ref()
            .map(|p| self.keeping.recent_writes.load(p.root_path()))
            .unwrap_or_default();
        // The project panel (the tree's module) shows the new project.
        self.show_side_panel(PROJECT_TOOL);
        self.layout();
        if let Some(root) = self.project.as_ref().map(|p| p.root_path().to_path_buf()) {
            slow("announced", || {
                self.data.events.publish(&workspace::events::ProjectOpened { root })
            });
        }
        tracing::info!(elapsed = ?started.elapsed(), "project ready");
        Ok(())
    }

    /// Everything from the previous project goes away: its data (indexes, results,
    /// histories, its events and their subscriptions — the modules' services, its language
    /// servers), its bottom windows (its shells, its Git log…: made for it, they'd keep
    /// showing and following it; its session already kept the ones that come back) and what
    /// its panels kept of themselves (its session has it).
    pub(super) fn drop_project_data(&mut self) {
        self.data = ProjectData::new();
        self.following.entry_changes = entry_events::EntryChanges::listen(&self.data.events);
        self.set_bottom(None);
        self.tools.windows.clear();
        self.tools.mementos.clear();
        self.keeping.keeper.reset();
        self.theming.project = None;
    }

    /// File › Close Project, once its tabs are closed (their changes asked about) and its
    /// session saved: the project goes as a whole — its data, its watcher, its windows and
    /// panels — and the window shows the start screen, the project first among the recent
    /// ones. Nothing of it is left behind (another window's same project keeps its own).
    pub fn close_project(&mut self) {
        let Some(tree) = self.project.take() else { return };
        let root = tree.root_path().to_path_buf();
        drop(tree);
        tracing::info!(root = %root.display(), "project closed");
        if self.keeping.remember_projects {
            crate::recent::add(&root);
        }
        self.watchers.tree = None;
        self.drop_project_data();
        // Its panels (the tree, the structure…) were made for it: made again when shown.
        self.tools.sides.clear();
        self.tools.parked.clear();
        self.move_focus(Focus::Editor);
        // What pointed into it.
        self.history = super::super::parts::History::default();
        self.file_work.fetching.clear();
        self.file_work.opening.clear();
        self.going_to.line = None;
        self.going_to.place = None;
        self.file_work.beside_compare = None;
        self.menu_asked.context = None;
        self.status_area.progress.clear();
        self.memos.index_memory.set(None);
        // The start screen: the recent projects, its filter empty.
        self.home.recent = self.recent_projects();
        self.home.files = None;
        self.home.picker.clear_query();
        self.layout();
        // The Task Manager no longer lists it.
        self.refresh_task_data();
    }

    /// The modules' project services start following this project (their subscriptions end
    /// with its data).
    pub(super) fn attach_project_services(&mut self, root: &Path) {
        let Some(storage) = crate::config::project_data_dir(root) else { return };
        let support = Arc::clone(&self.support);
        let wake: Arc<dyn Fn() + Send + Sync> = match &self.from_app.waker {
            Some(w) => Arc::clone(&w.0),
            None => Arc::new(|| {}),
        };
        // The project's own events (a cheap handle on its bus).
        let events = self.data.events.clone();
        let id = self.data.id;
        let languages = Arc::clone(&support);
        self.data.notifier.set_wake(Arc::clone(&wake));
        let notifier: Arc<dyn workbench_model::Notifier> = self.data.notifier.clone();
        let project = workbench_model::ProjectContext {
            id,
            root,
            storage: &storage,
            events: &events,
            marks: self.data.marks.clone(),
            wake,
            settings: self.data.settings.clone(),
            language_of: Arc::new(move |path: &Path| language_id(&languages, path)),
            quality_tools: support.quality_tools.clone(),
            text_formatters: support.text_formatters.clone(),
            notifier,
        };
        for service in &support.project_services {
            let started = std::time::Instant::now();
            let subscriptions = service.attach(&project);
            if started.elapsed() >= SLOW_STEP {
                // Its type's name (our code's): which module's service it is.
                tracing::info!(?service, elapsed = ?started.elapsed(), "a project service attached slowly");
            }
            self.data.subscriptions.extend(subscriptions);
        }
    }
}

/// A step of opening a project on the UI thread that took this long or more is named in the
/// log (the window waits for the whole opening).
const SLOW_STEP: std::time::Duration = std::time::Duration::from_millis(50);

/// `f`, named in the log when it took [`SLOW_STEP`] or more (`what`: our code's name for it).
fn slow<R>(what: &'static str, f: impl FnOnce() -> R) -> R {
    let started = std::time::Instant::now();
    let done = f();
    if started.elapsed() >= SLOW_STEP {
        tracing::info!(step = what, elapsed = ?started.elapsed(), "a step of opening a project was slow");
    }
    done
}
