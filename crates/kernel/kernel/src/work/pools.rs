//! The process's pools, listed: every [`Pool`] made (by [`Pool::new`] or [`super::run`]'s
//! names) is known here while it lives, with what it has done — for the Task Manager, a
//! profile and the checks of plan 104 (the threads' budget is decided from these numbers).
//! What a job costs is counted around it on its worker (a few atomics and the thread's CPU
//! clock, read twice), never in a loop of its own.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, Weak};
use std::time::Duration;

use super::{IDLE, Pool, Priority, Shared, default_limit};
use crate::sync::Locked;

/// What a pool's jobs did so far.
#[derive(Debug, Default)]
pub(super) struct Done {
    jobs: AtomicU64,
    dropped: AtomicU64,
    /// CPU time of its jobs, in nanoseconds.
    cpu: AtomicU64,
    /// The longest job's wall time, in nanoseconds.
    longest: AtomicU64,
}

impl Done {
    /// A job ran, taking `wall` and `cpu` (where the system tells it).
    pub(super) fn ran(&self, wall: Duration, cpu: Option<Duration>) {
        self.jobs.fetch_add(1, Ordering::Relaxed);
        if let Some(cpu) = cpu {
            self.cpu.fetch_add(nanos(cpu), Ordering::Relaxed);
        }
        self.longest.fetch_max(nanos(wall), Ordering::Relaxed);
    }

    /// A job cancelled before it started: not run.
    pub(super) fn dropped(&self) {
        self.dropped.fetch_add(1, Ordering::Relaxed);
    }
}

fn nanos(d: Duration) -> u64 {
    u64::try_from(d.as_nanos()).unwrap_or(u64::MAX)
}

/// What a pool's jobs are, declared once by its name ([`kind`]): what they get by default,
/// and when one is stuck.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Short work the user waits for (a search, a diff, a small read): at
    /// [`Priority::Soon`], stuck past [`Kind::OPERATIONAL_STUCK`].
    Operational,
    /// Work that may take minutes (indexing, a download, a query, a transfer): at
    /// [`Priority::Normal`] (the user may wait for it: a job nobody waits for says
    /// `Background` itself), never called stuck (its cancel is how it's stopped).
    Long,
}

impl Kind {
    /// When a short job is taken as stuck.
    pub const OPERATIONAL_STUCK: Duration = Duration::from_secs(30);

    /// The level its jobs run at when the module doesn't say.
    pub fn default_priority(self) -> Priority {
        match self {
            Self::Operational => Priority::Soon,
            Self::Long => Priority::Normal,
        }
    }

    /// How long one of its jobs runs before it's taken as stuck (`None`: never).
    pub fn stuck_after(self) -> Option<Duration> {
        match self {
            Self::Operational => Some(Self::OPERATIONAL_STUCK),
            Self::Long => None,
        }
    }

    pub(super) fn from_u8(value: u8) -> Self {
        if value == Self::Long as u8 { Self::Long } else { Self::Operational }
    }
}

/// A pool as it is now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PoolStats {
    /// Its name (its threads bear it).
    pub name: &'static str,
    /// The threads it may have.
    pub limit: usize,
    /// Its threads alive now.
    pub workers: usize,
    /// What its jobs are.
    pub kind: Kind,
    /// Jobs waiting, by level (the most urgent first).
    pub waiting: [usize; 5],
    /// Jobs running now, and the longest of them so far (wall time).
    pub running: usize,
    pub running_for: Duration,
    /// Spare threads lent while it's blocked.
    pub spare: usize,
    /// Jobs run so far.
    pub jobs: u64,
    /// Jobs cancelled before they started (never run).
    pub dropped: u64,
    /// The CPU time its jobs used.
    pub cpu: Duration,
    /// Its longest job (wall time).
    pub longest: Duration,
}

