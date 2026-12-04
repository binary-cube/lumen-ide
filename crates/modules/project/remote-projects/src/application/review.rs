//! Pull / Push / Sync, reviewed before anything moves, as a model (the component rule): what's
//! reviewed, where the review is, the changes (each checked or not, a conflict's side
//! chosen), and the transfer's progress. Comparing with the server and applying the checked
//! changes are its effects (`remote-plan`, `remote-apply`); applying is a write: it runs to
//! its end even if the review closes first (a stop ends it, mid-file too).

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};

use kernel::work::Work;
use reactive::{Effects, Model, Tracked, Write};
use remote::application::{
    Action, Change, Direction, LocalFiles, RemoteFs, Run, apply, in_scope, list_remote_under, plan,
};
use remote::{RemoteError, content_hash};

use crate::session::{self, State};

/// The pools: comparing with the server, transferring.
const PLAN: &str = "remote-plan";
const APPLY: &str = "remote-apply";

/// Conflicts whose two copies are read for comparing (the first ones), and their size limit.
const COMPARED: usize = 50;
const COMPARED_BYTES: u64 = 2 * 1024 * 1024;

/// What the review is opened with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReviewData {
    /// The remote project (its identity: its session goes by it).
    pub project: kernel::ProjectId,
    /// Its root (where its files are).
    pub root: PathBuf,
    pub direction: Direction,
    /// A folder or a file (relative, with `/`); `""`: the whole project.
    pub scope: String,
    /// Only the files brought already (an on-demand project's Pull / Sync): the server's
    /// others stay there.
    pub fetched_only: bool,
}

/// A change, and both copies of a conflict (server, here) to compare.
#[derive(Debug, Clone)]
pub struct Row {
    pub change: Change,
    pub texts: Option<(String, String)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Phase {
    Planning,
    Review,
    Applying,
    /// `stopped`: the user stopped it (the rest wasn't transferred).
    Done {
        done: usize,
        failed: usize,
        stopped: bool,
    },
    Failed(String),
}

/// A removal (here or on the server).
pub fn is_removal(change: &Change) -> bool {
    matches!(change.action, Action::DeleteLocal | Action::DeleteRemote)
}

/// Checked by "all": anything but a conflict (decided one by one: which copy wins).
pub fn choosable(change: &Change) -> bool {
    !change.conflict
}

/// Which rows "check all" reaches.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reach {
    Every,
    Removals,
}

impl Reach {
    fn picks(self, change: &Change) -> bool {
        match self {
            Self::Every => true,
            Self::Removals => is_removal(change),
        }
    }
}

/// The review's state.
#[derive(Debug)]
pub struct Review {
    pub data: Tracked<Option<ReviewData>>,
    pub phase: Tracked<Phase>,
    pub rows: Tracked<Vec<Row>>,
    /// Transfers done / to do, bytes moved / to move, while applying (written by the
    /// transfer, read when drawn).
    pub progress: Arc<(AtomicUsize, AtomicUsize)>,
    pub bytes: Arc<(AtomicU64, AtomicU64)>,
    cancel: Arc<AtomicBool>,
    /// What's asked and not started yet (the effects run once something moved).
    asked: Option<Asked>,
    asks: Tracked<u64>,
    started: u64,
}

/// The work waiting for the effects.
#[derive(Debug)]
enum Asked {
    Plan,
    Apply(Vec<Change>),
}

impl Default for Review {
    fn default() -> Self {
        Self {
            data: Tracked::default(),
            phase: Tracked::new(Phase::Planning),
            rows: Tracked::default(),
            progress: Arc::default(),
            bytes: Arc::default(),
            cancel: Arc::default(),
            asked: None,
            asks: Tracked::default(),
            started: 0,
        }
    }
}

