//! The editor's version control decorations, per project: the lines changed since the last
//! commit (the gutter's bars) and the blame annotations of the documents open, and the
//! branch shown beside the project's name. The committed texts and the blames are read in
//! the background (on the project's own pools, gone with it), the changed lines found on a
//! thread (only a document's latest version counts); a new `HEAD` (a commit, a checkout)
//! rereads them and is announced ([`HeadChanged`]). The workbench only asks and draws
//! ([`LineDecorator`]); the module's commands read the same state (the committed text to
//! revert to, the annotated commit) and show / hide the annotations.

use std::sync::Arc;

use kernel::work::{self, OnPools, Pool, Priority};
use kernel::{DocumentId, EventBus, ProjectId};
use reactive::Shared;
use version_control::application::blame_annotations;
use version_control::{BlameHunk, ChangeKind, LineChange};
use workbench_model::{
    DecoratorContext, DocumentDecorations, LineAnnotation, LineDecorator, LineMark, MarkKind,
    ProjectDecorations, ResourceUse, ShownDocument, WorkbenchHost,
};

use crate::application::decorations::{BLAMES, DecoMessage, Decorated, Doc, Looks, READS, Shown};
use crate::gutter_diff::{GutterDiff, Job};

/// The committed versions read (the Task Manager's disk column, on Git's row).
// process-wide: a counter of what the git reads took from the disk, every project's.
static DISK: workbench_model::DiskIo = workbench_model::DiskIo::new();

/// A committed version read: counted on Git's row.
pub(crate) fn count_read(bytes: u64) {
    DISK.read(bytes);
}

/// Each open project's decorations (held by the workbench: gone with the project).
static PROJECTS: workbench_model::PerProject<Project> = workbench_model::PerProject::new();

/// The width of the annotation column, in characters (`2026-10-20  Author name`).
const ANNOTATION_CHARS: usize = 30;

/// A project's decorations: their model, on the project's own pools, and its bus.
struct Project {
    set: Shared<Decorated>,
    events: EventBus,
}

impl Project {
    /// `read` of the model (any thread; what came is taken in at the poll).
    fn read<R>(&self, read: impl FnOnce(&Decorated) -> R) -> R {
        self.set.read(|s| read(s.model()))
    }

    /// `message` applied now (the UI thread's).
    fn tell(&self, message: DecoMessage) {
        self.set.send(message);
        self.set.drain();
    }
}

/// Decorates the documents of the projects in a repository.
#[derive(Debug)]
pub(crate) struct GitDecorator;

impl LineDecorator for GitDecorator {
    fn open(&self, project: &DecoratorContext<'_>) -> Option<Box<dyn ProjectDecorations>> {
        let repo = project.repository.clone()?;
        // The project's own pools: another project's reads never wait for them.
        let runner = OnPools {
            pools: vec![
                (READS, Pool::new(READS, work::default_limit(), work::IDLE)),
                (BLAMES, Pool::new(BLAMES, 2, work::IDLE)),
            ],
            priority: Priority::Soon,
        };
        let looks = Looks { mark, annotations };
        let store = reactive::Store::run_by(Decorated::new(repo, looks), Arc::new(runner));
        let set = Shared::from_store(store);
        let woken = set.add_waker(Arc::clone(&project.wake));
        let shared = Arc::new(Project { set, events: project.events.clone() });
        PROJECTS.insert(project.id, &shared);
        shared.tell(DecoMessage::Look);
        Some(Box::new(GitDecorations {
            project: project.id,
            shared,
            diff: None,
            news: None,
            wake: Arc::clone(&project.wake),
            _woken: woken,
        }))
    }
}

/// A project's decorations, as the workbench holds them.
pub(crate) struct GitDecorations {
    project: ProjectId,
    shared: Arc<Project>,
    /// The thread finding the documents' changed lines (started on the first request).
    diff: Option<GutterDiff>,
    /// What was read or found, as last seen.
    news: Option<reactive::Generation>,
    /// The project's window (woken when the changed lines are found).
    wake: kernel::Wake,
    _woken: kernel::Subscription,
}

impl std::fmt::Debug for GitDecorations {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GitDecorations").field("project", &self.project).finish_non_exhaustive()
    }
}

impl Drop for GitDecorations {
    /// The project closed: its model goes with it (what's still to be read is dropped).
    fn drop(&mut self) {
        PROJECTS.remove(self.project);
    }
}

