//! The project's index, as a module: it opens the index for the project ([`IndexProvider`])
//! — the declarations and the text, kept in the project's data (`<project dir>/index`) — and keeps
//! it up to date by itself from the domain's events ([`feed`]): nothing in the app or the
//! other modules calls it to reindex. One watcher for the project (the app's), whose word
//! comes as events; batches of changes (a paste) come out as one reindex.

mod application;
pub mod feed;
pub mod paths;
pub mod views;
pub use views::search_view;
pub mod semantic;
pub mod settings;

use kernel::sync::Locked;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, RwLock, Weak};

use code_intelligence::SymbolIndex;
use command_model::{CommandId, CommandSpec};
use extensions::{Module, ModuleContext, ModuleError, ModuleId, ModuleManifest};
use indexer::ProjectIndexer;
use kernel::QueueStats;
use text_search::CodeSearch;
use workbench_model::{
    Activities, ActivityKind, ActivityUnit, CommandContribution, CommandHandler,
    CommandImplementation, IndexContext, IndexProvider, Outcome, ProjectIndex, ResourceReporter,
    ResourceUse, WorkbenchHost,
};

pub use feed::{Feed, Sink, Work};

/// The disk the index's feed asks of paths: its port, answered by the local system.
pub(crate) const OUTSIDE: &dyn indexing_domain::disk::Outside = &indexing_infra::Local;

static MANIFEST: ModuleManifest = ModuleManifest {
    id: ModuleId::new_static("indexing"),
    name: "Indexing",
    description: "The project's index (declarations, text): kept up to date from the project's events",
    depends_on: &[],
    info: extensions::ModuleInfo { icon: "index", ..extensions::ModuleInfo::BUILT_IN },
};

/// The indexes open (one per project), by its identity: for the Task Manager, and the
/// others told to rest when one comes forward.
// process-wide: each open project's, held weakly: gone with it.
static OPEN: workbench_model::PerProject<Shared> = workbench_model::PerProject::new();

#[derive(Debug, Default)]
pub struct IndexingModule;

impl Module for IndexingModule {
    fn manifest(&self) -> &ModuleManifest {
        &MANIFEST
    }

