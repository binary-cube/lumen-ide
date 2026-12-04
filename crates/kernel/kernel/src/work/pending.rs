//! A result made on a worker (never on the UI thread): started, then taken by a poll once it's
//! ready. The app is woken when it is, by the waker of whoever waits (a view's paint gives it;
//! a result ready before it's known is taken at the next poll). A new start replaces the one
//! waited for: the last one wins — the older job is cancelled if it hasn't begun, and its
//! result, if it comes, is dropped. A job that panics ends the wait with nothing.

use super::{Cancel, Pool, Priority, pool};
use crate::{Wake, WakeSlot};
use std::sync::mpsc::{Receiver, RecvTimeoutError, TryRecvError};
use std::time::Duration;

/// Wakes whoever waits as it's dropped (a job's end, whatever it is).
struct WakeOnEnd(WakeSlot);

impl Drop for WakeOnEnd {
    fn drop(&mut self) {
        self.0.wake();
    }
}

/// Where and how a job is started.
struct Launch {
    pool: Pool,
    priority: Priority,
    /// Its owner's cancel (a project closed), beside the one a newer start uses.
    theirs: Option<Cancel>,
    /// A newer start or the drop cancels it if it hasn't begun.
    cancellable: bool,
}

/// One result being made (or none).
pub struct Pending<T> {
    /// The job waited for: its result's channel and its cancellation.
    waiting: Option<(Receiver<T>, Cancel)>,
    /// Who to wake when a result is ready: shared with the jobs, so a waker known after a
    /// start still wakes for it.
    wake: WakeSlot,
}

impl<T> Default for Pending<T> {
    fn default() -> Self {
        Self { waiting: None, wake: WakeSlot::default() }
    }
}

impl<T> std::fmt::Debug for Pending<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Pending").field("busy", &self.is_busy()).finish_non_exhaustive()
    }
}

impl<T> Pending<T> {
    /// A job is going (its result not taken yet).
    pub fn is_busy(&self) -> bool {
        self.waiting.is_some()
    }
}

impl<T> Drop for Pending<T> {
    /// Nobody waits any more: a job that hasn't begun doesn't run.
    fn drop(&mut self) {
        if let Some((_, cancel)) = &self.waiting {
            cancel.cancel();
        }
    }
}

impl<T: Send + 'static> Pending<T> {
    /// How the app is woken when a result is ready (the latest one given: a view moved to
    /// another window wakes that one).
    pub fn set_waker(&self, waker: &Option<Wake>) {
        self.wake.set(waker.as_ref());
    }

    /// `job` run on the worker pool named `pool_name`, replacing the one waited for.
    pub fn start(&mut self, pool_name: &'static str, job: impl FnOnce() -> T + Send + 'static) {
        self.start_work(super::Work::on(pool_name), job);
    }

    /// `job` that must run even if nobody waits for its result any more (a write: a commit,
    /// a file marked resolved, a setting saved) on the pool named `pool_name`, replacing the
    /// one waited for: dropped or replaced, only its result is let go — the job itself is
    /// never cancelled.
    pub fn start_kept(
        &mut self,
        pool_name: &'static str,
        job: impl FnOnce() -> T + Send + 'static,
    ) {
        self.launch_work(super::Work::on(pool_name), job, false);
    }

    /// `job` run as `work` says (its pool, its priority; its cancel too, beside the one a
    /// newer start uses), replacing the one waited for.
    pub fn start_work(&mut self, work: super::Work, job: impl FnOnce() -> T + Send + 'static) {
        self.launch_work(work, job, true);
    }

    /// `job` run on `pool` (one of the module's own, with its own limit) at `priority`,
    /// replacing the one waited for.
    pub fn start_on(
        &mut self,
        (pool, priority): (&Pool, Priority),
        job: impl FnOnce() -> T + Send + 'static,
    ) {
        self.launch(Launch { pool: pool.clone(), priority, theirs: None, cancellable: true }, job);
    }

    /// `job` started as `work` says (see [`Self::launch`]).
    fn launch_work(
        &mut self,
        work: super::Work,
        job: impl FnOnce() -> T + Send + 'static,
        cancellable: bool,
    ) {
        let pool = pool(work.pool);
        let priority = work.priority.unwrap_or_else(|| pool.kind().default_priority());
        self.launch(Launch { pool, priority, theirs: work.cancel, cancellable }, job);
    }

    /// `job` started on `how.pool`; `how.cancellable`: a newer start or the drop cancels it if
    /// it hasn't begun.
    fn launch(&mut self, how: Launch, job: impl FnOnce() -> T + Send + 'static) {
        let Launch { pool, priority, theirs, cancellable } = how;
        if let Some((_, older)) = self.waiting.take() {
            older.cancel();
        }
        let (tx, rx) = std::sync::mpsc::channel();
        let cancel = Cancel::new();
        let wake = self.wake.clone();
        let mine = cancel.clone();
        let cancelled_by = cancellable.then_some(&cancel);
        pool.spawn(priority, cancelled_by, move || {
            // Whoever waits is woken however the job ends (with a result, or without one: it
            // panicked, it was cancelled), once the channel is let go: its poll sees it.
            let _woken = WakeOnEnd(wake);
            let tx = tx;
            // Cancelled by its owner too (a project closed): not run.
            if theirs.is_some_and(|c| c.is_cancelled()) || (cancellable && mine.is_cancelled()) {
                return;
            }
            // Sent to nobody when a newer start replaced it: dropped with the channel.
            let _ = tx.send(job());
        });
        self.waiting = Some((rx, cancel));
    }

    /// How the wait ended, once it did: `Some(Some(result))`, or `Some(None)` for a job gone
    /// without one (it panicked); `None` while it's waited for, or nothing was started.
    pub fn finished(&mut self) -> Option<Option<T>> {
        let (rx, _) = self.waiting.as_ref()?;
        match rx.try_recv() {
            Ok(value) => {
                self.waiting = None;
                Some(Some(value))
            }
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => {
                self.waiting = None;
                Some(None)
            }
        }
    }

    /// The wait ended as [`Pending::finished`] says, waiting at most `at_most` for it (a view
    /// closing lets its write end first: never a quit cutting it short); `None` if it didn't
    /// end in time, or nothing was started. It blocks: only where the view goes anyway.
    pub fn wait(&mut self, at_most: Duration) -> Option<Option<T>> {
        let (rx, _) = self.waiting.as_ref()?;
        match rx.recv_timeout(at_most) {
            Ok(value) => {
                self.waiting = None;
                Some(Some(value))
            }
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => {
                self.waiting = None;
                Some(None)
            }
        }
    }

    /// The result, once it's ready (once). A job gone without one (it panicked) ends the wait.
    pub fn take(&mut self) -> Option<T> {
        let (rx, _) = self.waiting.as_ref()?;
        match rx.try_recv() {
            Ok(value) => {
                self.waiting = None;
                Some(value)
            }
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => {
                self.waiting = None;
                None
            }
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/work/pending.rs"]
mod tests;