/// Every pool alive, the named ones [`super::run`] keeps, and the limits declared by name.
#[derive(Default)]
struct Registry {
    /// The pools made, while they live (one dropped leaves; its entry is swept at the next).
    all: Vec<Weak<Shared>>,
    /// The named pools [`super::run`] made, kept for the process.
    named: Vec<(&'static str, Pool)>,
    /// The threads a name's pool may have, declared once ([`limit`]).
    limits: Vec<(&'static str, usize)>,
    /// What a name's pool's jobs are, declared once ([`kind`]).
    kinds: Vec<(&'static str, Kind)>,
}

// process-wide: the process's pools (every window's, every project's work).
static REGISTRY: Mutex<Registry> = Mutex::new(Registry {
    all: Vec::new(),
    named: Vec::new(),
    limits: Vec::new(),
    kinds: Vec::new(),
});

/// The pool named `name` may have at most `threads` (at least 1): most names do one job a
/// click and need no more than one or two, not [`default_limit`]. Declared once (a
/// module's registration); a pool of that name already made takes it at once.
pub fn limit(name: &'static str, threads: usize) {
    let threads = threads.max(1);
    let mut registry = REGISTRY.locked();
    match registry.limits.iter_mut().find(|(n, _)| *n == name) {
        Some((_, limit)) => *limit = threads,
        None => registry.limits.push((name, threads)),
    }
    if let Some((_, pool)) = registry.named.iter().find(|(n, _)| *n == name) {
        pool.shared.limit.store(threads, Ordering::Relaxed);
    }
}

/// The pool named `name` runs `kind` of work: its jobs' default level, when one is stuck.
/// Declared once (a module's registration); a pool of that name already made takes it at once.
pub fn kind(name: &'static str, kind: Kind) {
    let mut registry = REGISTRY.locked();
    match registry.kinds.iter_mut().find(|(n, _)| *n == name) {
        Some((_, k)) => *k = kind,
        None => registry.kinds.push((name, kind)),
    }
    if let Some((_, pool)) = registry.named.iter().find(|(n, _)| *n == name) {
        pool.set_kind(kind);
    }
}

/// The pools alive now (the guard's looks).
pub(super) fn alive() -> Vec<Pool> {
    let all = REGISTRY.locked().all.iter().filter_map(Weak::upgrade).collect::<Vec<_>>();
    all.into_iter().map(|shared| Pool { shared }).collect()
}

/// `shared` known among the pools from now on.
pub(super) fn register(shared: &Arc<Shared>) {
    let mut registry = REGISTRY.locked();
    registry.all.retain(|p| p.strong_count() > 0);
    registry.all.push(Arc::downgrade(shared));
}

/// The shared pool named `name`, made at its first use.
pub(super) fn named(name: &'static str) -> Pool {
    if let Some((_, pool)) = REGISTRY.locked().named.iter().find(|(n, _)| *n == name) {
        return pool.clone();
    }
    // Made outside the lock (it registers itself); one made meanwhile by another thread wins.
    let (threads, declared) = {
        let registry = REGISTRY.locked();
        let threads = registry.limits.iter().find(|(n, _)| *n == name).map(|(_, t)| *t);
        (threads, registry.kinds.iter().find(|(n, _)| *n == name).map(|(_, k)| *k))
    };
    let made = Pool::new(name, threads.unwrap_or_else(default_limit), IDLE);
    if let Some(kind) = declared {
        made.set_kind(kind);
    }
    let mut registry = REGISTRY.locked();
    if let Some((_, pool)) = registry.named.iter().find(|(n, _)| *n == name) {
        return pool.clone();
    }
    registry.named.push((name, made.clone()));
    made
}

/// The pools alive now, by name (read from memory: their counters and queues).
pub fn pools() -> Vec<PoolStats> {
    let alive: Vec<Arc<Shared>> = REGISTRY.locked().all.iter().filter_map(Weak::upgrade).collect();
    let mut listed: Vec<PoolStats> = alive
        .iter()
        .map(|shared| {
            let now = std::time::Instant::now();
            let state = shared.state.locked();
            let (workers, waiting, running, spare) =
                (state.workers, state.queues.by_level(), state.running.len(), state.spare);
            let running_for = state
                .running
                .iter()
                .map(|(_, since)| now.saturating_duration_since(*since))
                .max()
                .unwrap_or_default();
            drop(state);
            let done = &shared.done;
            PoolStats {
                name: shared.name,
                limit: shared.limit.load(Ordering::Relaxed),
                kind: Kind::from_u8(shared.kind.load(Ordering::Relaxed)),
                workers,
                waiting,
                running,
                running_for,
                spare,
                jobs: done.jobs.load(Ordering::Relaxed),
                dropped: done.dropped.load(Ordering::Relaxed),
                cpu: Duration::from_nanos(done.cpu.load(Ordering::Relaxed)),
                longest: Duration::from_nanos(done.longest.load(Ordering::Relaxed)),
            }
        })
        .collect();
    listed.sort_by(|a, b| a.name.cmp(b.name));
    listed
}

#[cfg(test)]
#[path = "../../tests/unit/work/pools.rs"]
mod tests;
