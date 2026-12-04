//! One clock for the whole process (plan 104e): work to do after a delay, or every period,
//! waits here instead of on a thread of its own. A single thread, `timers`, keeps the
//! deadlines ordered and sleeps until the first; when it comes, the job is given to its pool
//! ([`Work`]), never run on `timers` itself — so a slow job never delays another's deadline.
//! The thread lives only while there are deadlines. A deadline's [`Deadline`] dropped before
//! its time cancels it.

use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::{Duration, Instant};

use super::{Pool, Priority, Work, start};
use crate::sync::Locked;

/// What runs when a deadline comes.
enum Job {
    Once(Box<dyn FnOnce() + Send>),
    /// Again every period (from when it was last given to its pool).
    Every(Arc<dyn Fn() + Send + Sync>, Duration),
}

/// Where a deadline's job goes when it comes.
#[derive(Clone)]
enum Target {
    /// A named pool, as its work says.
    Named(Work),
    /// A pool of the caller's own (a project's), at a priority.
    Pool(Pool, Priority),
}

impl Target {
    fn start(self, job: Box<dyn FnOnce() + Send>) {
        match self {
            Self::Named(work) => start(work, job),
            Self::Pool(pool, priority) => pool.spawn(priority, None, job),
        }
    }
}

/// A deadline waiting: where its job goes, and its job.
struct Waiting {
    work: Target,
    job: Job,
}

#[derive(Default)]
struct State {
    /// The deadlines, the soonest first (with their ids; one whose id is no longer in
    /// `waiting` was cancelled and is skipped).
    order: BinaryHeap<Reverse<(Instant, u64)>>,
    waiting: HashMap<u64, Waiting>,
    next_id: u64,
    /// The `timers` thread is alive.
    running: bool,
}

struct Clock {
    state: Mutex<State>,
    changed: Condvar,
}

// process-wide: one clock for every deadline in the process (one thread instead of one each).
static CLOCK: std::sync::LazyLock<Clock> = std::sync::LazyLock::new(|| Clock {
    state: Mutex::new(State::default()),
    changed: Condvar::new(),
});

/// A deadline waiting on the clock: dropped before it comes, it's cancelled (a repeating one
/// stops).
#[derive(Debug)]
pub struct Deadline {
    id: u64,
}

impl Drop for Deadline {
    fn drop(&mut self) {
        let removed = CLOCK.state.locked().waiting.remove(&self.id);
        if removed.is_some() {
            // The clock looks again (with nothing left, its thread ends).
            CLOCK.changed.notify_one();
        }
        // Its job let go with the lock let go: what it holds (a deadline, a pool) may lock
        // the clock as it's dropped.
        drop(removed);
    }
}

/// The farthest a deadline is put (a delay past it waits this long: never an overflow).
const FARTHEST: Duration = Duration::from_secs(100 * 365 * 24 * 3600);

/// When a deadline `delay` from now is due (a delay too far for the clock: [`FARTHEST`]).
pub(super) fn due_in(delay: Duration) -> Instant {
    let now = Instant::now();
    now.checked_add(delay.min(FARTHEST))
        .or_else(|| now.checked_add(Duration::from_secs(3600)))
        .unwrap_or(now)
}

/// `job` given to `work`'s pool after `delay`.
#[must_use = "dropping the deadline cancels it"]
pub fn after(delay: Duration, work: Work, job: impl FnOnce() + Send + 'static) -> Deadline {
    schedule(due_in(delay), Waiting { work: Target::Named(work), job: Job::Once(Box::new(job)) })
}

impl Pool {
    /// `job` given to this pool at `priority` after `delay` (a quiet before its work: no
    /// thread of the pool held meanwhile).
    #[must_use = "dropping the deadline cancels it"]
    pub fn after(
        &self,
        delay: Duration,
        priority: Priority,
        job: impl FnOnce() + Send + 'static,
    ) -> Deadline {
        let work = Target::Pool(self.clone(), priority);
        schedule(due_in(delay), Waiting { work, job: Job::Once(Box::new(job)) })
    }
}

/// `job` given to `work`'s pool every `period` (the first after one period), until the
/// deadline is dropped.
#[must_use = "dropping the deadline stops it"]
pub fn every(period: Duration, work: Work, job: impl Fn() + Send + Sync + 'static) -> Deadline {
    let period = period.max(Duration::from_millis(1));
    let work = Target::Named(work);
    schedule(due_in(period), Waiting { work, job: Job::Every(Arc::new(job), period) })
}

fn schedule(due: Instant, waiting: Waiting) -> Deadline {
    let mut state = CLOCK.state.locked();
    let id = state.next_id;
    state.next_id = state.next_id.wrapping_add(1);
    state.waiting.insert(id, waiting);
    state.order.push(Reverse((due, id)));
    if state.running {
        CLOCK.changed.notify_one();
    } else {
        state.running = run_clock();
    }
    Deadline { id }
}

/// The `timers` thread started (`false`: the system out of threads; the next deadline tries
/// again).
fn run_clock() -> bool {
    std::thread::Builder::new().name("timers".into()).spawn(tick).is_ok()
}

/// The clock's thread: gives each job to its pool when its deadline comes; ends when there's
/// none left.
fn tick() {
    let mut state = CLOCK.state.locked();
    loop {
        let Some(&Reverse((due, id))) = state.order.peek() else {
            state.running = false;
            return;
        };
        if !state.waiting.contains_key(&id) {
            state.order.pop();
            continue;
        }
        let now = Instant::now();
        if due > now {
            state = CLOCK
                .changed
                .wait_timeout(state, due - now)
                .unwrap_or_else(PoisonError::into_inner)
                .0;
            continue;
        }
        state.order.pop();
        let Some(Waiting { work, job }) = state.waiting.remove(&id) else { continue };
        let given = match job {
            Job::Once(job) => (work, job),
            Job::Every(job, period) => {
                let again = Arc::clone(&job);
                state
                    .waiting
                    .insert(id, Waiting { work: work.clone(), job: Job::Every(job, period) });
                let next = now.checked_add(period).unwrap_or_else(|| due_in(period));
                state.order.push(Reverse((next, id)));
                (work, Box::new(move || again()) as Box<dyn FnOnce() + Send>)
            }
        };
        // Given to its pool with the clock's lock let go.
        drop(state);
        given.0.start(given.1);
        state = CLOCK.state.locked();
    }
}

/// The clock's thread is alive (for the tests: it ends with no deadline left).
#[cfg(test)]
pub(super) fn running() -> bool {
    CLOCK.state.locked().running
}

#[cfg(test)]
#[path = "../../tests/unit/work/timers.rs"]
mod tests;
