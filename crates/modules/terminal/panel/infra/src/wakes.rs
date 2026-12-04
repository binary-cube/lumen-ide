//! How often a session's output wakes the UI: at most once per [`INTERVAL`] (about a
//! 120 Hz frame). Each wake runs the whole app's poll pass, and a program streaming output
//! (a build's log, `yes`, a hidden tab's `tail -f`) would otherwise wake it as fast as the
//! poll takes the screen's change, with no limit.
//!
//! The first output after a quiet interval wakes at once (a typed key's echo isn't
//! delayed); output within the interval of the last wake is told by a single wake at the
//! interval's end, on the process's clock (`kernel::work::after`; gone with the session):
//! the last output is always shown.

use kernel::sync::Locked;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// The shortest time between two wakes of one session.
pub(crate) const INTERVAL: Duration = Duration::from_millis(8);

/// What a wake asked comes to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Wake {
    /// Quiet long enough: woken now.
    Now,
    /// Too soon: woken once at that time.
    At(Instant),
    /// A later wake is already on its way: it tells this one too.
    Coming,
}

/// When the wakes asked go (pure: the time given).
#[derive(Debug, Default)]
pub(crate) struct Pace {
    last: Option<Instant>,
    coming: bool,
}

impl Pace {
    /// A wake asked at `now`.
    pub(crate) fn ask(&mut self, now: Instant) -> Wake {
        if self.coming {
            return Wake::Coming;
        }
        match self.last.map(|at| at + INTERVAL) {
            Some(next) if now < next => {
                self.coming = true;
                Wake::At(next)
            }
            _ => {
                self.last = Some(now);
                Wake::Now
            }
        }
    }

    /// The wake put off went, at `now`.
    pub(crate) fn fired(&mut self, now: Instant) {
        self.coming = false;
        self.last = Some(now);
    }
}

/// A session's wakes of the UI, paced.
pub(crate) struct Wakes {
    waker: kernel::Wake,
    // shared with workers: the pace, read and written by the session's reader and by the
    // clock's put-off wake (only under the lock; the wake after it's let go).
    pace: Arc<Mutex<Pace>>,
    /// The wake put off, on the process's clock (dropped with the session: it doesn't go).
    coming: Mutex<Option<kernel::work::Deadline>>,
}

impl Wakes {
    pub(crate) fn new(waker: kernel::Wake) -> Self {
        Self { waker, pace: Arc::default(), coming: Mutex::default() }
    }

    /// Wakes the UI now, or once at the interval's end. The pace is only read and written
    /// under its lock: the wake happens after it's let go.
    pub(crate) fn wake(&self) {
        let now = Instant::now();
        let wake = self.pace.locked().ask(now);
        match wake {
            Wake::Now => (self.waker)(),
            Wake::At(at) => {
                let (pace, waker) = (Arc::clone(&self.pace), self.waker.clone());
                // The UI is waiting for what the program wrote: the most urgent level.
                let work = kernel::work::Work::on(POOL).priority(kernel::work::Priority::Now);
                let deadline =
                    kernel::work::after(at.saturating_duration_since(now), work, move || {
                        pace.locked().fired(Instant::now());
                        waker();
                    });
                *self.coming.locked() = Some(deadline);
            }
            Wake::Coming => {}
        }
    }
}

/// The pool a put-off wake runs on (a moment's work: the window woken).
const POOL: &str = "pty-wake";

#[cfg(test)]
// own thread: the tests stand in for servers, pipes and peers on threads of their own.
#[allow(clippy::disallowed_methods)]
#[path = "../tests/unit/wakes.rs"]
mod tests;
