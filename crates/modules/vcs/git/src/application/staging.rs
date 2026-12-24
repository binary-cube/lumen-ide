//! The Commit view's state as a model (plan 104, the component rule): the branch and the
//! changed files as the staging area sees them, the file shown and its changes, what the last
//! action said, amending, committing. What the view asks is a message; the repository's reads
//! and writes are its effects, on the module's pools. A write (a file staged, a hunk thrown
//! away, the commit) runs to its end even if the view closes first.

use std::sync::Arc;

use kernel::work::Work;
use reactive::{Effects, Model, Tracked, Write};
use version_control::application::{CommitError, amend_selected};
use version_control::{FileState, Repository, StagedFile, VcsError};

use super::diff::{DiffAsked, FileDiff, read_diff};

/// The pool the status and the changes are read on.
const READS: &str = "git-status";
/// The pool the writes run on.
const WRITES: &str = "git-commit";

/// What a repository job ends with.
pub type Done = Result<(), VcsError>;

/// What a job does with the repository.
type Job = Box<dyn FnOnce(&dyn Repository) -> Done + Send>;

/// A job on the repository (staging, throwing away, resetting), run in the background.
pub struct Act(Job);

impl Act {
    pub fn new(job: impl FnOnce(&dyn Repository) -> Done + Send + 'static) -> Self {
        Self(Box::new(job))
    }
}

impl std::fmt::Debug for Act {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Act")
    }
}

/// A question's answer, carried to the host: "yes" sends its job to the model; dropped
/// without one (answered no, closed), it tells the model nothing was done.
pub struct Answer(Option<reactive::Inbox<StagingMessage>>);

impl Answer {
    pub fn new(inbox: reactive::Inbox<StagingMessage>) -> Self {
        Self(Some(inbox))
    }

    /// Yes: `act` runs.
    pub fn yes(mut self, act: Act) {
        if let Some(inbox) = self.0.take() {
            inbox.send(StagingMessage::Act(act));
        }
    }
}

impl Drop for Answer {
    fn drop(&mut self) {
        if let Some(inbox) = self.0.take() {
            inbox.send(StagingMessage::Declined);
        }
    }
}

impl std::fmt::Debug for Answer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Answer")
    }
}

/// A file's group in the lists, shown in this order: what's new (added, not tracked yet),
/// then what's deleted, then the rest (modified, renamed, in conflict).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListGroup {
    New,
    Deleted,
    Changed,
}

impl ListGroup {
    /// The groups in the order shown.
    pub const SHOWN: [Self; 3] = [Self::New, Self::Deleted, Self::Changed];

    pub fn of(state: FileState) -> Self {
        match state {
            FileState::Added | FileState::Untracked => Self::New,
            FileState::Deleted => Self::Deleted,
            FileState::Modified | FileState::Renamed | FileState::Conflicted => Self::Changed,
        }
    }
}

/// The places in `files` of the staged (or not staged) list: the new files first, then the
/// deleted ones, then the rest, each group by path (as read).
pub fn list(files: &[StagedFile], staged: bool) -> Vec<usize> {
    let state = |f: &StagedFile| if staged { f.staged } else { f.unstaged };
    let mut out = Vec::new();
    for group in ListGroup::SHOWN {
        out.extend(
            (0..files.len())
                .filter(|&i| state(&files[i]).is_some_and(|s| ListGroup::of(s) == group)),
        );
    }
    out
}

/// Amending the last commit: on, whether it was pushed already, the message before (back
/// when it's turned off).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Amend {
    pub on: bool,
    pub pushed: bool,
    before: Option<String>,
}

/// What a commit takes: the staged files (what an amend keeps) and the message.
#[derive(Debug, Clone)]
pub struct Commit {
    pub paths: Vec<String>,
    pub message: String,
}

