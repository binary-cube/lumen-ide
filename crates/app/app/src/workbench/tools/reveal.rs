//! The docks revealed when they open and closed when they go (plan 111d): a dock is laid out
//! at its own size from the start (a terminal is never resized frame by frame, a tree never
//! laid out again), and only how much of it shows moves — the editor beside it gives or takes
//! the room smoothly, the dock is drawn clipped to the part shown. Closing, its room closes
//! smoothly too (its content goes with it at once). One `look::SLIDE` for the three.

use kernel::Rect;
use kernel::anim::{Tween, look};

/// The three docks' reveals, and the room each had (physical) so it closes from there.
#[derive(Debug, Clone, Copy)]
pub(in crate::workbench) struct Reveal {
    docks: [Dock; 3],
    /// Laid out once: what shows at the window's first layout is there at once (a project's
    /// panels restored don't slide in).
    started: bool,
}

#[derive(Debug, Clone, Copy)]
struct Dock {
    shown: Tween,
    /// The room it took last (its width, or its height at the bottom), separator included.
    room: f32,
    /// How much it showed at the last layout (a change since: laid out again).
    laid: f32,
}

/// Which dock.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::workbench) enum Side {
    Left = 0,
    Right = 1,
    Bottom = 2,
}

impl Default for Reveal {
    /// Sliding as `look::SLIDE`; in the app's tests at once (`look::INSTANT`: a test opening a
    /// panel uses it the next moment), unless one asks for the slide ([`Reveal::sliding`]).
    fn default() -> Self {
        if cfg!(test) { Self::with(look::INSTANT.time) } else { Self::sliding() }
    }
}

impl Reveal {
    /// Sliding as `look::SLIDE`.
    pub fn sliding() -> Self {
        Self::with(look::SLIDE.time)
    }

    fn with(length: std::time::Duration) -> Self {
        let dock = Dock { shown: Tween::new(0.0, length), room: 0.0, laid: 0.0 };
        Self { docks: [dock; 3], started: false }
    }

    /// Dock `side` shown or not, taking `room` when it shows: how much of its room the
    /// editor gives it now (0..=room). A dock that went keeps closing from the room it had.
    pub fn room(&mut self, side: Side, (open, room): (bool, f32)) -> f32 {
        let dock = &mut self.docks[side as usize];
        if open {
            dock.room = room;
        }
        let target = if open { 1.0 } else { 0.0 };
        if self.started {
            dock.shown.retarget(target);
        } else {
            dock.shown.set(target);
        }
        dock.laid = dock.shown.value();
        dock.room * dock.laid
    }

    /// The window laid out once: from now on docks slide.
    pub fn started(&mut self) {
        self.started = true;
    }

    /// Some dock is opening or closing (frames wanted, laid out again each).
    pub fn animating(&self) -> bool {
        self.docks.iter().any(|d| d.shown.animating())
    }

    /// The window to lay out again: a dock shows more or less than at the last layout (while
    /// it moves, and once more when it comes to rest).
    pub fn moved(&self) -> bool {
        self.docks.iter().any(|d| (d.shown.value() - d.laid).abs() > f32::EPSILON)
    }

    /// The part of `bounds` (a dock at its own size) that shows: all of it at rest; while it
    /// opens or closes, the part from its window edge (left, right, bottom) as far as shown.
    pub fn clip(&self, side: Side, bounds: Rect) -> Option<Rect> {
        let shown = self.docks[side as usize].shown.value();
        if shown >= 1.0 {
            return None;
        }
        let (x, y, w, h) = (bounds.min_x(), bounds.min_y(), bounds.size.width, bounds.size.height);
        Some(match side {
            Side::Left => Rect::new((x, y), (w * shown, h)),
            Side::Right => Rect::new((x + w * (1.0 - shown), y), (w * shown, h)),
            Side::Bottom => Rect::new((x, y + h * (1.0 - shown)), (w, h * shown)),
        })
    }
}