impl ProjectDecorations for GitDecorations {
    /// Reads the committed text when missing (in the background) and finds the changed
    /// lines again when the document changed; the blame too while it's annotated.
    fn sync(&mut self, shown: &ShownDocument<'_>) {
        let root = self.shared.read(|d| d.repo().root().to_path_buf());
        let asked = Shown {
            id: shown.id,
            path: version_control::relative_path(&root, shown.path),
            version: shown.version,
            lines: shown.text.line_count(),
            now: std::time::Instant::now(),
        };
        self.shared.tell(DecoMessage::Sync(asked));
        let diffs = self.shared.read(Decorated::take_diffs);
        for (doc, version, base) in diffs {
            // Found on a thread: the bars follow a moment later, typing never waits.
            let job = Job { doc, version, base, text: shown.text.snapshot() };
            if self.diff.is_none() {
                self.diff = GutterDiff::start(Arc::clone(&self.wake));
            }
            match &self.diff {
                Some(worker) => worker.request(job),
                None => tracing::warn!("can't start the gutter diff"),
            }
        }
    }

    fn poll(&mut self) -> bool {
        let diffed = self.diff.as_ref().map(GutterDiff::take).unwrap_or_default();
        if !diffed.is_empty() {
            self.shared.set.send(DecoMessage::Diffed(diffed));
        }
        self.shared.set.drain();
        let announce =
            self.shared.read(|d| d.announce.get().as_ref().and_then(reactive::Handoff::take));
        if let Some(event) = announce {
            self.shared.events.publish(&event);
        }
        let news = self.shared.read(|d| d.news.stamp());
        self.news.replace(news) != Some(news)
    }

    /// A new `HEAD` (commit, checkout) rereads the committed texts; the branch shown is
    /// refreshed too, with an operation left in progress (another program's: SourceTree's,
    /// the terminal's). Looked at in the background: what changed comes with a poll.
    fn vcs_changed(&mut self) -> bool {
        self.shared.tell(DecoMessage::Look);
        false
    }

    fn keep(&mut self, open: &[DocumentId]) {
        self.shared.tell(DecoMessage::Keep(open.to_vec()));
    }

    fn decorations(&self, doc: DocumentId) -> Option<DocumentDecorations> {
        self.shared.read(|state| {
            let d = state.docs.get(&doc)?;
            Some(DocumentDecorations {
                marks: Arc::clone(&d.marks),
                annotations: d.annotate.then(|| Arc::clone(&d.annotations)),
            })
        })
    }

    fn annotation_chars(&self, doc: DocumentId) -> usize {
        self.shared.read(|state| {
            // A file outside the repository (nothing read for it) has none.
            let shown = state.looked.head.is_some()
                && state
                    .docs
                    .get(&doc)
                    .is_some_and(|d| d.annotate && (d.base.is_some() || d.pending.is_some()));
            if shown { ANNOTATION_CHARS } else { 0 }
        })
    }

    /// The commit (id, author, date, message).
    fn annotation_tip(&self, doc: DocumentId, line: usize) -> Option<String> {
        self.shared.read(|state| {
            let commit = state.docs.get(&doc).filter(|d| d.annotate)?.commit_on(line)?;
            let (y, m, d) = crate::local_time::date(commit.time);
            Some(format!(
                "{} · {} · {y}-{m:02}-{d:02}\n{}",
                commit.short(),
                commit.author,
                commit.summary
            ))
        })
    }

    /// The file compared with its last commit (as before the change actions, when they
    /// decline).
    fn mark_clicked(&self, doc: DocumentId, line: usize) -> Option<command_model::CommandId> {
        let marked = self.shared.read(|state| {
            state.docs.get(&doc).is_some_and(|d| d.marks.iter().any(|m| m.lines.start == line))
        });
        marked.then_some(crate::COMPARE_HEAD)
    }

    fn settled(&self, doc: DocumentId, version: u64) -> bool {
        self.shared.read(|state| {
            state.known
                && state.docs.get(&doc).is_none_or(|d| {
                    d.pending.is_none() && (d.base.is_none() || d.version == Some(version))
                })
        })
    }

    fn label(&self) -> Option<String> {
        self.shared.read(|state| {
            let looked = &state.looked;
            Some(label(looked.branch.as_deref()?, looked.detached, looked.operation.as_ref()))
        })
    }
}