/// The Commit view's state.
#[derive(Debug, Default)]
pub struct Staging {
    repo: Option<Arc<dyn Repository>>,
    /// The working tree's files (the domain's port), for the changes read.
    tree: vcs_git_domain::Tree,
    pub branch: Tracked<Option<String>>,
    /// The changed files, as the staging area sees them.
    pub files: Tracked<Vec<StagedFile>>,
    /// The file shown beside the lists, and from which list (`true`: the staged one).
    pub selected: Tracked<Option<(String, bool)>>,
    /// Its changes, once read.
    pub diff: Tracked<Option<Arc<FileDiff>>>,
    /// The last outcome: its text, and whether it's an error.
    pub outcome: Tracked<Option<(String, bool)>>,
    pub amend: Tracked<Amend>,
    /// The message the field takes (amending brought the last one in, turned off brought
    /// back the one before, a commit emptied it): its stamp says when.
    pub message: Tracked<String>,
    /// Commits made, counted (the view lets its draft go at each).
    pub committed: Tracked<u64>,
    /// Jobs and commits ended, counted (what the view did itself: the project's status is
    /// told at each).
    pub ended: Tracked<u64>,
    /// A question is asked through the host: nothing to do until its answer.
    pub asking: Tracked<bool>,
    /// The status asked, the changes asked (each a count: a newer ask replaces the older).
    reads: Tracked<u64>,
    read: u64,
    diffs: Tracked<u64>,
    diffed: u64,
    /// What waits to be started: the jobs, a commit, a look at the last commit (amend);
    /// counted as they're asked (the effects run once something moved).
    acts: Vec<Act>,
    asked: Tracked<u64>,
    committing: Option<Commit>,
    looking: bool,
    /// What's running (none twice), and the starts counted (each its own version).
    running: Running,
    started: u64,
}

/// What's running in the background.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
struct Running {
    reading: bool,
    diffing: bool,
    acting: bool,
    committing: bool,
    looking: bool,
}

/// What changes the Commit view's state.
#[derive(Debug)]
pub enum StagingMessage {
    /// The repository it works on (`None`: none any more).
    Repository(Option<Arc<dyn Repository>>),
    /// The working tree's files, as the module wired them.
    Tree(vcs_git_domain::Tree),
    /// The status read again (the files changed, here or outside).
    Read,
    StatusRead(Option<String>, Result<Vec<StagedFile>, VcsError>),
    /// A file shown, from that list (`None`: none).
    Select(Option<(String, bool)>),
    DiffRead(Arc<FileDiff>),
    /// A question asked through the host first (nothing runs until its answer).
    Asking,
    /// Answered no (or closed): nothing was done.
    Declined,
    /// A job on the repository; the lists read again once it's done.
    Act(Act),
    Acted(Done),
    Commit(Commit),
    Committed(Result<String, CommitError>),
    /// Amending turned on (the message now kept for when it's off) or off.
    Amend {
        on: bool,
        message: String,
    },
    AmendRead(Option<String>, bool),
    /// What the tests start from, put as it is.
    #[cfg(test)]
    Shown {
        files: Vec<StagedFile>,
        selected: Option<(String, bool)>,
        diff: Option<FileDiff>,
    },
}

impl Staging {
    /// Something is read or written in the background.
    pub fn busy(&self) -> bool {
        let r = self.running;
        r.reading || r.diffing || r.acting || r.committing || r.looking
    }

    /// The status is being read.
    pub fn reading(&self) -> bool {
        self.running.reading || *self.reads.get() > self.read
    }

    /// A commit is running.
    pub fn committing(&self) -> bool {
        self.running.committing || self.committing.is_some()
    }

    /// The changes asked for so far, counted (a key at a list's end asks none).
    #[cfg(test)]
    pub fn asked_diffs(&self) -> u64 {
        *self.diffs.get()
    }

    /// The staged files' paths, in the list's order.
    pub fn staged_paths(&self) -> Vec<String> {
        let files = self.files.get();
        list(files, true).into_iter().map(|i| files[i].path.clone()).collect()
    }

    /// The selection kept if it's still in its list, else the first file (unstaged first).
    fn reselect(&mut self, write: &mut Write) {
        let files = self.files.get();
        let there = self.selected.get().as_ref().is_some_and(|(path, staged)| {
            list(files, *staged).into_iter().any(|i| files[i].path == *path)
        });
        if !there {
            let first =
                |staged| list(files, staged).first().map(|i| (files[*i].path.clone(), staged));
            let next = first(false).or_else(|| first(true));
            self.selected.set(write, next);
        }
        self.ask_diff(write);
    }

