//! The app's clock ([`now`]): what measures time for the interface and its pauses (a hint's
//! delay, a transition, a debounce) reads it, never `Instant::now()` itself — so a test can
//! stop it and move it on ([`TestClock`]) instead of sleeping through a pause, and check the
//! moment just before and just after.
//!
//! In the app it *is* the system's clock: [`now`] is `Instant::now()`, inlined, at no cost.
//! The test clock exists only with the `test-clock` feature, which tests ask for through their
//! dev-dependencies (the resolver never lets it into a program's build). It's the test's
//! thread's: a worker keeps the real time (what it waits for is real: a disk, a process).
//!
//! What must stay real (a measurement: a probe, a profile, a log's duration) reads
//! `Instant::now()` and says so (`// real time:`; `cargo xtask check-deps`).

use std::time::Instant;

/// Now, as the app measures it.
#[cfg(not(any(test, feature = "test-clock")))]
#[inline]
pub fn now() -> Instant {
    // real time: this is the clock.
    Instant::now()
}

/// Now, as the app measures it: the test's clock when it's stopped on this thread.
#[cfg(any(test, feature = "test-clock"))]
pub fn now() -> Instant {
    // real time: this is the clock.
    manual::now().unwrap_or_else(Instant::now)
}

/// How long ago `at` was, on the app's clock (never `at.elapsed()`, which reads the system's).
pub fn since(at: Instant) -> std::time::Duration {
    now().saturating_duration_since(at)
}

#[cfg(any(test, feature = "test-clock"))]
pub use manual::TestClock;

#[cfg(any(test, feature = "test-clock"))]
mod manual {
    use std::cell::Cell;
    use std::time::{Duration, Instant};

    thread_local! {
        // process-wide: per thread — the moment a test stopped its own thread's clock at.
        static STOPPED: Cell<Option<Instant>> = const { Cell::new(None) };
    }

    pub(super) fn now() -> Option<Instant> {
        STOPPED.with(Cell::get)
    }

    /// This thread's clock stopped (at the real now), then moved on only when told; back to
    /// the real time when dropped.
    #[derive(Debug)]
    #[must_use = "the clock runs again once this is dropped"]
    pub struct TestClock(());

    impl TestClock {
        /// Stopped now.
        pub fn stopped() -> Self {
            // real time: where the stopped clock starts.
            STOPPED.with(|at| at.set(Some(Instant::now())));
            Self(())
        }

        /// Moved on by `by` (a pause of the app's gone by at once).
        pub fn advance(&self, by: Duration) {
            STOPPED.with(|at| at.set(at.get().map(|t| t + by)));
        }

        /// The time it shows.
        pub fn now(&self) -> Instant {
            super::now()
        }
    }

    impl Drop for TestClock {
        fn drop(&mut self) {
            STOPPED.with(|at| at.set(None));
        }
    }
}

#[cfg(test)]
#[path = "../tests/unit/time.rs"]
mod tests;
