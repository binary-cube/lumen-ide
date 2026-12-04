//! A job's priority, five levels (asked 2026-12-01), and the queues that order a pool's waiting
//! jobs by it. The module asking says how urgent its job is; a job waiting long enough climbs
//! a level ([`AGE_STEP`]), so a stream of urgent work never holds a lesser job for ever.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// How urgent a job is, the most urgent first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Priority {
    /// What the user waits for on screen right now (a key's result, a completion).
    Now,
    /// The result of something the user did (a click, a command, a search).
    Soon,
    /// Ordinary work, in no hurry.
    Normal,
    /// What nobody waits for right now (indexing, a folder's sizes).
    Background,
    /// Only when there's nothing else (clean-ups, prefetching).
    Idle,
}

impl Priority {
    /// Every level, the most urgent first.
    pub const ALL: [Self; 5] = [Self::Now, Self::Soon, Self::Normal, Self::Background, Self::Idle];

    /// Its place among [`Self::ALL`] (0: the most urgent).
    pub fn level(self) -> usize {
        self as usize
    }
}

/// How long a job waits before it counts one level more urgent.
pub const AGE_STEP: Duration = Duration::from_secs(2);

/// A job waiting, with what it was asked at and since when.
pub(super) struct Queued<T> {
    pub task: T,
    pub priority: Priority,
    pub since: Instant,
}

/// A pool's waiting jobs, one queue per level (first in, first out within a level).
pub(super) struct Queues<T> {
    levels: [VecDeque<Queued<T>>; 5],
}

impl<T> Default for Queues<T> {
    fn default() -> Self {
        Self { levels: Default::default() }
    }
}

impl<T> Queues<T> {
    pub fn push(&mut self, task: T, priority: Priority, now: Instant) {
        self.levels[priority.level()].push_back(Queued { task, priority, since: now });
    }

    pub fn len(&self) -> usize {
        self.levels.iter().map(VecDeque::len).sum()
    }

    /// The jobs waiting at each level, the most urgent first.
    pub fn by_level(&self) -> [usize; 5] {
        std::array::from_fn(|i| self.levels[i].len())
    }

    /// The next job to run: the most urgent once their waits are counted (each level's first
    /// job, as many levels more urgent as [`AGE_STEP`]s it waited — past `Now` too, so a
    /// stream of fresh `Now` jobs never holds one for ever); a tie goes to the oldest.
    pub fn next(&mut self, now: Instant) -> Option<Queued<T>> {
        let urgency = |q: &Queued<T>| {
            let waited = now.saturating_duration_since(q.since).as_millis() / AGE_STEP.as_millis();
            let climbed = i64::try_from(waited).unwrap_or(i64::MAX);
            let level = i64::try_from(q.priority.level()).unwrap_or(0);
            (level.saturating_sub(climbed), q.since)
        };
        let best = self
            .levels
            .iter()
            .enumerate()
            .filter_map(|(i, level)| level.front().map(|q| (urgency(q), i)))
            .min()?
            .1;
        self.levels[best].pop_front()
    }
}

#[cfg(test)]
#[path = "../../tests/unit/work/priority.rs"]
mod tests;