    fn ask_diff(&mut self, write: &mut Write) {
        if self.selected.get().is_none() && self.diff.get().is_some() {
            self.diff.set(write, None);
        }
        self.diffs.update(write, |n| *n += 1);
    }

    fn said(&mut self, write: &mut Write, text: String, error: bool) {
        self.outcome.set(write, Some((text, error)));
    }
}

impl Staging {
    /// A commit's end: committed (the message empties, amending ends, its short id said),
    /// or why not; the status read again.
    fn committed(&mut self, write: &mut Write, result: Result<String, CommitError>) {
        self.running.committing = false;
        self.ended.update(write, |n| *n += 1);
        let said = match result {
            Ok(id) => {
                // Committed: the message empties, amending ends.
                self.message.set(write, String::new());
                self.amend.set(write, Amend::default());
                self.committed.update(write, |n| *n += 1);
                let short: String = id.chars().take(7).collect();
                (i18n::tr!("git.committed", id = short), false)
            }
            Err(CommitError::NothingSelected) => (i18n::t("git.nothing_selected"), true),
            Err(CommitError::NoMessage) => (i18n::t("git.no_message"), true),
            Err(CommitError::Vcs(e)) => (crate::error_message(&e), true),
        };
        self.said(write, said.0, said.1);
        self.reads.update(write, |n| *n += 1);
    }

    /// Amending turned on (the message kept to bring back, the last commit looked at) or off
    /// (the message before it brought back).
    fn amend_to(&mut self, write: &mut Write, (on, message): (bool, String)) {
        if on == self.amend.get().on {
            return;
        }
        if on {
            self.amend.set(write, Amend { on, pushed: false, before: Some(message) });
            self.looking = true;
        } else {
            let before = self.amend.get().before.clone();
            self.amend.set(write, Amend::default());
            self.looking = false;
            if let Some(before) = before {
                self.message.set(write, before);
            }
        }
    }

    /// The last commit looked at for amending: its message, whether it was pushed (amending
    /// turned off meanwhile: let go).
    fn amend_read(&mut self, write: &mut Write, (last, pushed): (Option<String>, bool)) {
        self.running.looking = false;
        if !self.amend.get().on {
            return;
        }
        self.amend.update(write, |a| a.pushed = pushed);
        if let Some(last) = last {
            self.message.set(write, last);
        }
    }
}

impl Model for Staging {
    type Message = StagingMessage;
    const NAME: &'static str = "git-staging";

    fn apply(&mut self, message: StagingMessage, write: &mut Write) {
        use StagingMessage as M;
        match message {
            M::Tree(tree) => self.tree = tree,
            M::Repository(repo) => {
                self.repo = repo;
                self.files.set(write, Vec::new());
                self.selected.set(write, None);
                self.diff.set(write, None);
                self.outcome.set(write, None);
                self.reads.update(write, |n| *n += 1);
            }
            M::Read => self.reads.update(write, |n| *n += 1),
            M::StatusRead(branch, result) => {
                self.running.reading = false;
                self.branch.set_if_changed(write, branch);
                match result {
                    Ok(files) => {
                        self.files.set(write, files);
                        self.reselect(write);
                    }
                    Err(e) => self.said(write, crate::error_message(&e), true),
                }
            }
            M::Select(selected) => {
                self.selected.set(write, selected);
                self.ask_diff(write);
            }
            M::DiffRead(diff) => {
                self.running.diffing = false;
                // The one still shown: an older file's changes are let go.
                let wanted = self
                    .selected
                    .get()
                    .as_ref()
                    .is_some_and(|(path, staged)| *path == diff.path && *staged == diff.staged);
                if wanted {
                    self.diff.set(write, Some(diff));
                }
            }
            M::Asking => self.asking.set_if_changed(write, true),
            M::Declined => self.asking.set_if_changed(write, false),
            M::Act(act) => {
                self.asking.set_if_changed(write, false);
                self.outcome.set_if_changed(write, None);
                self.acts.push(act);
                self.asked.update(write, |n| *n += 1);
            }
            M::Acted(done) => {
                self.running.acting = false;
                self.ended.update(write, |n| *n += 1);
                if let Err(e) = done {
                    self.said(write, crate::error_message(&e), true);
                }
                self.reads.update(write, |n| *n += 1);
            }
            M::Commit(commit) => {
                self.outcome.set_if_changed(write, None);
                self.committing = Some(commit);
                self.asked.update(write, |n| *n += 1);
            }
            M::Committed(result) => self.committed(write, result),
            M::Amend { on, message } => self.amend_to(write, (on, message)),
            #[cfg(test)]
            M::Shown { files, selected, diff } => {
                self.files.set(write, files);
                self.selected.set(write, selected);
                self.diff.set(write, diff.map(Arc::new));
            }
            M::AmendRead(last, pushed) => self.amend_read(write, (last, pushed)),
        }
    }

