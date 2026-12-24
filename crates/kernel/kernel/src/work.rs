//! Background workers: a bounded pool instead of a thread per job. Each kind of work has
//! its pool, named (its threads' CPU is shown under that name in the Task Manager). Threads
//! start when work arrives (never more than [`Pool::limit`], and past the first only within
//! the process's [`budget`]) and end after [`IDLE`] without work, so an idle app holds none.
//! A job waiting while every thread is busy waits in its pool's queue: a pool never runs
//! out of threads, it orders what waits by [`Priority`] (five levels, the module asking says
//! which; a job waiting long enough climbs, none waits for ever). A pool is
//! [`Kind::Operational`] (short work the user waits for) or [`Kind::Long`]: its kind gives its
//! jobs' default level and the threshold past which [`guard`] calls a job stuck (a blocked
//! pool is lent a spare thread). Each thread runs at the system's class of its job's level
//! ([`qos`]).
//!
//! A job that may become useless (its project closed, a newer request) takes a [`Cancel`]:
//! cancelled before it starts, it doesn't run; while running, it can check it.

mod budget;
mod guard;
mod pending;
mod pools;
mod priority;
mod qos;
mod returns;
mod runner;
mod timers;

pub use budget::{Budget, budget};
pub use guard::{GUARD_EVERY, NOW_MOST, SPARE_MOST, Told, when_told};
pub use pending::Pending;
pub use pools::{Kind, PoolStats, kind, limit, pools};
pub use priority::{AGE_STEP, Priority};
pub use returns::{ReturnTo, Returns};
pub use runner::{AtOnce, Job, Manual, OnPool, OnPools, Pools, Runner};
pub use timers::{Deadline, after, every};

use crate::sync::Locked;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::{Duration, Instant};

/// How long a worker waits for work before it ends.
pub const IDLE: Duration = Duration::from_secs(30);

/// A job's cancellation, shared by whoever may cancel it and the job. Cloning is cheap.
#[derive(Debug, Clone, Default)]
pub struct Cancel(Arc<AtomicBool>);

impl Cancel {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn cancel(&self) {
        self.0.store(true, Ordering::Relaxed);
    }

    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}

type Task = (Option<Cancel>, Box<dyn FnOnce() + Send>);

/// How long a pool refused a thread by the system (with none alive) waits to try again.
const SPAWN_RETRY: Duration = Duration::from_secs(1);

#[derive(Default)]
struct State {
    /// The jobs waiting, by level.
    queues: priority::Queues<Task>,
    /// Workers alive, and how many of them wait for work.
    workers: usize,
    idle: usize,
    /// The jobs running: their worker's number and since when (what the guard looks at).
    running: Vec<(u64, Instant)>,
    next_worker: u64,
    /// Threads past the limit lent while the pool is blocked (the guard's), given back once
    /// none is stuck.
    spare: usize,
    /// The next try after the system refused a thread, the pool having none.
    retry: Option<timers::Deadline>,
}

struct Shared {
    state: Mutex<State>,
    ready: Condvar,
    /// The threads it may have (a name's declared limit may change it: [`limit`]).
    limit: AtomicUsize,
    /// Its [`Kind`] (a name's declared kind may change it: [`kind`]).
    kind: AtomicU8,
    idle: Duration,
    name: &'static str,
    /// What its jobs did (see [`pools`]).
    done: pools::Done,
    /// A stuck job was told (once per episode, until none is stuck).
    told_stuck: AtomicBool,
    /// A job too long at [`Priority::Now`] was told (once for the pool).
    told_now: AtomicBool,
    /// The [`Pool`] handles alive (its workers aside): at none, nobody can give it work
    /// again, so its idle workers end at once instead of after `idle` (a closed project's
    /// pool frees the process's budget right away).
    owners: AtomicUsize,
}

impl Shared {
    /// Nobody holds the pool any more: no job can come after the ones queued.
    fn let_go(&self) -> bool {
        self.owners.load(Ordering::Acquire) == 0
    }
}

/// A bounded pool of named worker threads (see the module's doc).
pub struct Pool {
    shared: Arc<Shared>,
}

