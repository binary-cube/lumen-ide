//! Each open project's templates followed: read when it opens and again when its templates'
//! folder changes (heard on its bus: the project's watcher sees its data folder), a file of
//! the global folder is saved in the editor or that folder changes (one watcher of it for the
//! process, shared: `fs_local::folder_watch`), applied at the service's poll, where the files'
//! errors are told as diagnostics (`crate::diagnostics`).

use std::path::{Path, PathBuf};
use std::sync::Arc;

use kernel::{ProjectId, Subscription};
use workbench_model::{ProjectContext, ProjectService, WorkbenchHost};

use crate::state::{ProjectTemplates, State};

#[derive(Debug)]
pub struct TemplatesService(pub Arc<State>);

impl ProjectService for TemplatesService {
    fn attach(&self, project: &ProjectContext<'_>) -> Vec<Subscription> {
        let store = code_templates_infra::FsStore::new(Some(project.root), storage::config_dir());
        let folders: Vec<PathBuf> = store.project.iter().chain(&store.global).cloned().collect();
        let global = store.global.clone();
        let wake: kernel::Wake = Arc::clone(&project.wake);
        let told = crate::diagnostics::Folders {
            global: store.global.clone(),
            project: store.project.clone(),
        };
        let templates = Arc::new(ProjectTemplates::new(Arc::new(store), (None, Some(wake))));
        templates
            .report_to(crate::diagnostics::Reporter::new((project.root, project.events), told));
        templates.stale();
        let id = project.id;
        self.0.projects.insert(id, &templates);
        let state = Arc::clone(&self.0);
        // Held by the project (the table keeps it weakly), its entry gone with it.
        let held = Arc::clone(&templates);
        let mut subscriptions = vec![Subscription::on_end(move || {
            drop(held);
            state.projects.remove(id);
        })];
        subscriptions.extend(follow(&templates, project.events, folders));
        // The global folder changed by another program (no project's watcher hears it).
        if let Some(global) = &global {
            let weak = Arc::downgrade(&templates);
            let told = Arc::new(move || {
                if let Some(templates) = weak.upgrade() {
                    templates.stale();
                }
            });
            subscriptions.extend(fs_local::folder_watch::watch_folder(global, told));
        }
        subscriptions
    }

    fn poll(&self, host: &mut dyn WorkbenchHost) -> bool {
        let Some(templates) = host.project_id().and_then(|id| self.0.projects.get(id)) else {
            return false;
        };
        let changed = templates.poll();
        templates.report();
        changed
    }

    fn busy(&self, id: ProjectId) -> bool {
        self.0.projects.get(id).is_some_and(|t| t.busy())
    }
}

/// Read again when something in (or above) one of `folders` changes on the project's bus.
fn follow(
    templates: &Arc<ProjectTemplates>,
    events: &kernel::EventBus,
    folders: Vec<PathBuf>,
) -> Vec<Subscription> {
    use workspace::events::{
        EntriesChanged, EntriesDeleted, EntriesRescan, FileRenamed, FilesWritten,
    };
    let weak = Arc::downgrade(templates);
    let folders = Arc::new(folders);
    let on = move |paths: &[&Path]| {
        let concerned = |p: &&Path| folders.iter().any(|f| p.starts_with(f) || f.starts_with(p));
        if let Some(templates) = weak.upgrade()
            && paths.iter().any(concerned)
        {
            templates.stale();
        }
    };
    let (a, b, c, d, e) = (on.clone(), on.clone(), on.clone(), on.clone(), on);
    let weak = Arc::downgrade(templates);
    vec![
        events.subscribe(move |x: &EntriesChanged| a(&paths(&x.paths))),
        events.subscribe(move |x: &FilesWritten| b(&paths(&x.paths))),
        events.subscribe(move |x: &EntriesDeleted| c(&paths(&x.paths))),
        events.subscribe(move |x: &FileRenamed| d(&[x.from.as_path(), x.to.as_path()])),
        // A global one edited in the editor (outside the project: no watcher hears it).
        events.subscribe(move |x: &document::events::FileSaved| e(&[x.path.as_path()])),
        events.subscribe(move |_: &EntriesRescan| {
            if let Some(templates) = weak.upgrade() {
                templates.stale();
            }
        }),
    ]
}

fn paths(list: &[PathBuf]) -> Vec<&Path> {
    list.iter().map(PathBuf::as_path).collect()
}