    /// What's asked started: the status, the changes of the file shown, the jobs, a commit,
    /// a look at the last commit.
    fn effects(&mut self, run: &mut Effects<'_, StagingMessage>) {
        let Some(repo) = self.repo.clone() else {
            self.acts.clear();
            self.committing = None;
            return;
        };
        if *self.reads.get() > self.read && !self.running.acting && !self.running.committing {
            self.read = *self.reads.get();
            self.running.reading = true;
            let repo = Arc::clone(&repo);
            let job = move || StagingMessage::StatusRead(repo.branch(), repo.staged_files());
            let gave = StagingMessage::StatusRead(
                None,
                Err(VcsError::Failed(i18n::t("git.work_stopped"))),
            );
            run.start_or(Work::on(READS), ("status", self.read), (job, gave));
        }
        if *self.diffs.get() > self.diffed {
            self.diffed = *self.diffs.get();
            if let Some((path, staged)) = self.selected.get().clone() {
                let state = self
                    .files
                    .get()
                    .iter()
                    .find(|f| f.path == path)
                    .and_then(|f| if staged { f.staged } else { f.unstaged });
                self.running.diffing = true;
                let (repo, tree) = (Arc::clone(&repo), self.tree.clone());
                let none = FileDiff::none(path.clone(), staged);
                let gave = StagingMessage::DiffRead(Arc::new(none));
                let job = move || {
                    let diff = read_diff((&*repo, &*tree), DiffAsked { path, staged, state });
                    StagingMessage::DiffRead(Arc::new(diff))
                };
                run.start_or(Work::on(READS), ("diff", self.diffed), (job, gave));
            }
        }
        for Act(job) in std::mem::take(&mut self.acts) {
            self.started += 1;
            self.running.acting = true;
            let repo = Arc::clone(&repo);
            let gave = StagingMessage::Acted(Err(VcsError::Failed(i18n::t("git.work_stopped"))));
            let job = move || StagingMessage::Acted(job(&*repo));
            run.start_kept_or(Work::on(WRITES), ("act", self.started), (job, gave));
        }
        if let Some(Commit { paths, message }) = self.committing.take() {
            self.started += 1;
            self.running.committing = true;
            let (amend, repo) = (self.amend.get().on, Arc::clone(&repo));
            let gave = StagingMessage::Committed(Err(CommitError::Vcs(VcsError::Failed(i18n::t(
                "git.work_stopped",
            )))));
            let job = move || {
                StagingMessage::Committed(if amend {
                    amend_selected(repo.as_ref(), &paths, &message)
                } else {
                    repo.commit_staged(&message).map_err(CommitError::Vcs)
                })
            };
            run.start_kept_or(Work::on(WRITES), ("commit", self.started), (job, gave));
        }
        if std::mem::take(&mut self.looking) {
            self.started += 1;
            self.running.looking = true;
            let job =
                move || StagingMessage::AmendRead(repo.last_commit_message(), repo.head_pushed());
            run.start_or(
                Work::on(WRITES),
                ("amend", self.started),
                (job, StagingMessage::AmendRead(None, false)),
            );
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/application/staging.rs"]
mod tests;
