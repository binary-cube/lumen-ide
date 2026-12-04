//! The working tree's changed files, per project: read once for both the Git button's count
//! and the "Changes" tab. Read in the background (one read at a time on a pool's thread,
//! gone when idle), again when the project's files change (a save, the disk, a batch of
//! changes) or `HEAD` moves (a commit, a checkout); the requests close together are taken as
//! one, a read asked during another made after it. Changes others make on disk (written,
//! made, removed, renamed) are only candidates: on the read's thread, those all ignored by
//! the repository (a log, a cache, a framework's sessions) ask for no `git status`. The
//! operation in progress (a rebase, a merge) is read with them; conflicts appearing are told
//! once (a notification leading to the Conflicts tab), the button turns to a warning while
//! they last.

use kernel::sync::Locked;
use std::sync::{Arc, Mutex};

use kernel::{EventBus, ProjectId, Subscription};
use reactive::{Inbox, Shared};
use version_control::{FileState, FileStatus, Operation, Repository};
use workbench_model::{ProjectContext, ProjectService, ToolBadge, WorkbenchHost};

use crate::application::{ChangeSet, ChangesMessage};

/// Each open project's changes (held by its subscriptions: gone with the project).
static PROJECTS: workbench_model::PerProject<Changes> = workbench_model::PerProject::new();

/// A project's changed files, as last read: its model ([`crate::application::changes`]),
/// what reaches it from any thread (its inbox), what the button shows.
pub struct Changes {
    set: Shared<ChangeSet>,
    inbox: Inbox<ChangesMessage>,
    /// What the button and the conflicts' notification last said (the service's poll only).
    shown: Mutex<Shown>,
    /// The project woken when something reaches the model (while it's held).
    _woken: Option<Subscription>,
}

#[derive(Debug, Default)]
struct Shown {
    /// The conflicts were told (a notification); again once they're gone and come back.
    told: bool,
    /// The count the button shows now.
    count: Option<(usize, bool)>,
}

impl std::fmt::Debug for Changes {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Changes").field("set", &self.set).finish_non_exhaustive()
    }
}

impl Changes {
    /// A project's changes, `wake` woken when something reaches them.
    pub fn new(wake: Option<Arc<dyn Fn() + Send + Sync>>) -> Self {
        // Its reads on a pool of its own, one at a time: another project's never wait for them.
        let pool = kernel::work::Pool::new("git-status", 1, kernel::work::IDLE);
        let runner = kernel::work::OnPool { pool, priority: kernel::work::Priority::Background };
        let set = Shared::from_store(reactive::Store::run_by(
            ChangeSet::new(crate::tree()),
            Arc::new(runner),
        ));
        let inbox = set.inbox();
        let woken = wake.map(|wake| set.add_waker(wake));
        Self { set, inbox, shown: Mutex::default(), _woken: woken }
    }

    /// The files as last read, and how many reads were made (0: not read yet).
    pub fn files(&self) -> (u64, Arc<Vec<FileStatus>>) {
        self.set.read(|s| (s.model().reads, Arc::clone(s.model().files.get())))
    }

    /// What the last status says of each file (`None`: not read yet): made by the read, on its
    /// worker, so a menu only looks into it.
    pub(crate) fn lookup(&self) -> Option<Arc<crate::facts::Lookup>> {
        self.set.read(|s| (s.model().reads > 0).then(|| Arc::clone(&s.model().lookup)))
    }

    /// The operation in progress, as last read.
    pub fn operation(&self) -> Option<Operation> {
        self.set.read(|s| s.model().operation.clone())
    }

    /// The conflicted files, as last read.
    pub fn conflicted(&self) -> Vec<String> {
        self.set.read(|s| conflicted(s.model().files.get()))
    }

    /// Conflicted file `path` (on disk) marked resolved in `repo` when it's next saved
    /// without conflict markers (its three-part merge's result).
    pub fn resolve_on_save(&self, path: std::path::PathBuf, repo: Arc<dyn Repository>) {
        self.inbox.send(ChangesMessage::Resolving(path, repo));
    }