impl Drop for Review {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

/// What changes the review.
pub enum ReviewMessage {
    /// What's reviewed (compared once the review can be woken: [`ReviewMessage::Start`]).
    Open(ReviewData),
    /// Compared with the server (again).
    Start,
    /// What the server said: the changes, or why not (said already).
    Planned(Result<Vec<Row>, String>),
    /// Row `i` checked or not (a conflict: the server's side, by default).
    Toggle(usize),
    /// Every row `Reach` picks checked, or (all were) unchecked.
    CheckAll(Reach),
    /// Conflict `i` decided: the server's copy (`true`) or ours.
    Take(usize, bool),
    /// The checked changes transferred.
    Apply,
    Applied {
        done: usize,
        failed: usize,
        stopped: bool,
    },
    /// The transfer going on stops (the one mid-file too).
    Stop,
    /// The copies read for comparing let go (the list stays).
    Purge,
    /// What a test starts from, put as it says.
    #[cfg(test)]
    Seed(Seed),
}

/// What a test puts in the review to start from.
#[cfg(test)]
pub type Seed = Box<dyn FnOnce(&mut Review, &mut Write) + Send>;

impl std::fmt::Debug for ReviewMessage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ReviewMessage")
    }
}

impl Review {
    /// The changes checked.
    pub fn chosen(&self) -> usize {
        self.rows.get().iter().filter(|r| r.change.chosen).count()
    }

    /// The rows `reach` picks: how many are checked, of how many (conflicts aren't counted:
    /// checking them all doesn't decide one).
    pub fn checked_of(&self, reach: Reach) -> (usize, usize) {
        let rows = self.rows.get().iter().map(|r| &r.change);
        rows.filter(|c| reach.picks(c) && choosable(c))
            .fold((0, 0), |(on, all), c| (on + usize::from(c.chosen), all + 1))
    }

    /// The transfer was asked to stop.
    pub fn stopping(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }

    fn ask(&mut self, write: &mut Write, asked: Asked) {
        self.asked = Some(asked);
        self.asks.update(write, |n| *n += 1);
    }

    fn start(&mut self, write: &mut Write) {
        self.cancel.store(true, Ordering::Relaxed);
        self.cancel = Arc::default();
        self.rows.set(write, Vec::new());
        let reachable = self.data.get().as_ref().and_then(|d| session::session(d.project));
        if reachable.is_none() {
            self.phase.set(write, Phase::Failed(i18n::t("remote.not_remote")));
            return;
        }
        self.phase.set(write, Phase::Planning);
        self.ask(write, Asked::Plan);
    }

    fn apply(&mut self, write: &mut Write) {
        if *self.phase.get() != Phase::Review || self.chosen() == 0 {
            return;
        }
        let changes: Vec<Change> = self.rows.get().iter().map(|r| r.change.clone()).collect();
        self.progress.0.store(0, Ordering::Relaxed);
        self.progress.1.store(self.chosen(), Ordering::Relaxed);
        self.bytes.0.store(0, Ordering::Relaxed);
        let total: u64 = changes
            .iter()
            .filter(|c| c.chosen)
            .map(|c| match c.action {
                Action::Upload => c.local.as_ref().map_or(0, |l| l.size),
                Action::Download => c.remote.as_ref().map_or(0, |r| r.size),
                Action::DeleteLocal | Action::DeleteRemote => 0,
            })
            .sum();
        self.bytes.1.store(total, Ordering::Relaxed);
        self.phase.set(write, Phase::Applying);
        self.ask(write, Asked::Apply(changes));
    }
}

impl Model for Review {
    type Message = ReviewMessage;
    const NAME: &'static str = "remote-review";

