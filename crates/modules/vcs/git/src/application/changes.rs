//! A project's working-tree changes as a model (plan 104v): the changed files as last read and
//! the operation in progress, what asks for a read (the files changed, `HEAD` moved, others'
//! changes on disk to look at), the batches of changes holding the reads, the files being
//! resolved. What reaches it is a message (from any thread, through its inbox: the project's
//! events come from where they happen); the UI thread applies them at the service's poll.
//!
//! A read waits for the asks to calm down ([`QUIET`], on the process's clock), then takes all
//! that was asked until then and reads once, on the module's pool: one read at a time per
//! project, one asked during another made after it. Others' changes to files the repository
//! ignores ask for nothing (looked at on the read's thread).

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use kernel::work::Work;
use reactive::{Effects, Later, Model, Tracked, Write};
use version_control::{FileStatus, Operation, Repository, VcsError};

use crate::ignored::Ignored;

/// How long a read waits for the asks to calm down (a save, a formatter after it).
pub const QUIET: Duration = Duration::from_millis(300);

/// How long a batch of changes may hold the reads: one whose end never came (a paste that
/// failed midway) lets them go after this.
pub const HOLD_LIMIT: Duration = Duration::from_secs(600);

/// The pool the reads run on.
const POOL: &str = "git-status";

/// The pool a merged file's check runs on.
const RESOLVE_POOL: &str = "git-conflicts";

/// Where a read is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Phase {
    #[default]
    Idle,
    /// Waiting for the asks to calm down.
    Quiet,
    /// Reading (what was asked until the quiet ended).
    Reading,
}

/// What a read found.
#[derive(Debug)]
pub enum Found {
    /// Only others' changes to ignored files, still there: nothing read.
    Nothing,
    Files {
        files: Vec<FileStatus>,
        /// What the files say of each path, made on the worker (a menu only looks into it).
        lookup: crate::facts::Lookup,
        operation: Option<Operation>,
    },
    /// git refused to run: the repository's own settings run programs (those lines).
    Untrusted(Vec<String>),
    /// It failed otherwise (said in the log).
    Failed,
}

/// What reaches a project's changes.
#[derive(Debug)]
pub enum ChangesMessage {
    /// Read again (a save, `HEAD` moved, a rescan).
    Stale,
    /// Paths others changed on disk: a read unless all of them are ignored.
    Changed(Vec<PathBuf>),
    /// A batch of changes began (no read until it ends) / ended.
    Held(u128, Instant),
    Released(u128),
    /// The project's repository (the service's poll: when it's another).
    Repository(Arc<dyn Repository>),
    /// The project isn't a repository: nothing to read.
    NoRepository,
    /// The quiet before a read ended.
    Quieted,
    Read(Found),
    /// A conflicted file open in a three-part merge: marked resolved once it's saved
    /// without markers.
    Resolving(PathBuf, Arc<dyn Repository>),
    /// A file saved (a resolving one is looked at).
    Saved(PathBuf),
    /// The resolving files these saves were about are looked at (marked resolved or not).
    Looked(Vec<PathBuf>),
    /// The user was asked whether git may run in the repository.
    AskedTrust,
    /// A batch that never ended may let the reads go now: looked at again.
    HoldPassed,
}

/// A project's changes.
#[derive(Default)]
pub struct ChangeSet {
    /// The working tree's files (the domain's port).
    tree: vcs_git_domain::Tree,
    /// The files as last read, and how many reads were made (0: none yet).
    pub files: Tracked<Arc<Vec<FileStatus>>>,
    /// The same files by path, for the menus' facts (made with them, on the worker).
    pub lookup: Arc<crate::facts::Lookup>,
    pub reads: u64,
    /// The operation in progress, as last read.
    pub operation: Option<Operation>,
    pub phase: Phase,
    /// Bumped whenever the effects should look again (an ask, the quiet's end, a read come).
    looks: Tracked<u64>,
    /// Asked to read again; paths others changed since (a read only if one isn't ignored).
    stale: bool,
    candidates: Vec<PathBuf>,
    /// What the quiet ended with, for the read.
    taken: Option<(bool, Vec<PathBuf>)>,
    /// The batches of changes running (their identities, when they began).
    held: Vec<(u128, Instant)>,
    repo: Option<Arc<dyn Repository>>,
    /// The repository's ignore rules (read on the reads' thread).
    ignored: Arc<Ignored>,
    /// git refused to run (the lines that run programs), until the user is asked (once per
    /// opening).
    pub untrusted: Option<Vec<String>>,
    pub asked: bool,
    /// The conflicted files open in a three-part merge, with the repository to mark them in.
    pub resolving: Vec<(PathBuf, Arc<dyn Repository>)>,
    /// Saves to look at: those of a file being resolved (taken out of the list at once, as
    /// it's saved), and those that may be one under another spelling of its path.
    claimed: Vec<(PathBuf, Arc<dyn Repository>)>,
    saved: Vec<PathBuf>,
    /// A check of saves goes on (the next one waits for it: none is replaced, none dropped).
    looking: bool,
    started: u64,
}

