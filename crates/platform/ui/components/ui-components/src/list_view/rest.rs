//! A row rested on: chosen from the keys (↑ ↓, a letter), told to its owner once (a file
//! browsed shown in its provisional tab, plan 117). A key after a quiet moment is told at
//! once; keys coming fast (↓ held, fifty rows) are told only once they stop, the last row.
//! Its time passes by a frame deadline (one frame then), never frames asked meanwhile.

use std::time::{Duration, Instant};

use super::ListView;

/// The quiet that tells keys apart from a run of them: a row chosen this long after the
/// previous is told at once, else this long after the last of the run. Past a held key's
/// repeat (30–90 ms on the systems' defaults), under what reads as waiting.
pub const REST_AFTER: Duration = Duration::from_millis(120);

/// The row chosen from the keys, and when it's told: a list's own part, held by a list
/// routing its keys itself (the project's tree) the same way.
#[derive(Debug)]
pub struct Resting<K> {
    due: Option<(K, Instant)>,
    /// When a row was last chosen from the keys.
    last: Option<Instant>,
}

impl<K> Default for Resting<K> {
    fn default() -> Self {
        Self { due: None, last: None }
    }
}

impl<K> Resting<K> {
    /// `row` chosen from the keys now: told at once after a quiet `wait`, else `wait` after
    /// this key (`None`: never).
    pub fn chose(&mut self, row: K, wait: Option<Duration>) {
        let now = kernel::time::now();
        let quiet = |wait| self.last.is_none_or(|last| now.saturating_duration_since(last) >= wait);
        self.due = wait.map(|wait| (row, if quiet(wait) { now } else { now + wait }));
        self.last = Some(now);
    }

    /// Nothing waits to be told (a row opened, a click).
    pub fn forget(&mut self) {
        self.due = None;
    }

    /// When the row is told: the frame it needs.
    pub fn due(&self) -> Option<Instant> {
        self.due.as_ref().map(|(_, at)| *at)
    }

    /// The row rested on, once its time came: asked at its owner's paint or poll.
    pub fn take(&mut self) -> Option<K> {
        let at = self.due()?;
        if kernel::time::now() < at {
            return None;
        }
        self.due.take().map(|(row, _)| row)
    }
}

impl<K: Clone> ListView<K> {
    /// The row chosen from the keys and left there [`super::ListLook::rest_after`], once:
    /// asked at its owner's paint or poll.
    pub fn take_rested(&mut self) -> Option<K> {
        self.resting.take()
    }
}
