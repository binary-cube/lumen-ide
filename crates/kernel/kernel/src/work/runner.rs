//! How work is started, as a port (plan 104h): the pools for the app ([`Pools`]), jobs and a
//! clock run by hand for the tests ([`Manual`]) — so a model's tests depend on neither
//! threads nor time.

use std::collections::VecDeque;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use super::{Deadline, Work, start};
use crate::sync::Locked;

/// A job given to a runner.
pub type Job = Box<dyn FnOnce() + Send>;

/// Runs work and tells the time.
pub trait Runner: Send + Sync {
    /// `job` run as `work` says (not at all if its cancel is cancelled before it starts).
    fn start(&self, work: Work, job: Job);

    /// `job` run as `work` says once `delay` has passed (a quiet before its work). The
    /// deadline returned cancels it when dropped; `None`: the runner keeps it itself (a
    /// test's clock, which runs it once moved past).
    fn after(&self, delay: Duration, work: Work, job: Job) -> Option<Deadline>;

    /// The time now.
    fn now(&self) -> Instant;
}

/// The process's pools ([`super::start`]) and clock.
#[derive(Debug, Clone, Copy, Default)]
pub struct Pools;

impl Runner for Pools {
    fn start(&self, work: Work, job: Job) {
        start(work, job);
    }

    fn after(&self, delay: Duration, work: Work, job: Job) -> Option<Deadline> {
        Some(super::after(delay, work, job))
    }

    fn now(&self) -> Instant {
        Instant::now()
    }
}

/// A pool of the caller's own (a project's: another's work never waits for it), as the
/// framework's runner, on the process's clock.
#[derive(Debug, Clone)]
pub struct OnPool {
    pub pool: super::Pool,
    /// The level its jobs run at.
    pub priority: super::Priority,
}

/// Pools of the caller's own, each its work's (a project's reads and its heavier blames:
/// another project's work never waits for them), as the framework's runner: a job goes to the
/// pool its work names, else to the first.
#[derive(Debug, Clone)]
pub struct OnPools {
    /// The pools, each with the name its work gives.
    pub pools: Vec<(&'static str, super::Pool)>,
    /// The level their jobs run at.
    pub priority: super::Priority,
}

impl OnPools {
    /// The pool `work` names, else the first (`None`: there's none).
    fn pool(&self, work: &Work) -> Option<&super::Pool> {
        let named = self.pools.iter().find(|(name, _)| *name == work.pool);
        named.or_else(|| self.pools.first()).map(|(_, pool)| pool)
    }
}

impl Runner for OnPools {
    fn start(&self, work: Work, job: Job) {
        if let Some(pool) = self.pool(&work) {
            pool.spawn(self.priority, work.cancel.as_ref(), job);
        }
    }

    fn after(&self, delay: Duration, work: Work, job: Job) -> Option<Deadline> {
        let pool = self.pool(&work)?;
        let cancel = work.cancel;
        Some(pool.after(delay, self.priority, move || {
            if !cancel.is_some_and(|c| c.is_cancelled()) {
                job();
            }
        }))
    }

    fn now(&self) -> Instant {
        Instant::now()
    }
}

impl Runner for OnPool {
    fn start(&self, work: Work, job: Job) {
        self.pool.spawn(self.priority, work.cancel.as_ref(), job);
    }

    fn after(&self, delay: Duration, work: Work, job: Job) -> Option<Deadline> {
        let cancel = work.cancel;
        Some(self.pool.after(delay, self.priority, move || {
            if !cancel.is_some_and(|c| c.is_cancelled()) {
                job();
            }
        }))
    }

    fn now(&self) -> Instant {
        Instant::now()
    }
}

/// Jobs run where they're started, and the process's clock (a wait not waited: run at once):
/// a test's model answers within the drain that asked, the next drain taking its answer.
#[derive(Debug, Clone, Copy, Default)]
pub struct AtOnce;

impl Runner for AtOnce {
    fn start(&self, _: Work, job: Job) {
        job();
    }

    fn after(&self, _: Duration, _: Work, job: Job) -> Option<Deadline> {
        job();
        None
    }

    fn now(&self) -> Instant {
        Instant::now()
    }
}

/// Jobs kept until the test runs them, and a clock it moves: a model's test decides when
/// work ends and what time it is.
#[derive(Default)]
pub struct Manual {
    state: Mutex<ManualState>,
}

#[derive(Default)]
struct ManualState {
    jobs: VecDeque<(Work, Job)>,
    /// Jobs waiting for the clock: when they're due, from when the clock was made.
    later: Vec<(Duration, Work, Job)>,
    /// How far the test moved the clock from when it was made.
    moved: Duration,
    started: Option<Instant>,
}

impl std::fmt::Debug for Manual {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Manual").field("waiting", &self.waiting()).finish_non_exhaustive()
    }
}

impl Manual {
    pub fn new() -> Self {
        Self::default()
    }

    /// Jobs waiting to be run (those waiting for the clock too).
    pub fn waiting(&self) -> usize {
        let state = self.state.locked();
        state.jobs.len() + state.later.len()
    }

    /// Runs the waiting jobs in order (and those they start), skipping the cancelled ones,
    /// the ones waiting for the clock once it's past them: how many ran.
    pub fn run_all(&self) -> usize {
        let mut ran = 0;
        loop {
            let next = {
                let mut state = self.state.locked();
                let moved = state.moved;
                // The soonest due first.
                let due = state.later.iter().enumerate().filter(|(_, (due, ..))| *due <= moved);
                if let Some((at, _)) = due.min_by_key(|(_, (due, ..))| *due) {
                    let (_, work, job) = state.later.remove(at);
                    state.jobs.push_back((work, job));
                }
                state.jobs.pop_front()
            };
            let Some((work, job)) = next else { return ran };
            if work.cancel.as_ref().is_some_and(super::Cancel::is_cancelled) {
                continue;
            }
            job();
            ran += 1;
        }
    }

    /// The clock moved on by `by`.
    pub fn advance(&self, by: Duration) {
        let mut state = self.state.locked();
        state.moved += by;
    }
}

impl Runner for Manual {
    fn start(&self, work: Work, job: Job) {
        self.state.locked().jobs.push_back((work, job));
    }

    fn after(&self, delay: Duration, work: Work, job: Job) -> Option<Deadline> {
        let mut state = self.state.locked();
        let due = state.moved + delay;
        state.later.push((due, work, job));
        None
    }

    fn now(&self) -> Instant {
        let mut state = self.state.locked();
        let started = *state.started.get_or_insert_with(Instant::now);
        started + state.moved
    }
}

#[cfg(test)]
#[path = "../../tests/unit/work/runner.rs"]
mod tests;
