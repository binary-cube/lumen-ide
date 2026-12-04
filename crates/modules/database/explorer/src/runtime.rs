//! Where the module's work runs and what time it is: the project's pool `db` and the
//! system's clock in the app; by hand in the tests (each job run when the test says, the time set by
//! it), so what they check never depends on threads or timing.

use std::sync::Arc;
use std::time::Instant;

/// A job for the pool.
pub type Job = Box<dyn FnOnce() + Send>;

/// How jobs are run and the time read (cloning is cheap).
#[derive(Clone)]
pub struct Runtime {
    spawn: Arc<dyn Fn(Job) + Send + Sync>,
    now: Arc<dyn Fn() -> Instant + Send + Sync>,
    /// Where a delayed job waits (the project's pool's clock), the app's only.
    later: Option<kernel::work::Pool>,
}

impl std::fmt::Debug for Runtime {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Runtime").finish_non_exhaustive()
    }
}

impl Runtime {
    /// The app's: jobs on a pool `db` of its own (threads made as work comes, gone when
    /// idle), the system's clock. One a project (each project's sources make theirs): a
    /// server that doesn't answer in another project never queues this one's work.
    pub fn pool() -> Self {
        use kernel::work::{IDLE, Pool, Priority, default_limit};
        let pool = Pool::new("db", default_limit(), IDLE);
        let later = pool.clone();
        let mut runtime = Self::new(move |job| pool.spawn(Priority::Soon, None, job), Instant::now);
        runtime.later = Some(later);
        runtime
    }

    pub fn new(
        spawn: impl Fn(Job) + Send + Sync + 'static,
        now: impl Fn() -> Instant + Send + Sync + 'static,
    ) -> Self {
        Self { spawn: Arc::new(spawn), now: Arc::new(now), later: None }
    }

    pub fn spawn(&self, job: impl FnOnce() + Send + 'static) {
        (self.spawn)(Box::new(job));
    }

    pub fn now(&self) -> Instant {
        (self.now)()
    }
}

/// The runtime as the state's framework's port (plan 104y): a model of the module started on
/// it ([`reactive::Store::run_by`]) runs its work where the module's does — the project's pool
/// in the app, by hand in the tests — and reads the same time. A job whose cancel is cancelled
/// before it begins doesn't run. A delayed job waits on the process's clock, then goes to
/// the pool; a runtime made by hand (the tests') has no clock of its own: the job is queued
/// at once, the test deciding when it runs.
impl kernel::work::Runner for Runtime {
    fn start(&self, work: kernel::work::Work, job: kernel::work::Job) {
        let cancel = work.cancel;
        self.spawn(move || {
            if !cancel.is_some_and(|c| c.is_cancelled()) {
                job();
            }
        });
    }

    fn after(
        &self,
        delay: std::time::Duration,
        work: kernel::work::Work,
        job: kernel::work::Job,
    ) -> Option<kernel::work::Deadline> {
        let Some(clock) = &self.later else {
            kernel::work::Runner::start(self, work, job);
            return None;
        };
        let runtime = self.clone();
        Some(clock.after(delay, kernel::work::Priority::Background, move || {
            kernel::work::Runner::start(&runtime, work, job);
        }))
    }

    fn now(&self) -> Instant {
        Runtime::now(self)
    }
}

#[cfg(test)]
#[path = "../tests/unit/runtime.rs"]
mod tests;