impl std::fmt::Debug for ChangeSet {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ChangeSet")
            .field("files", &self.files.get().len())
            .field("phase", &self.phase)
            .finish_non_exhaustive()
    }
}

impl ChangeSet {
    /// A project's changes reading its working tree through `tree`.
    pub fn new(tree: vcs_git_domain::Tree) -> Self {
        Self { tree, ..Self::default() }
    }

    /// A read is asked or going on.
    pub fn busy(&self) -> bool {
        self.stale || !self.candidates.is_empty() || self.phase != Phase::Idle
    }

    /// The repository it reads, if it has one.
    pub fn repository(&self) -> Option<&Arc<dyn Repository>> {
        self.repo.as_ref()
    }

    /// The effects look again after this batch.
    fn ask(&mut self, write: &mut Write) {
        self.looks.update(write, |n| *n += 1);
    }

    /// Paths changed on the disk: kept as the next read's candidates, or (too many) the next
    /// read made whole.
    fn note_changed(&mut self, paths: Vec<PathBuf>) {
        if paths.len() > crate::ignored::MOST {
            self.stale = true;
            return;
        }
        self.candidates.extend(paths);
        if self.candidates.len() > crate::ignored::MOST {
            self.candidates.clear();
            self.stale = true;
        }
    }

    /// A read came back: its files kept (or the repository's ask for trust); the next read,
    /// asked meanwhile, starts from the effects.
    fn read_done(&mut self, found: Found, write: &mut Write) {
        self.phase = Phase::Idle;
        self.ask(write);
        match found {
            Found::Files { files, lookup, operation } => {
                self.reads += 1;
                self.operation = operation;
                self.lookup = Arc::new(lookup);
                self.files.set(write, Arc::new(files));
            }
            Found::Untrusted(lines) => self.untrusted = Some(lines),
            Found::Nothing | Found::Failed => {}
        }
    }
}

impl Model for ChangeSet {
    type Message = ChangesMessage;
    const NAME: &'static str = "git-changes";

    fn apply(&mut self, message: ChangesMessage, write: &mut Write) {
        match message {
            ChangesMessage::Stale => {
                self.stale = true;
                self.ask(write);
            }
            ChangesMessage::Changed(paths) => {
                self.note_changed(paths);
                self.ask(write);
            }
            ChangesMessage::Held(id, at) => self.held.push((id, at)),
            ChangesMessage::Released(id) => {
                self.held.retain(|(h, _)| *h != id);
                self.stale = true;
                self.ask(write);
            }
            ChangesMessage::Repository(repo) => {
                self.repo = Some(repo);
                self.ask(write);
            }
            ChangesMessage::NoRepository => {
                self.repo = None;
                self.stale = false;
                self.candidates.clear();
                self.taken = None;
                self.phase = Phase::Idle;
            }
            // No repository any more: nothing to read.
            ChangesMessage::Quieted if self.repo.is_none() => self.phase = Phase::Idle,
            ChangesMessage::Quieted => {
                // The read covers what came meanwhile too.
                self.taken = Some((self.stale, std::mem::take(&mut self.candidates)));
                self.stale = false;
                self.phase = Phase::Reading;
                self.ask(write);
            }
            ChangesMessage::Read(found) => self.read_done(found, write),
            ChangesMessage::Resolving(path, repo) => {
                self.resolving.retain(|(p, _)| *p != path);
                self.resolving.push((path, repo));
            }
            ChangesMessage::Saved(path) => {
                if self.resolving.is_empty() {
                    return;
                }
                match self.resolving.iter().position(|(p, _)| *p == path) {
                    Some(at) => self.claimed.push(self.resolving.remove(at)),
                    None => self.saved.push(path),
                }
                self.ask(write);
            }
            ChangesMessage::Looked(paths) => {
                self.looking = false;
                self.resolving.retain(|(p, _)| !paths.contains(p));
                self.stale = true;
                self.ask(write);
            }
            ChangesMessage::AskedTrust => {
                self.asked = true;
                self.untrusted = None;
            }
            ChangesMessage::HoldPassed => self.ask(write),
        }
    }

