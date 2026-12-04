//! A walk of the local copy as a model (the component rule): the one going, whether what was
//! read went stale since (the project's files changed), and what the last one found.
//!
//! The walk is its effect, on the `remote-changed` pool: the newest one asked wins (an older
//! answer is let go); one that falls ends the wait with nothing new. The project's events
//! reach it through its inbox ([`WalkMessage::Stale`]).

use kernel::work::Work;
use reactive::{Effects, Handoff, Model, Tracked, Write};

/// The pool walks run on.
const POOL: &str = "remote-changed";

/// A walk to run: what it finds.
pub type Job<T> = Box<dyn FnOnce() -> T + Send>;

/// The model's state.
pub struct Walk<T> {
    asked: Option<Job<T>>,
    /// A walk goes.
    pub reading: bool,
    /// The project's files changed since the last walk began.
    pub stale: bool,
    walks: u64,
    /// What the last walk found (taken once).
    pub found: Tracked<Option<Handoff<T>>>,
}

impl<T> Default for Walk<T> {
    fn default() -> Self {
        Self { asked: None, reading: false, stale: false, walks: 0, found: Tracked::default() }
    }
}

impl<T> std::fmt::Debug for Walk<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Walk").field("reading", &self.reading).finish_non_exhaustive()
    }
}

/// What changes it.
pub enum WalkMessage<T> {
    /// A walk run.
    Walk(Job<T>),
    /// The project's files changed: walked again when next asked.
    Stale,
    /// Walk `n` found this (`None`: it fell).
    Found(u64, Option<T>),
}

impl<T: Send + 'static> Model for Walk<T> {
    type Message = WalkMessage<T>;
    const NAME: &'static str = "remote-walk";

    fn apply(&mut self, message: WalkMessage<T>, write: &mut Write) {
        match message {
            WalkMessage::Walk(job) => {
                self.walks += 1;
                self.asked = Some(job);
                self.reading = true;
                self.stale = false;
                self.found.set(write, None);
            }
            WalkMessage::Stale => self.stale = true,
            WalkMessage::Found(n, found) => {
                if n != self.walks {
                    return;
                }
                self.reading = false;
                if let Some(found) = found {
                    self.found.set(write, Some(Handoff::new(found)));
                }
            }
        }
    }

    fn effects(&mut self, run: &mut Effects<'_, WalkMessage<T>>) {
        let Some(job) = self.asked.take() else { return };
        let n = self.walks;
        run.start_or(
            Work::on(POOL),
            ("walk", n),
            (move || WalkMessage::Found(n, Some(job())), WalkMessage::Found(n, None)),
        );
    }
}

#[cfg(test)]
#[path = "../../tests/unit/application/walk.rs"]
mod tests;
