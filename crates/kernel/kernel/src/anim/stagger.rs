//! A list's rows appearing one after another ([`Stagger`]: a new list of results), each a
//! short fade a moment after the one above it — the first rows only (past them, they all come
//! with the last), so a long list is whole in a blink.

use std::time::{Duration, Instant};

use super::look;
use super::motion::Motion;

/// The delay between two rows.
const STEP: Duration = Duration::from_millis(16);

/// The rows that come one after another; the others come with the last of them.
const MOST: usize = 12;

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Stagger {
    started: Option<Instant>,
}

impl Stagger {
    /// The rows start appearing at `now` (a new list).
    pub fn start(&mut self, now: Instant) {
        self.started = Some(now);
    }

    /// How far row `index` (counted from the first row shown) appeared at `now` (0..=1; whole
    /// before any list started).
    pub fn value(&self, index: usize, now: Instant) -> f32 {
        self.row(index).map_or(1.0, |m| m.value(now))
    }

    /// Some row is still appearing (frames wanted).
    pub fn animating(&self, now: Instant) -> bool {
        self.row(MOST).is_some_and(|m| m.animating(now))
    }

    fn row(&self, index: usize) -> Option<Motion> {
        let started = self.started?;
        let delay = STEP * u32::try_from(index.min(MOST)).unwrap_or(0);
        Some(Motion::from(0.0).to(1.0).like(look::POPOVER).delay(delay).start(started))
    }
}
