//! A dialog's git write as a model (the component rule): one at a time, run on a worker and
//! written to its end even if the dialog goes first (`start_kept`), then what came of it —
//! done (with what it made) or failed (what git said, as the user reads it). A dialog that
//! writes (a branch, a tag, a stash, a switch) holds one; its view only asks and shows.

use reactive::{Effects, Model, Tracked, Write};
use version_control::VcsError;

use kernel::work::Work;

/// The write itself: what it does on the worker, and what it makes.
pub type Job<T> = Box<dyn FnOnce() -> Result<T, VcsError> + Send>;

/// Where the write is.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Phase<T> {
    #[default]
    Idle,
    Running,
    /// Done, with what it made.
    Done(T),
    /// What git said, as the user reads it.
    Failed(String),
}

/// The model's state.
pub struct GitWrite<T> {
    pub phase: Tracked<Phase<T>>,
    asked: Option<(&'static str, Job<T>)>,
    started: u64,
}

impl<T> Default for GitWrite<T> {
    fn default() -> Self {
        Self { phase: Tracked::default(), asked: None, started: 0 }
    }
}

impl<T> std::fmt::Debug for GitWrite<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GitWrite").field("started", &self.started).finish_non_exhaustive()
    }
}

/// What changes it.
pub enum WriteMessage<T> {
    /// The write run on a pool (not while another runs).
    Run(&'static str, Job<T>),
    Ran(Result<T, VcsError>),
    /// The write fell without an answer: the wait ends.
    Gone,
}

impl<T> std::fmt::Debug for WriteMessage<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Run(..) => "Run",
            Self::Ran(_) => "Ran",
            Self::Gone => "Gone",
        })
    }
}

impl<T> GitWrite<T> {
    /// A write going on.
    pub fn running(&self) -> bool {
        matches!(self.phase.get(), Phase::Running)
    }

    /// What git said when it failed.
    pub fn failed(&self) -> Option<&str> {
        match self.phase.get() {
            Phase::Failed(said) => Some(said),
            _ => None,
        }
    }
}

impl<T: Send + 'static> Model for GitWrite<T> {
    type Message = WriteMessage<T>;
    const NAME: &'static str = "git-write";

    fn apply(&mut self, message: WriteMessage<T>, write: &mut Write) {
        match message {
            WriteMessage::Run(pool, job) => {
                if self.running() {
                    return;
                }
                self.asked = Some((pool, job));
                self.phase.set(write, Phase::Running);
            }
            WriteMessage::Gone => self.phase.set(write, Phase::Idle),
            WriteMessage::Ran(result) => {
                let phase = match result {
                    Ok(made) => Phase::Done(made),
                    Err(e) => Phase::Failed(crate::error_message(&e)),
                };
                self.phase.set(write, phase);
            }
        }
    }

    fn effects(&mut self, run: &mut Effects<'_, WriteMessage<T>>) {
        let Some((pool, job)) = self.asked.take() else { return };
        self.started += 1;
        let job = move || WriteMessage::Ran(job());
        run.start_kept_or(Work::on(pool), ("write", self.started), (job, WriteMessage::Gone));
    }
}

#[cfg(test)]
#[path = "../../tests/unit/application/write.rs"]
mod tests;