impl Pool {
    /// A handle on `shared`, counted among its owners.
    fn held(shared: Arc<Shared>) -> Self {
        shared.owners.fetch_add(1, Ordering::AcqRel);
        Self { shared }
    }
}

impl Clone for Pool {
    fn clone(&self) -> Self {
        Self::held(Arc::clone(&self.shared))
    }
}

impl Drop for Pool {
    /// The last handle gone: its idle workers told, so they end now (the jobs queued still
    /// run first).
    fn drop(&mut self) {
        if self.shared.owners.fetch_sub(1, Ordering::AcqRel) == 1 {
            // Under the lock: a worker about to wait sees it, or is woken by it.
            let _state = self.lock();
            self.shared.ready.notify_all();
        }
    }
}

impl std::fmt::Debug for Pool {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Pool").field("limit", &self.limit()).finish_non_exhaustive()
    }
}

/// A pool's usual limit: the cores but one (the UI's), at least 2, at most 8.
pub fn default_limit() -> usize {
    let cores = std::thread::available_parallelism().map_or(2, std::num::NonZero::get);
    cores.saturating_sub(1).clamp(2, 8)
}

/// Runs `job` on the shared pool named `name` (made at its first job, at most
/// [`default_limit`] threads, each ending when idle), at its kind's level: for one-off work
/// a view or a command starts — a log page, a diff, a search — instead of a thread each time.
/// Its threads bear the name (the Task Manager shows their CPU under it).
pub fn run(name: &'static str, job: impl FnOnce() + Send + 'static) {
    start(Work::on(name), job);
}

/// A piece of work for a named pool: which, who waits for it, what cancels it.
#[derive(Debug, Clone)]
pub struct Work {
    /// The pool's name (ours, static): its threads bear it.
    pub pool: &'static str,
    /// How urgent it is (`None`: its pool's kind says: [`Kind::default_priority`]).
    pub priority: Option<Priority>,
    /// What cancels it before it starts (its project's, a newer request's).
    pub cancel: Option<Cancel>,
}

impl Work {
    /// Work on the pool `pool`, at its kind's level, cancelled by nothing.
    pub fn on(pool: &'static str) -> Self {
        Self { pool, priority: None, cancel: None }
    }

    /// At `priority` (the module says how urgent its job is).
    #[must_use]
    pub fn priority(self, priority: Priority) -> Self {
        Self { priority: Some(priority), ..self }
    }

    /// Nobody waits for it right now ([`Priority::Background`]).
    #[must_use]
    pub fn in_background(self) -> Self {
        self.priority(Priority::Background)
    }

    /// Not run if `cancel` is cancelled before it starts.
    #[must_use]
    pub fn cancelled_by(self, cancel: &Cancel) -> Self {
        Self { cancel: Some(cancel.clone()), ..self }
    }
}

/// Runs `job` as `work` says, on the shared pool of its name ([`run`] is the short way for
/// work the user waits for, never cancelled).
pub fn start(work: Work, job: impl FnOnce() + Send + 'static) {
    let pool = pool(work.pool);
    let priority = work.priority.unwrap_or_else(|| pool.kind().default_priority());
    pool.spawn(priority, work.cancel.as_ref(), job);
}

/// The shared pool named `name`, made at its first use.
fn pool(name: &'static str) -> Pool {
    pools::named(name)
}

impl Pool {
    /// At most `limit` threads named `name`, each ending after `idle` without work.
    pub fn new(name: &'static str, limit: usize, idle: Duration) -> Self {
        let shared = Shared {
            state: Mutex::new(State::default()),
            ready: Condvar::new(),
            limit: AtomicUsize::new(limit.max(1)),
            kind: AtomicU8::new(Kind::Operational as u8),
            idle,
            name,
            done: pools::Done::default(),
            told_stuck: AtomicBool::new(false),
            told_now: AtomicBool::new(false),
            owners: AtomicUsize::new(0),
        };
        let shared = Arc::new(shared);
        pools::register(&shared);
        Self::held(shared)
    }

    pub fn limit(&self) -> usize {
        self.shared.limit.load(Ordering::Relaxed)
    }

