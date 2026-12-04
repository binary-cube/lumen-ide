//! The pools' threads, counted for the whole process (plan 104d): how many are alive, the
//! most there were, how often there were more than [`Budget::limit`]. Only counted for now —
//! past the limit a pool starts no thread beyond its first (each pool keeps one, so nothing
//! waits for ever: [`has_room`]), its jobs waiting for the threads it has. Past the limit is
//! told ([`super::Told::Over`], at most once a [`TOLD_EVERY`], after the pool's lock is let
//! go).

use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

/// How often going past the limit is told at most.
pub const TOLD_EVERY: Duration = Duration::from_secs(60);

/// The pools' threads as counted now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Budget {
    /// The threads the pools are meant to stay under, together: twice the cores, between 8
    /// and 32 (the plan's proposal, to be decided from what's measured).
    pub limit: usize,
    /// The pools' threads alive now.
    pub alive: usize,
    /// The most there were at once.
    pub peak: usize,
    /// How many times a thread started past the limit.
    pub over: u64,
}

/// What the process's pools hold together.
struct Counted {
    alive: AtomicUsize,
    peak: AtomicUsize,
    over: AtomicU64,
    /// When going past the limit was last told, in ms since `since` (0: never).
    told_at: AtomicU64,
    since: OnceLock<Instant>,
}

// process-wide: the threads of every pool in the process, counted together.
static COUNTED: Counted = Counted {
    alive: AtomicUsize::new(0),
    peak: AtomicUsize::new(0),
    over: AtomicU64::new(0),
    told_at: AtomicU64::new(0),
    since: OnceLock::new(),
};

fn limit() -> usize {
    let cores = std::thread::available_parallelism().map_or(4, std::num::NonZero::get);
    (2 * cores).clamp(8, 32)
}

/// The pools' threads now.
pub fn budget() -> Budget {
    Budget {
        limit: limit(),
        alive: COUNTED.alive.load(Ordering::Relaxed),
        peak: COUNTED.peak.load(Ordering::Relaxed),
        over: COUNTED.over.load(Ordering::Relaxed),
    }
}

/// The pools may start one thread more (a pool's first is always allowed: see the caller).
pub(super) fn has_room() -> bool {
    COUNTED.alive.load(Ordering::Relaxed) < limit()
}

/// A pool's thread started: what to tell, if it went past the limit and it's time to say it
/// (told by the caller once its lock is let go: [`tell`]).
pub(super) fn started() -> Option<Budget> {
    let alive = COUNTED.alive.fetch_add(1, Ordering::Relaxed) + 1;
    COUNTED.peak.fetch_max(alive, Ordering::Relaxed);
    if alive <= limit() {
        return None;
    }
    COUNTED.over.fetch_add(1, Ordering::Relaxed);
    let since = *COUNTED.since.get_or_init(Instant::now);
    let now = u64::try_from(since.elapsed().as_millis()).unwrap_or(u64::MAX).max(1);
    let last = COUNTED.told_at.load(Ordering::Relaxed);
    let every = u64::try_from(TOLD_EVERY.as_millis()).unwrap_or(u64::MAX);
    let due = last == 0 || now.saturating_sub(last) >= every;
    (due && COUNTED
        .told_at
        .compare_exchange(last, now, Ordering::Relaxed, Ordering::Relaxed)
        .is_ok())
    .then(budget)
}

/// A pool's thread ended.
pub(super) fn ended() {
    COUNTED.alive.fetch_sub(1, Ordering::Relaxed);
}

#[cfg(test)]
#[path = "../../tests/unit/work/budget.rs"]
mod tests;
