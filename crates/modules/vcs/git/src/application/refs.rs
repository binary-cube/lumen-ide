//! A repository's references as a model (the component rule): what was last read of them —
//! its branches and tags, each local branch against what it tracks, its remotes, the current
//! branch's state, its stashes and submodules — and how many reads there were.
//!
//! A read is its effect, on the `git-refs` pool: one at a time, one asked meanwhile made
//! right after (the newest state of the repository read). One that falls ends the wait with
//! what was read before. What moves the references (a push, a commit, a checkout) reaches it
//! through its inbox, from any thread.

use std::sync::Arc;

use kernel::work::Work;
use reactive::{Effects, Model, Tracked, Write};
use version_control::{RefLabel, Repository, Stash, SyncState};

/// The pool the references are read on.
const POOL: &str = "git-refs";

/// What was read of the repository's references.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RepoRefs {
    pub refs: Vec<RefLabel>,
    /// Each local branch against its upstream.
    pub states: Vec<SyncState>,
    pub remotes: Vec<String>,
    /// The current branch against its upstream (`None`: detached, or nothing tracked).
    pub sync: Option<SyncState>,
    pub stashes: Vec<Stash>,
    pub submodules: Vec<String>,
}

/// The model's state.
pub struct RefsRead {
    repo: Arc<dyn Repository>,
    /// A read asked; one going; one asked while it went.
    asked: bool,
    pub reading: bool,
    again: bool,
    reads_started: u64,
    /// The last read, and how many there were (0: none yet).
    pub read: Tracked<Option<Arc<RepoRefs>>>,
    pub reads: u64,
}

impl std::fmt::Debug for RefsRead {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RefsRead").field("reads", &self.reads).finish_non_exhaustive()
    }
}

/// What changes it.
#[derive(Debug)]
pub enum RefsMessage {
    /// Read (again): the references may have moved.
    Read,
    /// Read `n` came (`None`: it fell).
    Came(u64, Option<RepoRefs>),
}

impl RefsRead {
    /// The references of `repo`, not read yet.
    pub fn new(repo: Arc<dyn Repository>) -> Self {
        Self {
            repo,
            asked: false,
            reading: false,
            again: false,
            reads_started: 0,
            read: Tracked::default(),
            reads: 0,
        }
    }
}

impl Model for RefsRead {
    type Message = RefsMessage;
    const NAME: &'static str = "git-refs";

    fn apply(&mut self, message: RefsMessage, write: &mut Write) {
        match message {
            RefsMessage::Read => {
                if self.reading {
                    self.again = true;
                    return;
                }
                self.asked = true;
                self.reading = true;
                self.reads_started += 1;
                // Moved: what follows the reads looks again.
                self.read.update(write, |_| {});
            }
            RefsMessage::Came(n, came) => {
                if n != self.reads_started {
                    return;
                }
                self.reading = false;
                if let Some(came) = came {
                    let changed = self.read.get().as_deref() != Some(&came);
                    if changed || self.reads == 0 {
                        self.reads += 1;
                        self.read.set(write, Some(Arc::new(came)));
                    }
                }
                if std::mem::take(&mut self.again) {
                    self.asked = true;
                    self.reading = true;
                    self.reads_started += 1;
                    self.read.update(write, |_| {});
                }
            }
        }
    }

    fn effects(&mut self, run: &mut Effects<'_, RefsMessage>) {
        if !std::mem::take(&mut self.asked) {
            return;
        }
        let (repo, n) = (Arc::clone(&self.repo), self.reads_started);
        let job = move || {
            let repo = repo.as_ref();
            RefsMessage::Came(
                n,
                Some(RepoRefs {
                    refs: repo.refs(),
                    states: repo.branch_states(),
                    remotes: repo.remotes().into_iter().map(|r| r.name).collect(),
                    sync: repo.sync_state(),
                    stashes: repo.stashes(),
                    submodules: repo.submodules(),
                }),
            )
        };
        run.start_or(Work::on(POOL), ("read", n), (job, RefsMessage::Came(n, None)));
    }
}