    fn activate(&self, ctx: &mut ModuleContext<'_>) -> Result<(), ModuleError> {
        // Indexing a project's files takes as long as the project is big: never stuck.
        kernel::work::kind("file-index", kernel::work::Kind::Long);
        // Its threads: their CPU counts on its row in the Task Manager (with the semantic
        // model's download).
        ctx.contribute(workbench_model::ModuleThreads(&["file-index", semantic::THREAD]));
        ctx.contribute(workbench_model::ModuleCounters {
            disk: None,
            traffic: Some(&semantic::TRAFFIC),
        });
        ctx.contribute::<Arc<dyn workbench_model::SettingsContribution>>(Arc::new(
            settings::SemanticSettings::default(),
        ));
        ctx.contribute::<Arc<dyn workbench_model::EmbeddingSource>>(Arc::new(semantic::Source));
        ctx.contribute::<Arc<dyn IndexProvider>>(Arc::new(Provider));
        ctx.contribute::<Arc<dyn ui_components::ViewerProvider>>(Arc::new(
            search_view::SearchProvider,
        ));
        ctx.contribute(CommandContribution {
            spec: CommandSpec {
                id: REINDEX,
                label: "Reindex Project",
                menu: Some(command_model::MenuAt::new(
                    workbench_model::menus::sections::TOOLS_MAINTENANCE,
                    10,
                )),
                shortcuts: &[],
            },
            icon: Some("refresh"),
            handler: workbench_model::Requiring::new(
                &[command_model::Requires::Project],
                Arc::new(Reindex),
            ),
        });
        ctx.contribute::<Arc<dyn ResourceReporter>>(Arc::new(Reporter));
        ctx.contribute(CommandImplementation {
            id: workbench_model::SEARCH_PROJECT,
            handler: Arc::new(SearchInProject { in_folder: false, replace: false }),
        });
        let find_menu =
            command_model::MenuAt::new(workbench_model::menus::sections::FIND_PROJECT, 20);
        let commands = [
            (REPLACE_IN_FILES, "Replace in Files…", Some(find_menu), "replace", false, true),
            (FIND_IN_FOLDER, "Find in Files…", None, "search", true, false),
            (REPLACE_IN_FOLDER, "Replace in Files…", None, "replace", true, true),
        ];
        for (id, label, menu, icon, in_folder, replace) in commands {
            let shortcuts: &'static [&'static str] =
                if id == REPLACE_IN_FILES { &["CmdOrCtrl+Shift+R"] } else { &[] };
            ctx.contribute(CommandContribution {
                spec: CommandSpec { id, label, menu, shortcuts },
                icon: Some(icon),
                handler: workbench_model::Requiring::new(
                    &[command_model::Requires::Project],
                    Arc::new(SearchInProject { in_folder, replace }),
                ),
            });
        }
        // A folder's right-click menu: searched, or replaced, in it.
        for (command, order) in [(FIND_IN_FOLDER, 10), (REPLACE_IN_FOLDER, 11)] {
            // One folder searched (plan 108): a folder or the project's own.
            let one_folder = workbench_model::Needs::kinds(&[
                workbench_model::kinds::FOLDER,
                workbench_model::kinds::ROOT,
            ]);
            ctx.contribute(
                workbench_model::menus::ContextMenuItem::new(
                    (command, &[workbench_model::menus::MenuPlace::TreeFolder]),
                    (workbench_model::menus::MenuSection::Navigate, order),
                )
                .needs(one_folder.one()),
            );
        }
        Ok(())
    }

    /// The semantic model, unused for its own while (also in a window without a project,
    /// where no index looks).
    fn release_idle(&self, _idle: std::time::Duration) -> bool {
        semantic::release_if_idle()
    }
}

/// What a selection fills the search with: its text, if it's on one line (a terminal's may
/// end in the spaces of its row).
fn search_seed(selected: &str) -> Option<String> {
    let line = selected.trim();
    (!line.is_empty() && !line.contains('\n')).then(|| line.to_owned())
}

/// "Find in Files…" / "Replace in Files…" on a folder (the project tree's menu): the search
/// in that folder, to replace or not; "Replace in Files…" in the whole project.
pub const FIND_IN_FOLDER: CommandId = CommandId("project.find_in_folder");
pub const REPLACE_IN_FOLDER: CommandId = CommandId("project.replace_in_folder");
pub const REPLACE_IN_FILES: CommandId = CommandId("project.replace_in_files");

/// "Search in Project…": its view over the window, filled with what's selected where the
/// keyboard is (the editor, the terminal, a view), if it's on one line; `in_folder`, in the
/// folder right-clicked (relative to the project).
struct SearchInProject {
    in_folder: bool,
    replace: bool,
}

impl SearchInProject {
    /// The folder right-clicked, relative to the project (`None`: outside it, or not one).
    fn folder(host: &dyn WorkbenchHost) -> Option<String> {
        let root = host.project_root()?;
        let context = host.context();
        let relative = context.path()?.strip_prefix(&root).ok()?;
        Some(relative.to_string_lossy().replace('\\', "/"))
    }
}

impl CommandHandler for SearchInProject {
    fn enabled(&self, host: &dyn WorkbenchHost) -> bool {
        host.project_root().is_some() && (!self.in_folder || Self::folder(host).is_some())
    }