    fn apply(&mut self, message: ReviewMessage, write: &mut Write) {
        use ReviewMessage as M;
        // While transferring, the list is locked: only its end and a stop answer.
        let applying = *self.phase.get() == Phase::Applying;
        match message {
            M::Open(data) => {
                self.cancel.store(true, Ordering::Relaxed);
                self.data.set(write, Some(data));
                self.phase.set(write, Phase::Planning);
            }
            M::Start => self.start(write),
            M::Planned(Ok(rows)) => {
                self.rows.set(write, rows);
                self.phase.set(write, Phase::Review);
            }
            M::Planned(Err(why)) => self.phase.set(write, Phase::Failed(why)),
            M::Toggle(i) if !applying => self.rows.update(write, |rows| {
                let Some(row) = rows.get_mut(i) else { return };
                // A conflict is checked by choosing a side (the server's by default).
                if row.change.conflict && !row.change.chosen {
                    row.change.take(true);
                } else {
                    row.change.chosen = !row.change.chosen;
                }
            }),
            M::CheckAll(reach) if !applying => {
                let (on, all) = self.checked_of(reach);
                let chosen = on < all;
                self.rows.update(write, |rows| {
                    for row in
                        rows.iter_mut().filter(|r| reach.picks(&r.change) && choosable(&r.change))
                    {
                        row.change.chosen = chosen;
                    }
                });
            }
            M::Take(i, server) if !applying => self.rows.update(write, |rows| {
                if let Some(row) = rows.get_mut(i) {
                    row.change.take(server);
                }
            }),
            M::Apply => self.apply(write),
            M::Applied { done, failed, stopped } => {
                self.phase.set(write, Phase::Done { done, failed, stopped });
            }
            M::Stop => self.cancel.store(true, Ordering::Relaxed),
            M::Purge => self.rows.update(write, |rows| {
                for row in rows {
                    row.texts = None;
                }
            }),
            M::Toggle(_) | M::CheckAll(_) | M::Take(..) => {}
            #[cfg(test)]
            M::Seed(seed) => seed(self, write),
        }
    }

    fn effects(&mut self, run: &mut Effects<'_, ReviewMessage>) {
        let Some(asked) = self.asked.take() else { return };
        let Some(data) = self.data.get().clone() else { return };
        let Some(state) = session::session(data.project) else { return };
        let cancel = Arc::clone(&self.cancel);
        self.started += 1;
        match asked {
            Asked::Plan => {
                let gave = ReviewMessage::Planned(Err(i18n::t("remote.work_stopped")));
                let job = move || {
                    let rows = compare_with_server(&state, &data, &cancel).map_err(|e| {
                        let why = super::wizard::explain(&e);
                        // The server limited the connections: said, with how many it takes.
                        match state.hint() {
                            Some(hint) => format!("{why} — {hint}"),
                            None => why,
                        }
                    });
                    ReviewMessage::Planned(rows)
                };
                run.start_or(Work::on(PLAN), ("plan", self.started), (job, gave));
            }
            Asked::Apply(changes) => {
                let counted = Counted {
                    progress: Arc::clone(&self.progress),
                    bytes: Arc::clone(&self.bytes),
                    cancel,
                };
                // A transfer that fell: all of it failed, the review may be left.
                let gave = ReviewMessage::Applied { done: 0, failed: changes.len(), stopped: true };
                let job = move || transfer(&state, &changes, &counted);
                run.start_kept_or(Work::on(APPLY), ("apply", self.started), (job, gave));
            }
        }
    }
}