    /// Asks for a read (made after the quiet, at the polls; from any thread).
    pub fn stale(&self) {
        self.inbox.send(ChangesMessage::Stale);
    }

    /// Paths others changed on disk: a read unless all of them are ignored.
    fn changed(&self, paths: &[std::path::PathBuf]) {
        self.inbox.send(ChangesMessage::Changed(paths.to_vec()));
    }

    /// A read is asked or going on.
    fn busy(&self) -> bool {
        self.set.read(|s| s.model().busy())
    }

    /// The service's poll (the UI thread): the project's repository told if it's another,
    /// what came applied (a read started after its quiet, one come taken).
    pub(crate) fn poll_with(&self, repo: Option<Arc<dyn Repository>>) -> bool {
        // What came first (an ask makes it busy), then the repository compared.
        let came = self.set.drain().changed;
        let same = self.set.read(|s| match (s.model().repository(), &repo) {
            (Some(a), Some(b)) => std::ptr::addr_eq(Arc::as_ptr(a), Arc::as_ptr(b)),
            // No repository, and nothing waiting for one.
            (None, None) => !s.model().busy(),
            _ => false,
        });
        if same {
            return came;
        }
        self.inbox.send(match repo {
            Some(repo) => ChangesMessage::Repository(repo),
            None => ChangesMessage::NoRepository,
        });
        self.set.drain().changed || came
    }
}

/// The conflicted paths among `files`, sorted.
fn conflicted(files: &[FileStatus]) -> Vec<String> {
    let mut paths: Vec<String> =
        files.iter().filter(|f| f.state == FileState::Conflicted).map(|f| f.path.clone()).collect();
    paths.sort();
    paths
}

/// Project `id`'s changes (while it's open).
pub fn changes(id: ProjectId) -> Option<Arc<Changes>> {
    PROJECTS.get(id)
}

/// Follows each project's changes: reads them when asked, puts their count on the button.
#[derive(Debug)]
pub(crate) struct ChangesService;

impl ProjectService for ChangesService {
    fn attach(&self, project: &ProjectContext<'_>) -> Vec<Subscription> {
        let changes = Arc::new(Changes::new(Some(Arc::clone(&project.wake))));
        PROJECTS.insert(project.id, &changes);
        changes.stale();
        let events = project.events;
        let id = project.id;
        vec![
            // Its entry in the table goes with the project.
            Subscription::on_end(move || PROJECTS.remove(id)),
            {
                let changes = Arc::clone(&changes);
                events.subscribe(move |e: &document::events::FileSaved| {
                    changes.inbox.send(ChangesMessage::Saved(e.path.clone()));
                    changes.stale();
                })
            },
            // Found after the service started: its files are read then.
            on::<version_control::RepositoryOpened>(&changes, events),
            // Changed by others: read again unless all of it is ignored (a log, a cache, a
            // framework's sessions), looked at on the read's thread.
            {
                let changes = Arc::clone(&changes);
                events.subscribe(move |e: &workspace::events::FilesWritten| {
                    changes.changed(&e.paths);
                })
            },
            {
                let changes = Arc::clone(&changes);
                events.subscribe(move |e: &workspace::events::EntriesChanged| {
                    changes.changed(&e.paths);
                })
            },
            {
                let changes = Arc::clone(&changes);
                events.subscribe(move |e: &workspace::events::EntriesDeleted| {
                    changes.changed(&e.paths);
                })
            },
            {
                let changes = Arc::clone(&changes);
                events.subscribe(move |e: &workspace::events::FileRenamed| {
                    changes.changed(&[e.from.clone(), e.to.clone()]);
                })
            },
            on::<workspace::events::EntriesRescan>(&changes, events),
            // A batch of changes (a refactoring, a paste) is read once, when it ends.
            {
                let changes = Arc::clone(&changes);
                events.subscribe(move |e: &workspace::events::BulkChangeStarted| {
                    changes.inbox.send(ChangesMessage::Held(e.id, std::time::Instant::now()));
                })
            },
            {
                let changes = Arc::clone(&changes);
                events.subscribe(move |e: &workspace::events::BulkChangeEnded| {
                    changes.inbox.send(ChangesMessage::Released(e.id));
                })
            },
            on::<version_control::HeadChanged>(&changes, events),
        ]
    }