    fn run(&self, host: &mut dyn WorkbenchHost) -> bool {
        let (Some(project), Some(queries)) = (host.project_id(), host.queries()) else {
            return false;
        };
        let folder = if self.in_folder { Self::folder(host) } else { None };
        // From a folder's menu, no selection elsewhere fills the search.
        let selection = if self.in_folder {
            None
        } else {
            host.selected_text().as_deref().and_then(search_seed)
        };
        let semantic: Option<Arc<dyn semantic::SemanticSearch>> =
            Some(Arc::new(semantic::Port(host.user_settings())));
        let replace = self.replace;
        let data =
            search_view::SearchData { project, queries, semantic, selection, folder, replace };
        host.open_overlay(search_view::SEARCH_VIEW, &data, false)
    }
}

/// Builds the project's indexes again from scratch.
pub const REINDEX: CommandId = CommandId("project.reindex");

/// "Reindex Project": asked with an event (whoever indexes the project follows it).
struct Reindex;

impl CommandHandler for Reindex {
    fn enabled(&self, host: &dyn WorkbenchHost) -> bool {
        host.project_root().is_some()
    }

    fn run(&self, host: &mut dyn WorkbenchHost) -> bool {
        let Some(root) = host.project_root() else { return false };
        host.events().publish(&workspace::events::ReindexRequested { root });
        true
    }
}

#[derive(Debug)]
struct Provider;

impl IndexProvider for Provider {
    fn open(&self, project: IndexContext<'_>) -> std::io::Result<Box<dyn ProjectIndex>> {
        let marks = project.marks.clone();
        let paths = paths::Paths::new(
            (project.root, marks.clone()),
            (project.events, Arc::clone(&project.wake)),
        );
        // Its window is woken when the semantic model is ready or let go (then it's polled).
        semantic::follow(&project.wake);
        // No language declaring things: only the paths.
        if project.intelligence.is_empty() {
            return Ok(Box::new(Index {
                declarations: None,
                paths,
                empty: Arc::default(),
                _forward_or_left: Vec::new(),
                _marks_changed: None,
                _search: views::search_view::memory_for(project.id),
            }));
        }
        // Told what changed, already gathered (the feed below).
        let indexer = ProjectIndexer::start_marked(
            (project.root.to_path_buf(), marks),
            (project.intelligence, project.wake),
        )?;
        let shared = Arc::new_cyclic(|me| Shared {
            indexer,
            id: project.id,
            root: project.root.to_path_buf(),
            activities: Activities::new(std::time::Instant::now),
            following: Mutex::default(),
            stats: Mutex::new(None),
            behind: Mutex::default(),
            me: me.clone(),
        });
        let remarked = Arc::downgrade(&shared);
        let marks_changed =
            project.events.subscribe(move |_: &workspace::events::PathMarksChanged| {
                if let Some(shared) = remarked.upgrade() {
                    shared.indexer.refresh();
                }
            });
        let forward = Arc::downgrade(&shared);
        let left = Arc::downgrade(&shared);
        let forward_or_left = vec![
            project.events.subscribe(move |_: &workspace::events::ProjectBroughtForward| {
                if let Some(shared) = forward.upgrade() {
                    shared.brought_forward();
                }
            }),
            project.events.subscribe(move |_: &workspace::events::ProjectLeft| {
                if let Some(shared) = left.upgrade() {
                    shared.left();
                }
            }),
        ];
        // Left until its window comes forward (opened with the app behind: it may never).
        shared.left();
        let feed = Feed::start(project.events, Arc::clone(&shared) as Arc<dyn Sink>)?;
        if let Ok(mut stats) = shared.stats.lock() {
            *stats = Some(feed.queue());
        }
        OPEN.insert(project.id, &shared);
        Ok(Box::new(Index {
            declarations: Some((shared, feed)),
            paths,
            empty: Arc::default(),
            _forward_or_left: forward_or_left,
            _marks_changed: Some(marks_changed),
            _search: views::search_view::memory_for(project.id),
        }))
    }
}

// Its texts: `locales/{ro,en}.toml`.
i18n::module_texts!();

mod index;
#[cfg(test)]
#[path = "../tests/unit/lib.rs"]
mod tests;
pub(crate) use index::*;