/// Compares the scope with the server (on a worker): the changes, both copies of the first
/// conflicts.
pub(crate) fn compare_with_server(
    state: &State,
    data: &ReviewData,
    cancel: &AtomicBool,
) -> Result<Vec<Row>, RemoteError> {
    let (scope, fetched_only) = (data.scope.as_str(), data.fetched_only);
    let connection = &state.saved.connection;
    // One session for every listing, opened again (waiting longer each time) when the
    // server drops it; each folder listed fills the tree meanwhile (on demand).
    let learn = |dir: &str, entries: &[remote::RemoteEntry]| state.learn_listing(dir, entries);
    let mut fs =
        crate::pool::Resilient::new(state.connector.as_ref(), state.retry()).listing_to(&learn);
    let cancelled = || cancel.load(Ordering::Relaxed);
    let remote = list_remote_under((connection, &mut fs), (scope, &cancelled))?;
    let local = session::local_copy(&state.saved.local);
    let here: Vec<_> = local.list().into_iter().filter(|l| in_scope(&l.path, scope)).collect();
    let manifest = state.manifest.lock().map(|m| m.clone()).unwrap_or_default();
    let hash = |path: &str| local.read(path).ok().map(|b| content_hash(&b));
    let changes = plan((connection, &manifest), (&here, &remote), (data.direction, &hash));
    let mut compared = 0;
    let mut rows = Vec::new();
    // On demand: what was never brought isn't a change (it simply stays on the server).
    let brought = |c: &Change| c.local.is_some() || manifest.get(&c.path).is_some();
    let changes = changes.into_iter().filter(|c| in_scope(&c.path, scope));
    for change in changes.filter(|c| !fetched_only || brought(c)) {
        let small = |size: Option<u64>| size.is_some_and(|s| s <= COMPARED_BYTES);
        let texts = (change.conflict
            && compared < COMPARED
            && small(change.remote.as_ref().map(|r| r.size))
            && small(change.local.as_ref().map(|l| l.size)))
        .then(|| {
            compared += 1;
            let server = fs.read(&change.path).ok()?;
            let mine = local.read(&change.path).ok()?;
            Some((
                String::from_utf8_lossy(&server).into_owned(),
                String::from_utf8_lossy(&mine).into_owned(),
            ))
        })
        .flatten();
        rows.push(Row { change, texts });
    }
    Ok(rows)
}

/// What a transfer counts as it goes, and its stop.
struct Counted {
    /// Transfers done / to do, bytes moved / to move.
    progress: Arc<(AtomicUsize, AtomicUsize)>,
    bytes: Arc<(AtomicU64, AtomicU64)>,
    cancel: Arc<AtomicBool>,
}

/// The checked `changes` transferred in parallel (each in the Remote log), counted as they
/// go, the manifest kept after.
fn transfer(state: &State, changes: &[Change], counted: &Counted) -> ReviewMessage {
    let Counted { progress, bytes, cancel } = counted;
    state.running(true);
    // One operation for the Task Manager: what's checked.
    let checked: Vec<Change> = changes.iter().filter(|c| c.chosen).cloned().collect();
    let operation = state.begin(&checked);
    // Its "Stop" in the Task Manager is the review's own.
    state.stoppable(operation, Arc::clone(cancel));
    let local = session::local_copy(&state.saved.local);
    let mut manifest = state.manifest.lock().map(|m| m.clone()).unwrap_or_default();
    let run = Run {
        // Only uploads (Push): as many as uploads may run; else as downloads.
        workers: if changes.iter().all(|c| matches!(c.action, Action::Upload)) {
            state.limits().uploads
        } else {
            state.limits().downloads
        },
        retry: state.retry(),
        now: &session::now,
        on_transfer: &|transfer| {
            progress.0.fetch_add(1, Ordering::Relaxed);
            state.record(transfer);
            state.file_of(operation);
        },
        on_bytes: &|action, n| {
            bytes.0.fetch_add(n, Ordering::Relaxed);
            state.moved(action, n);
            state.bytes_of(operation, n);
        },
        cancelled: &|| cancel.load(Ordering::Relaxed),
        parallel: &session::threads,
        pause: &std::thread::sleep,
    };
    let done = apply((changes, state.connector.as_ref()), (&local, &mut manifest, &run));
    state.keep(manifest, &done);
    state.running(false);
    let stopped = cancel.load(Ordering::Relaxed);
    state.finish(operation, &done, stopped);
    let ok = done.iter().filter(|t| t.error.is_none()).count();
    // Those cut short by the stop didn't fail.
    let cancelled = RemoteError::Cancelled.to_string();
    let failed =
        done.iter().filter(|t| t.error.as_ref().is_some_and(|e| !e.contains(&cancelled))).count();
    ReviewMessage::Applied { done: ok, failed, stopped }
}

#[cfg(test)]
#[path = "../../tests/unit/application/review.rs"]
mod tests;
