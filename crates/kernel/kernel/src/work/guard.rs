//! The pools' guard (asked 2026-12-01: a pool never blocked for good). A pool can't run out of
//! threads (a job more waits in its queue), but it can be held: every thread stuck in a job
//! that doesn't end (a network call without a timeout, a program that doesn't answer), the
//! jobs behind it waiting for ever. So:
//!
//! - every few seconds, on the process's clock ([`GUARD_EVERY`]) and only while some job runs,
//!   each pool's running jobs are looked at: one past its pool's threshold (its kind's:
//!   [`super::Kind::stuck_after`]) is told once;
//! - a pool whose every thread is past it while jobs wait is lent a spare thread (in the
//!   budget, at most [`SPARE_MOST`]), given back once none is stuck: the rest goes on. A stuck
//!   thread can't be stopped by force (a thread is never killed safely): only its cancel, if
//!   its job looks at it.
//!
//! What's told reaches whoever set [`when_told`] (the app writes it in the log): the kernel
//! keeps no log of its own. A pool's telling is once per episode, never per look.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use super::{Budget, Deadline, Priority, Work};
use crate::sync::Locked;

/// How often the running jobs are looked at.
pub const GUARD_EVERY: Duration = Duration::from_secs(5);

/// The spare threads a blocked pool may be lent at most.
pub const SPARE_MOST: usize = 2;

/// A job at [`Priority::Now`] taking longer than this is told (once per pool): `Now` is for
/// what the user waits for on screen, and a module asking it for everything shows.
pub const NOW_MOST: Duration = Duration::from_millis(300);

/// The pool the guard's looks run on.
const GUARD_POOL: &str = "work-guard";

/// What the pools tell whoever listens.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Told {
    /// The pools' threads went past their budget.
    Over(Budget),
    /// A job of `pool` runs past its threshold (for `running_for`); `lent`: a spare thread
    /// lent, its every thread being stuck while jobs wait.
    Stuck { pool: &'static str, running_for: Duration, lent: bool },
    /// A job of `pool` asked at [`Priority::Now`] took `took`.
    NowTooLong { pool: &'static str, took: Duration },
    /// The system refused `pool` a thread while it had none: tried again in a moment.
    NoThread { pool: &'static str },
}

// process-wide: who the pools of the process tell (the app, once).
static LISTENER: OnceLock<fn(Told)> = OnceLock::new();

/// `listen` is told what the pools tell (set once, by the app; the first one set stays).
pub fn when_told(listen: fn(Told)) {
    let _ = LISTENER.set(listen);
}

/// `told` passed on (never under a pool's lock).
pub(super) fn tell(told: Told) {
    if let Some(listen) = LISTENER.get() {
        listen(told);
    }
}

/// The guard's looks while jobs run (dropped once none runs: no deadline left idle).
struct Guarding {
    on: AtomicBool,
    looks: Mutex<Option<Deadline>>,
}

// process-wide: the one guard of the process's pools.
static GUARDING: Guarding = Guarding { on: AtomicBool::new(false), looks: Mutex::new(None) };

/// The looks started if they aren't (a job starts): one atomic load when they are.
pub(super) fn ensure() {
    if GUARDING.on.load(Ordering::Acquire) {
        return;
    }
    let mut looks = GUARDING.looks.locked();
    if looks.is_none() {
        let work = Work::on(GUARD_POOL).priority(Priority::Background);
        *looks = Some(super::every(GUARD_EVERY, work, || look(Instant::now())));
        GUARDING.on.store(true, Ordering::Release);
    }
}

/// The pools a look is about: those whose jobs can be stuck (a long-running pool's never
/// are: its jobs don't keep the looks going), but the guard's own (its look runs there:
/// counted, it would keep the looks on for ever).
fn guarded() -> Vec<super::Pool> {
    let mut pools = super::pools::alive();
    pools.retain(|p| p.name() != GUARD_POOL && p.kind().stuck_after().is_some());
    pools
}

/// One look at every pool's running jobs; none running anywhere, the looks stop.
pub(super) fn look(now: Instant) {
    let mut any = false;
    for pool in guarded() {
        any |= pool.guard(now);
    }
    if any {
        return;
    }
    let mut looks = GUARDING.looks.locked();
    GUARDING.on.store(false, Ordering::Release);
    // A job started meanwhile saw the looks on: they stay (else they stop).
    if guarded().iter().any(super::Pool::running) {
        GUARDING.on.store(true, Ordering::Release);
        return;
    }
    *looks = None;
}

#[cfg(test)]
#[path = "../../tests/unit/work/guard.rs"]
mod tests;
