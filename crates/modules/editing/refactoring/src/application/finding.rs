//! A refactoring's search as a model (the component rule): the places of a rename, the
//! usages, the calls of a signature, what a move touches — worked out on a worker. The
//! newest search wins: an older one is stopped (its flag) and its answer let go; the model
//! going stops the one running. A search that stopped or fell leaves an empty result, never
//! a search for ever.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use kernel::work::Work;
use reactive::{Effects, Model, Tracked, Write};

/// The search itself: what it works out, asking `stopped` as it goes (`None`: it stopped).
pub type Job<T> = Box<dyn FnOnce(&dyn Fn() -> bool) -> Option<T> + Send>;

/// The model's state.
pub struct Finding<T> {
    /// What the newest search found (`None`: not yet).
    pub found: Tracked<Option<T>>,
    asked: Option<(&'static str, Job<T>)>,
    searches: u64,
    stop: Arc<AtomicBool>,
}

impl<T> Default for Finding<T> {
    fn default() -> Self {
        Self { found: Tracked::default(), asked: None, searches: 0, stop: Arc::default() }
    }
}

impl<T> std::fmt::Debug for Finding<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Finding").field("searches", &self.searches).finish_non_exhaustive()
    }
}

impl<T> Drop for Finding<T> {
    /// Gone: the search running stops.
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// What changes it.
pub enum FindingMessage<T> {
    /// Searched again on a pool: what was found goes, the search running stops.
    Find(&'static str, Job<T>),
    Found(u64, Option<T>),
    /// Found already (asked of nobody: a test, nothing to look for).
    Set(T),
}

impl<T> std::fmt::Debug for FindingMessage<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Find(..) => "Find",
            Self::Found(..) => "Found",
            Self::Set(_) => "Set",
        })
    }
}

impl<T: Default + Send + 'static> Model for Finding<T> {
    type Message = FindingMessage<T>;
    const NAME: &'static str = "refactor-finding";

    fn apply(&mut self, message: FindingMessage<T>, write: &mut Write) {
        match message {
            FindingMessage::Find(pool, job) => {
                self.stop.store(true, Ordering::Relaxed);
                self.stop = Arc::default();
                self.searches += 1;
                self.asked = Some((pool, job));
                self.found.set(write, None);
            }
            FindingMessage::Found(number, found) => {
                if number == self.searches {
                    // Stopped without an answer: an empty result.
                    self.found.set(write, Some(found.unwrap_or_default()));
                }
            }
            FindingMessage::Set(found) => {
                self.stop.store(true, Ordering::Relaxed);
                self.searches += 1;
                self.asked = None;
                self.found.set(write, Some(found));
            }
        }
    }

    fn effects(&mut self, run: &mut Effects<'_, FindingMessage<T>>) {
        let Some((pool, job)) = self.asked.take() else { return };
        let (number, stop) = (self.searches, Arc::clone(&self.stop));
        let job = move || {
            let stopped = || stop.load(Ordering::Relaxed);
            let found = job(&stopped);
            FindingMessage::Found(number, found.filter(|_| !stopped()))
        };
        // A search that fell: an empty result, as one that stopped.
        run.start_or(Work::on(pool), ("find", number), (job, FindingMessage::Found(number, None)));
    }
}

#[cfg(test)]
#[path = "../../tests/unit/application/finding.rs"]
mod tests;