/// What the top bar says of the repository: the branch; an operation in progress with the
/// branch it works on and its step (`feature · rebase 3/7`); `HEAD` on a commit said so.
pub(crate) fn label(
    branch: &str,
    detached: bool,
    operation: Option<&version_control::Operation>,
) -> String {
    use version_control::OperationKind as Kind;
    let Some(op) = operation else {
        return if detached {
            i18n::tr!("git.label_detached", at = branch)
        } else {
            branch.to_owned()
        };
    };
    let on = op.branch.as_deref().unwrap_or(branch);
    let what = match op.kind {
        Kind::Rebase => match op.step {
            Some((step, of)) => i18n::tr!("git.label_rebase_step", step = step, of = of),
            None => i18n::t("git.label_rebase"),
        },
        Kind::Merge => i18n::t("git.label_merge"),
        Kind::CherryPick => i18n::t("git.label_cherry_pick"),
        Kind::Revert => i18n::t("git.label_revert"),
        Kind::Bisect => i18n::t("git.label_bisect"),
        Kind::ApplyMailbox => i18n::t("git.label_apply"),
    };
    format!("{on} · {what}")
}

/// A changed group of lines' mark in the gutter.
fn mark(change: &LineChange) -> LineMark {
    let kind = match change.kind {
        ChangeKind::Added => MarkKind::Added,
        ChangeKind::Modified => MarkKind::Modified,
        ChangeKind::Deleted => MarkKind::Deleted,
    };
    LineMark { lines: change.lines.clone(), kind }
}

/// Per current line, its annotation in the gutter (from the blame use case): the date
/// and author, how old, whether it starts its commit's block.
fn annotations(
    changes: &[LineChange],
    blame: &[BlameHunk],
    line_count: usize,
) -> Vec<Option<LineAnnotation>> {
    blame_annotations(changes, blame, line_count)
        .into_iter()
        .map(|line| {
            let line = line?;
            let (y, m, d) = line.date;
            let author: String = line.author.chars().take(ANNOTATION_CHARS - 13).collect();
            Some(LineAnnotation {
                text: format!("{y}-{m:02}-{d:02}  {author}"),
                age: line.age,
                first: line.first,
            })
        })
        .collect()
}

/// The active project's decorations, while it's open.
fn project(host: &dyn WorkbenchHost) -> Option<Arc<Project>> {
    let id = host.project_id()?;
    PROJECTS.get(id)
}

/// The active file's committed text (at `HEAD`, as the gutter compares it), once read.
pub(crate) fn committed_text(host: &dyn WorkbenchHost) -> Option<Arc<str>> {
    let shared = project(host)?;
    let doc = host.active_document()?;
    shared.read(|state| {
        let head = state.looked.head.as_ref()?;
        let (at, text) = state.docs.get(&doc)?.base.as_ref()?;
        (at == head).then(|| text.clone()).flatten()
    })
}

/// The commit (its id) annotated on the active line, while the annotations are shown.
pub(crate) fn annotated_commit(host: &dyn WorkbenchHost) -> Option<String> {
    let shared = project(host)?;
    let doc = host.active_document()?;
    let line = host.active_file()?.line;
    shared.read(|state| {
        Some(state.docs.get(&doc).filter(|d| d.annotate)?.commit_on(line)?.id.clone())
    })
}

/// Shows / hides the blame annotations of the active file.
pub(crate) fn toggle_annotations(host: &dyn WorkbenchHost) -> bool {
    set_annotations(host, true)
}

/// Shows the blame annotations of the active file.
pub(crate) fn show_annotations(host: &dyn WorkbenchHost) -> bool {
    set_annotations(host, false)
}

/// The active file's annotations shown (`toggle`: or hidden, the other way).
fn set_annotations(host: &dyn WorkbenchHost, toggle: bool) -> bool {
    let (Some(shared), Some(doc)) = (project(host), host.active_document()) else {
        return false;
    };
    if host.active_file().is_none() {
        return false;
    }
    shared.tell(DecoMessage::Annotate(doc, toggle));
    true
}

/// What the decorations cost: the reads' threads and disk, what the open documents' git
/// state holds (every project's).
#[derive(Debug)]
pub(crate) struct DecorationsCost;

/// Some project is open (its decorations followed).
pub(crate) fn any_project() -> bool {
    !PROJECTS.all().is_empty()
}

impl workbench_model::ResourceReporter for DecorationsCost {
    fn report(&self) -> Vec<ResourceUse> {
        // No project: nothing read, nothing held.
        if !any_project() {
            return Vec::new();
        }
        let mut part = ResourceUse::new(i18n::t("tasks.git"), crate::MANIFEST.id.as_str());
        part.threads = vec!["git-read", "git-blame", "gutter-diff"];
        part.group = workbench_model::resources::PROGRAMS;
        DISK.report(&mut part);
        let projects = PROJECTS.all();
        let held: u64 = projects
            .iter()
            .map(|s| s.read(|d| d.docs.values().map(Doc::memory).sum::<u64>()))
            .sum();
        part.memory = (held > 0).then_some(held);
        vec![part]
    }
}

#[cfg(test)]
#[path = "../tests/unit/decorations.rs"]
mod tests;