    /// Workers alive right now (for the Task Manager, for tests).
    pub fn workers(&self) -> usize {
        self.lock().workers
    }

    /// Its name (its threads bear it).
    pub fn name(&self) -> &'static str {
        self.shared.name
    }

    /// Its kind (what its jobs are by default, when one is stuck).
    pub fn kind(&self) -> Kind {
        Kind::from_u8(self.shared.kind.load(Ordering::Relaxed))
    }

    /// Its kind from now on.
    pub fn set_kind(&self, kind: Kind) {
        self.shared.kind.store(kind as u8, Ordering::Relaxed);
    }

    /// Some job of it runs now.
    pub fn running(&self) -> bool {
        !self.lock().running.is_empty()
    }

    /// Runs `job` on a worker at `priority`; with `cancel`, not at all if it's cancelled
    /// before it starts. Every thread busy: it waits in the queue (never a thread past the
    /// limit; past the first, only within the process's budget).
    pub fn spawn(
        &self,
        priority: Priority,
        cancel: Option<&Cancel>,
        job: impl FnOnce() + Send + 'static,
    ) {
        let mut state = self.lock();
        let task = (cancel.cloned(), Box::new(job) as Box<dyn FnOnce() + Send>);
        state.queues.push(task, priority, Instant::now());
        // A waiting worker takes it; otherwise one more, while there's room.
        if state.idle >= state.queues.len() {
            self.shared.ready.notify_one();
            return;
        }
        let room = state.workers < self.limit() + state.spare
            && (state.workers == 0 || budget::has_room());
        let (mut over, mut refused) = (None, false);
        // A retry no longer needed (or replaced), let go once the lock is (it locks the clock).
        let mut old_retry = None;
        if room && self.start(&mut over) {
            state.workers += 1;
            old_retry = state.retry.take();
        } else {
            refused = room && state.workers == 0;
            self.shared.ready.notify_one();
        }
        // Refused by the system with no thread alive: nobody would take the job; tried again
        // (each refusal, the retry's own too, asks for the next: never left without one).
        if refused {
            let retry = self.after(SPAWN_RETRY, Priority::Idle, || {});
            old_retry = state.retry.replace(retry);
        }
        drop(state);
        drop(old_retry);
        // Told once the lock is let go.
        if let Some(over) = over {
            guard::tell(Told::Over(over));
        }
        if refused {
            guard::tell(Told::NoThread { pool: self.shared.name });
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        self.shared.state.locked()
    }

    /// One more worker, counted in the process's budget (`over`: what to tell, if it went
    /// past it). A failed start (the system out of threads) leaves the job to the workers
    /// alive (none: tried again, see [`Self::spawn`]).
    fn start(&self, over: &mut Option<Budget>) -> bool {
        let shared = Arc::clone(&self.shared);
        let started = std::thread::Builder::new()
            .name(self.shared.name.into())
            .spawn(move || {
                work(&shared);
                budget::ended();
            })
            .is_ok();
        if started {
            *over = budget::started();
        }
        started
    }

    /// The guard's look at this pool (see [`guard`]): a job past its kind's threshold told
    /// once; every thread stuck while jobs wait, a spare thread lent (none stuck: given
    /// back). `true` while some job of it runs.
    fn guard(&self, now: Instant) -> bool {
        let mut state = self.lock();
        if state.running.is_empty() {
            state.spare = 0;
            self.shared.told_stuck.store(false, Ordering::Relaxed);
            return false;
        }
        let Some(threshold) = self.kind().stuck_after() else { return true };
        let ages = state.running.iter().map(|(_, since)| now.saturating_duration_since(*since));
        let stuck: Vec<Duration> = ages.filter(|age| *age > threshold).collect();
        if stuck.is_empty() {
            state.spare = 0;
            self.shared.told_stuck.store(false, Ordering::Relaxed);
            return true;
        }
        let blocked = stuck.len() >= state.workers && state.queues.len() > 0;
        let mut lent = false;
        let mut over = None;
        if blocked && state.spare < SPARE_MOST && self.start(&mut over) {
            state.spare += 1;
            state.workers += 1;
            lent = true;
        }
        let running_for = stuck.iter().copied().max().unwrap_or_default();
        drop(state);
        if let Some(over) = over {
            guard::tell(Told::Over(over));
        }
        if lent || !self.shared.told_stuck.swap(true, Ordering::Relaxed) {
            guard::tell(Told::Stuck { pool: self.shared.name, running_for, lent });
        }
        true
    }
}