    fn busy(&self, id: ProjectId) -> bool {
        changes(id).is_some_and(|changes| changes.busy())
    }

    fn poll(&self, host: &mut dyn WorkbenchHost) -> bool {
        let Some(changes) = host.project_id().and_then(changes) else { return false };
        let Some(repo) = host.repository() else {
            // Not a repository (opened before the services start): nothing to read, no count.
            changes.poll_with(None);
            let shown = changes.shown.locked().count.take();
            if shown.is_some() {
                host.set_tool_badge(crate::views::log_view::TOOL, None);
            }
            return shown.is_some();
        };
        changes.poll_with(Some(repo));
        if ask_trust(&changes, host) {
            return true;
        }
        let (generation, files) = changes.files();
        let conflicted = conflicted(&files).len();
        let count = files.len();
        let tell = {
            let mut shown = changes.shown.locked();
            // Told once each time they appear (by us or another program).
            let tell = generation > 0 && conflicted > 0 && !shown.told;
            shown.told = conflicted > 0;
            tell.then_some(conflicted)
        };
        let conflicted = conflicted > 0;
        if let Some(count) = tell {
            tell_conflicts(host, count, changes.operation().as_ref());
        }
        let now = Some((count, conflicted));
        let moved =
            generation > 0 && std::mem::replace(&mut changes.shown.locked().count, now) != now;
        if moved {
            let label = i18n::tr!("git.changed_files", count = count);
            let kind = if conflicted {
                workbench_model::BadgeKind::Warning
            } else {
                workbench_model::BadgeKind::Count
            };
            let badge = ToolBadge { count, kind, label };
            host.set_tool_badge(crate::views::log_view::TOOL, Some(badge));
        }
        moved
    }
}

/// Conflicts appeared: a warning (staying until closed) leading to the Conflicts tab.
fn tell_conflicts(host: &mut dyn WorkbenchHost, count: usize, operation: Option<&Operation>) {
    let title = i18n::tr!("git.conflicts_found", count = count);
    let mut notification = workbench_model::Notification::warning(title)
        .with_action(i18n::t("git.conflicts_resolve"), crate::SHOW_CONFLICTS)
        .with_key("git.conflicts");
    if let Some(operation) = operation {
        notification =
            notification.with_detail(crate::views::conflicts_view::operation_text(operation));
    }
    host.notify(notification);
}

/// The repository's own settings run programs: asked once whether git may run in it ("yes"
/// trusts it as it is, kept with the user's settings, and reads it). `true` if it asked.
fn ask_trust(changes: &Arc<Changes>, host: &mut dyn WorkbenchHost) -> bool {
    let lines = changes.set.read(|s| {
        let model = s.model();
        if model.asked { None } else { model.untrusted.clone() }
    });
    let Some(lines) = lines else { return false };
    changes.inbox.send(ChangesMessage::AskedTrust);
    let Some(root) = host.project_root() else { return false };
    let shown: Vec<&str> = lines.iter().take(6).map(String::as_str).collect();
    let question = workbench_model::Question {
        title: i18n::t("git.trust_title"),
        message: i18n::tr!("git.trust", lines = shown.join("; ").as_str()),
        icon: "git-branch",
        yes: i18n::t("git.trust_yes"),
        danger: true,
        list: Vec::new(),
    };
    let changes = Arc::clone(changes);
    host.confirm(
        question,
        Box::new(move |_host| match git::trust::trust(&root) {
            Ok(()) => changes.stale(),
            Err(e) => tracing::warn!(error = %e, "can't keep the trusted repository"),
        }),
    )
}

/// The changes read again when `E` happens.
fn on<E: kernel::DomainEvent>(changes: &Arc<Changes>, events: &EventBus) -> Subscription {
    let changes = Arc::clone(changes);
    events.subscribe(move |_: &E| changes.stale())
}

#[cfg(test)]
#[path = "../tests/unit/status.rs"]
mod tests;