    fn effects(&mut self, run: &mut Effects<'_, ChangesMessage>) {
        self.look_at_saves(run);
        // A batch whose end never came lets the reads go.
        let now = run.now();
        let before = self.held.len();
        self.held.retain(|(_, began)| now.saturating_duration_since(*began) < HOLD_LIMIT);
        if self.held.len() < before {
            tracing::warn!("a batch of changes never ended: the status is read again");
        }
        // Held with a read asked: looked at again when the oldest batch's hold runs out (one
        // whose end never comes lets the reads go by itself).
        let asked = self.stale || !self.candidates.is_empty();
        if asked && let Some(began) = self.held.iter().map(|(_, at)| *at).min() {
            let left = HOLD_LIMIT.saturating_sub(now.saturating_duration_since(began));
            self.started += 1;
            let later = Later { delay: left, work: Work::on(POOL).in_background() };
            run.start_after(later, ("hold", self.started), || ChangesMessage::HoldPassed);
        }
        let Some(repo) = self.repo.clone() else { return };
        match self.phase {
            Phase::Idle => {
                let asked = self.stale || !self.candidates.is_empty();
                if !asked || !self.held.is_empty() {
                    return;
                }
                self.started += 1;
                self.phase = Phase::Quiet;
                let later = Later { delay: QUIET, work: Work::on(POOL).in_background() };
                run.start_after(later, ("quiet", self.started), || ChangesMessage::Quieted);
            }
            Phase::Reading => {
                let Some((stale, candidates)) = self.taken.take() else { return };
                let ignored = Arc::clone(&self.ignored);
                let work = Work::on(POOL).in_background();
                let job =
                    move || ChangesMessage::Read(read(&*repo, &ignored, (stale, &candidates)));
                // A read that fell: nothing new, the next one may go.
                run.start_or(
                    work,
                    ("read", self.started),
                    (job, ChangesMessage::Read(Found::Failed)),
                );
            }
            Phase::Quiet => {}
        }
    }
}

impl ChangeSet {
    /// The saves of files being resolved, looked at on a worker: each one without conflict
    /// markers left marked resolved (the same file however its path is spelled).
    fn look_at_saves(&mut self, run: &mut Effects<'_, ChangesMessage>) {
        if self.looking || (self.saved.is_empty() && self.claimed.is_empty()) {
            return;
        }
        self.looking = true;
        let (saved, claimed) = (std::mem::take(&mut self.saved), std::mem::take(&mut self.claimed));
        let (resolving, tree) = (self.resolving.clone(), self.tree.clone());
        self.started += 1;
        let gave = ChangesMessage::Looked(Vec::new());
        let job = move || {
            let mut looked = Vec::new();
            // Another spelling of a resolving file's path (a link in the project's path).
            let respelled = saved.into_iter().filter_map(|path| {
                let real = tree.real_path(&path)?;
                let found =
                    resolving.iter().find(|(p, _)| tree.real_path(p).as_ref() == Some(&real))?;
                looked.push(found.0.clone());
                Some((path, Arc::clone(&found.1)))
            });
            let to_look: Vec<_> =
                claimed.into_iter().chain(respelled.collect::<Vec<_>>()).collect();
            for (path, repo) in to_look {
                let text = tree.read(&path).unwrap_or_default();
                let relative = version_control::relative_path(repo.root(), &path);
                if let Some(relative) = relative
                    && version_control::Merged::parse(&text).is_resolved()
                    && let Err(e) = repo.mark_resolved(&[relative])
                {
                    tracing::warn!(error = ?e, "can't mark the merged file resolved");
                }
            }
            ChangesMessage::Looked(looked)
        };
        run.start_or(Work::on(RESOLVE_POOL), ("resolve", self.started), (job, gave));
    }
}

/// One read, on the reads' pool: nothing if all that was asked is others' changes to ignored
/// files still there (one gone may have been a folder holding tracked files: read).
fn read(
    repo: &dyn Repository,
    ignored: &Ignored,
    (stale, candidates): (bool, &[PathBuf]),
) -> Found {
    let tree = crate::tree();
    let only_ignored = !stale
        && !candidates.is_empty()
        && candidates.iter().all(|p| tree.exists(p))
        && ignored.all(candidates);
    if only_ignored {
        return Found::Nothing;
    }
    match repo.status() {
        Ok(files) => {
            let lookup = crate::facts::Lookup::new(repo.root(), &files);
            Found::Files { files, lookup, operation: repo.operation() }
        }
        Err(VcsError::Untrusted(lines)) => Found::Untrusted(lines),
        Err(e) => {
            tracing::warn!(error = ?e, "can't read the working tree's status");
            Found::Failed
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/application/changes.rs"]
mod tests;
