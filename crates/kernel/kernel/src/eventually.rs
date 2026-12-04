//! Waiting in a test for what happens elsewhere (a worker's result, the disk's event, a
//! server's answer), through one fluent value ([`Wait`]): how long at most, how often it asks,
//! what it says when the time is up (written then, from what's there: a terminal's screen, a
//! server's state), then what it waits for —
//!
//! ```text
//! Wait::up_to(PATIENCE).saying(|| format!("{:?}", bar)).surely(|| bar.poll_done());
//! let rows = Wait::till(deadline).found(|| window.rows_if_ready());
//! Wait::up_to(QUIET).holds("nothing read again", || !view.loading());
//! ```
//!
//! [`until`], [`surely`] and [`found`] are the short forms. Every wait has an end and says what
//! it waited for.
//!
//! For tests and tools only: the app waits on a signal (a `Pending`, a `Condvar`), never by
//! asking again.

use std::time::{Duration, Instant};

/// The pause between two asks: short, so a test goes on soon after what it waits for.
const STEP: Duration = Duration::from_millis(5);

/// A wait being described (a builder: each step gives it back), then run by what it waits
/// for: [`Wait::until`], [`Wait::surely`], [`Wait::found`], [`Wait::holds`], [`Wait::frames`].
#[must_use = "a wait does nothing until told what it waits for"]
pub struct Wait<'a> {
    end: Instant,
    limit: Duration,
    step: Duration,
    saying: Box<dyn Fn() -> String + 'a>,
}

impl std::fmt::Debug for Wait<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Wait").field("limit", &self.limit).field("step", &self.step).finish()
    }
}

impl<'a> Wait<'a> {
    /// At most `limit` from now.
    pub fn up_to(limit: Duration) -> Self {
        Self::ending(Instant::now() + limit, limit)
    }

    /// Until `deadline` (one shared by several waits of a test).
    pub fn till(deadline: Instant) -> Self {
        Self::ending(deadline, deadline.saturating_duration_since(Instant::now()))
    }

    fn ending(end: Instant, limit: Duration) -> Self {
        Self { end, limit, step: STEP, saying: Box::new(|| "the condition".to_owned()) }
    }

    /// Asking every `step` (a frame's pace, a slow process's).
    pub fn every(mut self, step: Duration) -> Self {
        self.step = step;
        self
    }

    /// What it waits for, said when the time is up.
    pub fn for_(mut self, what: &'a str) -> Self {
        self.saying = Box::new(move || what.to_owned());
        self
    }

    /// What it says when the time is up, written then (from what's there at that moment).
    pub fn saying(mut self, what: impl Fn() -> String + 'a) -> Self {
        self.saying = Box::new(what);
        self
    }

    /// `done` asked (and whatever it does first: a view's poll) until it holds or the time is
    /// up: whether it did.
    pub fn until(&self, mut done: impl FnMut() -> bool) -> bool {
        loop {
            if done() {
                return true;
            }
            if Instant::now() >= self.end {
                return false;
            }
            std::thread::sleep(self.step);
        }
    }

    /// [`Self::until`], the test failed when the time is up, with what it says.
    ///
    /// # Panics
    /// When `done` never held in time.
    pub fn surely(&self, done: impl FnMut() -> bool) {
        if !self.until(done) {
            self.fail();
        }
    }

    /// What `look` finds, asked as [`Self::until`]; the test failed when the time is up.
    ///
    /// # Panics
    /// When `look` found nothing in time.
    pub fn found<T>(&self, mut look: impl FnMut() -> Option<T>) -> T {
        let mut seen = None;
        self.surely(|| {
            seen = look();
            seen.is_some()
        });
        match seen {
            Some(value) => value,
            None => self.fail(),
        }
    }

    /// What `look` gives once it stayed the same for `quiet` (work that may start again a few
    /// times settled: the hints worked out, the problems found); the test failed when it
    /// didn't settle in time.
    ///
    /// # Panics
    /// When it kept changing until the time was up.
    pub fn steady<T: PartialEq>(&self, quiet: Duration, mut look: impl FnMut() -> T) -> T {
        let mut last = look();
        let mut since = Instant::now();
        loop {
            if since.elapsed() >= quiet {
                return last;
            }
            if Instant::now() >= self.end {
                self.fail();
            }
            std::thread::sleep(self.step);
            let now = look();
            if now != last {
                (last, since) = (now, Instant::now());
            }
        }
    }

    /// `kept` holds at every ask for the whole time (a quiet moment: nothing read again,
    /// nothing started per frame); the test failed, saying `what`, the first time it doesn't.
    ///
    /// # Panics
    /// When `kept` doesn't hold.
    pub fn holds(&self, what: &str, mut kept: impl FnMut() -> bool) {
        loop {
            assert!(kept(), "{what}");
            if Instant::now() >= self.end {
                return;
            }
            std::thread::sleep(self.step);
        }
    }

    /// `frame` run at every step for the whole time (an animation let go on, drawn as the app
    /// would).
    pub fn frames(&self, mut frame: impl FnMut()) {
        self.holds("", || {
            frame();
            true
        });
    }

    fn fail(&self) -> ! {
        panic!("waited {:?}: {}", self.limit, (self.saying)())
    }
}

/// `done` asked until it holds, at most for `limit`: whether it did ([`Wait::until`]).
pub fn until(limit: Duration, done: impl FnMut() -> bool) -> bool {
    Wait::up_to(limit).until(done)
}

/// [`until`], the test failed when `limit` passes, with `what` (what was awaited, or what
/// went wrong: `the answer`, `never indexed`).
///
/// # Panics
/// When `done` never held within `limit`.
pub fn surely(what: &str, limit: Duration, done: impl FnMut() -> bool) {
    Wait::up_to(limit).for_(what).surely(done);
}

/// What `look` finds within `limit`, the test failed with `what` if nothing ([`Wait::found`]).
///
/// # Panics
/// When `look` found nothing within `limit`.
pub fn found<T>(what: &str, limit: Duration, look: impl FnMut() -> Option<T>) -> T {
    Wait::up_to(limit).for_(what).found(look)
}

#[cfg(test)]
#[path = "../tests/unit/eventually.rs"]
mod tests;
