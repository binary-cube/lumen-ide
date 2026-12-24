//! The user's extractors (39o2): `*.extractor` templates ([`extractors::template`]) in the
//! project's own folder (`<project dir>/extractors/`: the project's) and in the config
//! folder (`extractors/`: every project's), read in the background on the `extractors` pool
//! and handed to the catalog as the project's "Scripted" ones; read again when they change on
//! disk (the project's folder is heard by the project's watcher — [`DIR`] is one of the
//! project's own folders —, the config folder by a watcher of its own while a project is
//! open). A template with an error is listed with it (its line and column), and its file in
//! the project gets the error in the editor ([`DiagnosticsFound`]); the others work.
//! "Go to Extractors Directory" makes the project's folder, with a few examples the first
//! time ([`crate::examples`]), and opens one.

use kernel::sync::Locked;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, Weak};

use extractors::template::{EXTENSION, TemplateExtractor};
use kernel::{EventBus, ProjectId, Subscription};
use workbench_model::{Diagnostic, DiagnosticsFound, DiagnosticsScope, Severity};

/// The folder of the templates, in the project's own folder and in the config folder.
pub const DIR: &str = "extractors";

/// At most this many templates are read from a folder.
pub const MAX_FILES: usize = 200;

/// The diagnostics' source (a template's errors).
pub const SOURCE: &str = "extractor-templates";

/// Where a template comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    /// The project's own folder.
    Project,
    /// The config folder (every project's).
    User,
}

impl Origin {
    fn id(self) -> &'static str {
        match self {
            Self::Project => "project",
            Self::User => "user",
        }
    }
}

/// The templates of folder `dir` (sorted by their file's name; none if it isn't there).
pub fn in_folder(dir: &Path, origin: Origin) -> Vec<TemplateExtractor> {
    use data_extractors_infra::Read;
    let asked = (EXTENSION, MAX_FILES, extractors::template::MAX_LEN);
    data_extractors_infra::files_of(dir, asked)
        .into_iter()
        .map(|(path, read)| {
            let name = kernel::paths::file_name(&path);
            let id = format!("template:{}:{name}", origin.id());
            let text = match read {
                Read::Text(text) => text,
                Read::TooLong => "x".repeat(extractors::template::MAX_LEN + 1),
                // Not text: an error said like the others' (its first byte isn't).
                Read::NotText => "{{".to_owned(),
            };
            TemplateExtractor::new(id, &path, &text)
        })
        .collect()
}

/// A project's templates (see the module's doc).
pub struct Templates {
    project: ProjectId,
    root: PathBuf,
    /// `<root>/<project dir>/extractors`.
    own: PathBuf,
    /// The config folder's, if there's one.
    user: Option<PathBuf>,
    events: EventBus,
    /// A reading is asked while one runs: it runs again after.
    again: AtomicBool,
    reading: AtomicBool,
    /// The project's files whose errors were said (to clear them once fixed or gone).
    reported: Mutex<BTreeSet<PathBuf>>,
}

impl std::fmt::Debug for Templates {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Templates").field("own", &self.own).finish_non_exhaustive()
    }
}

/// The projects' templates open now (the config folder's watcher reads them all again).
// process-wide: each open project's, held weakly: gone with it.
static OPEN: Mutex<Vec<Weak<Templates>>> = Mutex::new(Vec::new());

impl Templates {
    /// Project `project` (at `root`)'s templates, and every project's in `user`.
    pub fn new(
        (project, root): (ProjectId, &Path),
        (user, events): (Option<PathBuf>, EventBus),
    ) -> Arc<Self> {
        Arc::new(Self {
            project,
            root: root.to_path_buf(),
            own: own_dir(root),
            user,
            events,
            again: AtomicBool::new(false),
            reading: AtomicBool::new(false),
            reported: Mutex::new(BTreeSet::new()),
        })
    }

    pub fn own_dir(&self) -> &Path {
        &self.own
    }

    /// Reads them now (on the calling thread: a pool's), handing them to the catalog and
    /// saying the project's errors.
    pub fn read_now(&self) {
        let mut all = in_folder(&self.own, Origin::Project);
        let own_count = all.len();
        if let Some(user) = &self.user {
            all.extend(in_folder(user, Origin::User));
        }
        self.report(&all[..own_count]);
        let list: Vec<Arc<dyn extractors::Extractor>> =
            all.into_iter().map(|t| Arc::new(t) as Arc<dyn extractors::Extractor>).collect();
        extractors::catalog().set_scripted(self.project, list);
    }

