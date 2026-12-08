//! The writes left when the last view lets a project's notes go: the model goes with it,
//! so nobody would start them. They're written on a worker, in their order, after the write
//! that was running (it runs to its end on its own): a change the user made is never lost
//! because its tab closed.

use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use kernel::sync::Locked;
use kernel::work::Work;
use notes_domain::NotesStore;

use super::notes::{Job, POOL, write_job};

/// The longest the writes left wait for the one running (a disk that stopped answering):
/// past it they're written anyway rather than never.
const RUNNING_WAIT: Duration = Duration::from_secs(60);

/// Whether a write has ended: a signal its successors wait at.
#[derive(Debug, Default)]
pub(super) struct Turn {
    ended: Mutex<bool>,
    told: Condvar,
}

impl Turn {
    /// Back once the write has ended (or after `up_to`).
    fn wait(&self, up_to: Duration) {
        let ended = self.ended.locked();
        let _ = self.told.wait_timeout_while(ended, up_to, |ended| !*ended);
    }
}

/// Held by a write's job: dropped when it ends, run or not (a job let go unrun ends too),
/// saying so to whoever waits.
#[derive(Debug)]
pub(super) struct Running(Arc<Turn>);

impl Running {
    /// A write's signal, and what waits at it.
    pub(super) fn new() -> (Self, Arc<Turn>) {
        let turn = Arc::new(Turn::default());
        (Self(Arc::clone(&turn)), turn)
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        *self.0.ended.locked() = true;
        self.0.told.notify_all();
    }
}

/// The writes a model still had to start when it was let go.
pub struct Leftover {
    pub(super) store: Arc<dyn NotesStore>,
    pub(super) jobs: Vec<Job>,
    /// The write running then: the others wait for it.
    pub(super) after: Option<Arc<Turn>>,
}

impl std::fmt::Debug for Leftover {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Leftover").field("jobs", &self.jobs.len()).finish_non_exhaustive()
    }
}

impl Leftover {
    /// Written on a worker, in order, once the running write has ended. What they'd tell
    /// has nobody to read it: a failure is logged by the write itself.
    pub fn finish(self) {
        let Self { store, jobs, after } = self;
        kernel::work::start(Work::on(POOL), move || {
            if let Some(turn) = after {
                turn.wait(RUNNING_WAIT);
            }
            for job in jobs {
                let _ = write_job(store.as_ref(), job);
            }
        });
    }
}
