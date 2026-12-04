//! The differences between two texts as a model (the component rule): the sides asked
//! (with their common ancestor when a conflicted file is resolved, and the side just saved,
//! if that's what they're found again for), whether they're being found, and what was found
//! last.
//!
//! Finding them is its effect, on a pool of its own (a big file never blocks the
//! interface); a newer request wins (the older answer is let go). One that falls ends the
//! wait with no differences, so the view never stays loading.

use diff::{MergeChunks, diff_lines};
use kernel::work::Work;
use reactive::{Effects, Model, Tracked, Write};

use crate::Side;

/// The pool the differences are found on.
const POOL: &str = "compare-diff";

/// What's compared: the two sides' lines, their common ancestor's (resolving a conflict),
/// the side saved it's for (its lines replace that side once found).
#[derive(Debug, Clone, Default)]
pub struct DiffAsked {
    pub left: Vec<String>,
    pub right: Vec<String>,
    pub base: Option<Vec<String>>,
    pub saved: Option<(Side, Vec<String>)>,
}

/// What was found: for which saved side (if any), and the differences.
#[derive(Debug, Clone, Default)]
pub struct Found {
    pub saved: Option<(Side, Vec<String>)>,
    pub chunks: MergeChunks,
}

/// The model's state.
#[derive(Debug, Default)]
pub struct Diffing {
    asked: Option<DiffAsked>,
    /// Being found now.
    pub busy: bool,
    /// What was found last (the view takes it when its stamp moves).
    pub found: Tracked<Option<Found>>,
    /// Requests counted (each one's effects run; the newest one's answer is kept).
    asks: Tracked<u64>,
}

/// What changes it.
#[derive(Debug)]
pub enum DiffMessage {
    Ask(DiffAsked),
    /// Request `n`'s answer.
    Found(u64, Found),
}

impl Model for Diffing {
    type Message = DiffMessage;
    const NAME: &'static str = "compare-diff";

    fn apply(&mut self, message: DiffMessage, write: &mut Write) {
        match message {
            DiffMessage::Ask(asked) => {
                self.asked = Some(asked);
                self.busy = true;
                self.asks.update(write, |n| *n += 1);
            }
            DiffMessage::Found(n, found) => {
                if n != *self.asks.get() {
                    return;
                }
                self.busy = false;
                self.found.set(write, Some(found));
            }
        }
    }

    fn effects(&mut self, run: &mut Effects<'_, DiffMessage>) {
        let Some(asked) = self.asked.take() else { return };
        let n = *self.asks.get();
        // Fallen: no differences, the saved side still taken.
        let gave = DiffMessage::Found(n, Found { saved: asked.saved.clone(), ..Found::default() });
        let job = move || DiffMessage::Found(n, find(asked));
        run.start_or(Work::on(POOL), ("diff", n), (job, gave));
    }
}

/// The differences of `asked` (three ways with a common ancestor).
fn find(asked: DiffAsked) -> Found {
    let DiffAsked { left, right, base, saved } = asked;
    let chunks = match base {
        Some(base) => MergeChunks::of(&diff::merge3(&base, &left, &right)),
        None => MergeChunks { chunks: diff_lines(&left, &right), ..MergeChunks::default() },
    };
    Found { saved, chunks }
}

#[cfg(test)]
#[path = "../../tests/unit/application/diffing.rs"]
mod tests;