    /// The project's templates' errors said on its bus (a clean one's cleared).
    fn report(&self, own: &[TemplateExtractor]) {
        let mut reported = self.reported.locked();
        let mut now = BTreeSet::new();
        for template in own {
            let Some(path) = extractors::Extractor::origin(template) else { continue };
            let relative = path.strip_prefix(&self.root).unwrap_or(path).to_path_buf();
            let diagnostics: Vec<Diagnostic> = template
                .error()
                .map(|e| Diagnostic {
                    path: relative.clone(),
                    line: e.line.saturating_sub(1),
                    column: Some(e.column.saturating_sub(1)),
                    end: None,
                    severity: Severity::Error,
                    message: e.message.clone(),
                    source: i18n::t("extract.template_source"),
                    rule: None,
                })
                .into_iter()
                .collect();
            if diagnostics.is_empty() && !reported.contains(&relative) {
                continue;
            }
            if !diagnostics.is_empty() {
                now.insert(relative.clone());
            }
            self.events.publish(&DiagnosticsFound {
                source: SOURCE.to_owned(),
                scope: DiagnosticsScope::File(relative),
                diagnostics,
            });
        }
        // Gone since (deleted, renamed): their errors too.
        for gone in reported.difference(&now).filter(|p| !present(own, &self.root, p)) {
            self.events.publish(&DiagnosticsFound {
                source: SOURCE.to_owned(),
                scope: DiagnosticsScope::File(gone.clone()),
                diagnostics: Vec::new(),
            });
        }
        *reported = now;
    }

    /// Read again in the background (once more if asked while reading).
    pub fn reload(self: &Arc<Self>) {
        if self.reading.swap(true, Ordering::AcqRel) {
            self.again.store(true, Ordering::Release);
            return;
        }
        let this = Arc::clone(self);
        kernel::work::run("extractors", move || {
            loop {
                this.again.store(false, Ordering::Release);
                this.read_now();
                if !this.again.load(Ordering::Acquire) {
                    break;
                }
            }
            this.reading.store(false, Ordering::Release);
            // Asked between the last look and now: read once more.
            if this.again.swap(false, Ordering::AcqRel) {
                this.reload();
            }
        });
    }

    /// Whether a reading runs (the snapshots wait for it).
    pub fn busy(&self) -> bool {
        self.reading.load(Ordering::Acquire)
    }

    /// `path` is one of the project's templates' (or their folder).
    pub fn concerns(&self, path: &Path) -> bool {
        path.starts_with(&self.own) || self.own.starts_with(path)
    }

    /// Follows the project's changes to its folder (read again), while kept.
    pub fn follow(self: &Arc<Self>) -> Vec<Subscription> {
        use workspace::events::{
            EntriesChanged, EntriesDeleted, EntriesRescan, FileRenamed, FilesWritten,
        };
        let weak = Arc::downgrade(self);
        let on = move |paths: &[&Path]| {
            if let Some(this) = weak.upgrade()
                && paths.iter().any(|p| this.concerns(p))
            {
                this.reload();
            }
        };
        let (a, b, c, d) = (on.clone(), on.clone(), on.clone(), on);
        let weak = Arc::downgrade(self);
        vec![
            self.events.subscribe(move |e: &EntriesChanged| a(&as_paths(&e.paths))),
            self.events.subscribe(move |e: &FilesWritten| b(&as_paths(&e.paths))),
            self.events.subscribe(move |e: &EntriesDeleted| c(&as_paths(&e.paths))),
            self.events.subscribe(move |e: &FileRenamed| d(&[e.from.as_path(), e.to.as_path()])),
            self.events.subscribe(move |_: &EntriesRescan| {
                if let Some(this) = weak.upgrade() {
                    this.reload();
                }
            }),
        ]
    }

    /// Kept among the open ones (the config folder's watcher reads them again), until dropped.
    pub fn register(self: &Arc<Self>) {
        let mut open = OPEN.locked();
        open.retain(|w| w.strong_count() > 0);
        open.push(Arc::downgrade(self));
    }

    pub fn project(&self) -> ProjectId {
        self.project
    }
}

fn as_paths(paths: &[PathBuf]) -> Vec<&Path> {
    paths.iter().map(PathBuf::as_path).collect()
}

/// One of `own` is the file at `relative` (to `root`).
fn present(own: &[TemplateExtractor], root: &Path, relative: &Path) -> bool {
    own.iter().any(|t| {
        extractors::Extractor::origin(t)
            .is_some_and(|p| p.strip_prefix(root).unwrap_or(p) == relative)
    })
}

/// The project's templates' folder: `<root>/<project dir>/extractors`.
pub fn own_dir(root: &Path) -> PathBuf {
    kernel::paths::project_data(root).join(DIR)
}

/// The config folder's templates' folder (every project's), if there's a config folder.
pub fn user_dir() -> Option<PathBuf> {
    storage::config_dir().map(|d| d.join(DIR))
}

/// Every open project's templates read again (the config folder changed).
pub fn reload_all() {
    let open: Vec<Arc<Templates>> = OPEN.locked().iter().filter_map(Weak::upgrade).collect();
    for templates in open {
        templates.reload();
    }
}

/// The open projects' templates of project `id`, if it's open.
pub fn of(id: ProjectId) -> Option<Arc<Templates>> {
    OPEN.locked().iter().filter_map(Weak::upgrade).find(|t| t.project == id)
}

/// The config folder `dir` watched (once for the whole process, shared with whoever else
/// follows it): what changes there is read again by every open project. The watch ends when
/// the last subscription returned goes.
pub fn watch_user_dir(dir: &Path) -> Option<Subscription> {
    fs_local::folder_watch::watch_folder(dir, Arc::new(reload_all))
}

#[cfg(test)]
#[path = "../tests/unit/templates.rs"]
mod tests;