fn work(shared: &Shared) {
    let lock = || shared.state.locked();
    let mut state = lock();
    state.next_worker += 1;
    let me = state.next_worker;
    loop {
        let now = Instant::now();
        let Some(queued) = state.queues.next(now) else {
            state.idle += 1;
            let (next, timeout) = shared
                .ready
                .wait_timeout_while(state, shared.idle, |s| s.queues.len() == 0 && !shared.let_go())
                .unwrap_or_else(PoisonError::into_inner);
            state = next;
            state.idle -= 1;
            // Idle for long, or let go by everyone: nothing more will come.
            if (timeout.timed_out() || shared.let_go()) && state.queues.len() == 0 {
                state.workers -= 1;
                return;
            }
            continue;
        };
        let (cancel, job) = queued.task;
        let waiting = state.queues.len();
        state.running.push((me, now));
        drop(state);
        crate::probe::level(shared.name, "waiting", waiting as u64);
        if cancel.is_some_and(|c| c.is_cancelled()) {
            // Let go here, never under the lock below: what it holds may be the pool's last
            // handle, whose drop takes the lock.
            drop(job);
            shared.done.dropped();
            crate::probe::count(shared.name, "dropped", 1);
        } else {
            guard::ensure();
            qos::follow(queued.priority);
            let (started, cpu) = (Instant::now(), crate::cpu::thread_time());
            {
                let _timed = crate::probe::time(shared.name, "job");
                // A job that panics doesn't take the worker with it.
                let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(job));
            }
            let took = started.elapsed();
            let used = cpu.zip(crate::cpu::thread_time()).map(|(a, b)| b.saturating_sub(a));
            shared.done.ran(took, used);
            crate::probe::count(shared.name, "jobs", 1);
            if queued.priority == Priority::Now
                && took > NOW_MOST
                && !shared.told_now.swap(true, Ordering::Relaxed)
            {
                guard::tell(Told::NowTooLong { pool: shared.name, took });
            }
        }
        state = lock();
        state.running.retain(|(worker, _)| *worker != me);
        // A spare thread no longer needed (the stuck ones ended): it goes.
        if state.workers > shared.limit.load(Ordering::Relaxed) + state.spare {
            state.workers -= 1;
            return;
        }
    }
}

/// Work to do later: waits on the process's clock ([`timers`], no thread held meanwhile),
/// then runs on the pool named `name` (its threads bear the name). Dropped before its time,
/// it's cancelled.
#[derive(Debug)]
pub struct Later {
    /// Dropped: the deadline is cancelled.
    _deadline: timers::Deadline,
    /// When the job runs.
    due: std::time::Instant,
}

impl Later {
    /// `job` after `delay`, on the pool named `name` (`Some` always: the clock's thread is
    /// made again at the next deadline if the system couldn't start it).
    pub fn run(
        name: &'static str,
        delay: Duration,
        job: impl FnOnce() + Send + 'static,
    ) -> Option<Self> {
        let due = timers::due_in(delay);
        Some(Self { _deadline: timers::after(delay, Work::on(name), job), due })
    }

    /// When the job runs.
    pub fn due(&self) -> std::time::Instant {
        self.due
    }

    /// `job` after `delay` in `slot`, unless the wait there already ends sooner (two reasons
    /// for the same work: the first one due does it).
    pub fn sooner(
        slot: &mut Option<Self>,
        (name, delay, job): (&'static str, Duration, impl FnOnce() + Send + 'static),
    ) {
        let due = timers::due_in(delay);
        if slot.as_ref().is_none_or(|waiting| waiting.due > due) {
            *slot = Self::run(name, delay, job);
        }
    }
}

#[cfg(test)]
#[path = "../tests/unit/work.rs"]
mod tests;
