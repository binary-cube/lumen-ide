//! What the parts drawn in a frame want next, said while they're drawn — the one way a part
//! gets frames, never asked of it afterwards:
//! - **now** (`want` at the paint's time): it moves, at the display's pace;
//! - **at a time** (`want` later): a pause ending, a fade starting; the app draws then and
//!   polls the views (what was waited for happens at that frame);
//! - **at a loader's pace** (`load`): work going on (a spinner, a progress sweeping), cheaper
//!   than a movement;
//! - **a redraw only** (`redraw`): a frame at a time with nothing to take and nothing moving
//!   (a caret's blink, the app's own clocks): never a movement, the views not polled for it.
//!
//! Not a queue: each name once with its soonest frame (many asks of a part merge into one, so
//! a frame is never asked twice), the soonest of all one frame. Made empty with each frame
//! ([`crate::Scene::reset`]): a part that stopped moving asks nothing more, and a part not
//! drawn (hidden, closed) never asks.

use std::time::Instant;

/// How many parts a wish names: the parts moving at once are few, the app's clocks (a hover,
/// an autosave, the caret, a page let go…) a handful more; past it, a new name's frame is
/// merged into the last one's, never lost. 16 wishes are ~0.5 KB, copied once a frame.
pub const WISHERS: usize = 16;

/// What one part wished: its soonest frame, whether it waits on something (the views polled
/// then, a frame now being a movement) or only wants a redraw, and whether its loader turns.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct Wish {
    by: &'static str,
    at: Option<Instant>,
    /// Asked with [`FrameWish::want`] (not only [`FrameWish::redraw`]).
    waits: bool,
    loading: bool,
}

/// A frame wished by a part, as told to the app.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Wished {
    /// The part's name.
    pub by: &'static str,
    /// Its soonest frame.
    pub at: Instant,
    /// A redraw only (a blink, a clock): never a movement, nothing polled for it.
    pub redraw: bool,
}

/// The frames wished while a frame was drawn: each part's soonest, by its name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct FrameWish {
    wishes: [Wish; WISHERS],
    named: usize,
}

impl FrameWish {
    /// A frame wished at `at` (now: the part moves) by `by`: its soonest kept.
    pub fn want(&mut self, at: Instant, by: &'static str) {
        let wish = self.slot(by);
        wish.at = Some(wish.at.map_or(at, |d| d.min(at)));
        wish.waits = true;
    }

    /// A redraw only, at `at`, by `by` (a caret's blink, an app's clock): a frame then, never
    /// a movement, nothing polled for it. Its soonest kept.
    pub fn redraw(&mut self, at: Instant, by: &'static str) {
        let wish = self.slot(by);
        wish.at = Some(wish.at.map_or(at, |d| d.min(at)));
    }

    /// Frames at a loader's pace wished by `by` while its work goes on.
    pub fn load(&mut self, by: &'static str) {
        self.slot(by).loading = true;
    }

    /// `by`'s wish: its own, a new one, or (full) the last part's, merged, never lost.
    fn slot(&mut self, by: &'static str) -> &mut Wish {
        let known = self.wishes[..self.named].iter().position(|w| w.by == by);
        let slot = match known {
            Some(i) => i,
            None if self.named < WISHERS => {
                self.named += 1;
                self.wishes[self.named - 1] = Wish { by, ..Wish::default() };
                self.named - 1
            }
            None => WISHERS - 1,
        };
        &mut self.wishes[slot]
    }

    /// Whether a part drawn wants frames at a loader's pace.
    pub fn loading(&self) -> bool {
        self.loaders().next().is_some()
    }

    /// The parts whose loader turns, by their names.
    pub fn loaders(&self) -> impl Iterator<Item = &'static str> + '_ {
        self.wishes[..self.named].iter().filter(|w| w.loading).map(|w| w.by)
    }

    /// The soonest frame wished (`None`: nothing drawn wants one).
    pub fn due(&self) -> Option<Instant> {
        self.wished().map(|(_, at)| at).min()
    }

    /// Each part that wished a frame, with its own soonest.
    pub fn wished(&self) -> impl Iterator<Item = (&'static str, Instant)> + '_ {
        self.wishes[..self.named].iter().filter_map(|w| Some((w.by, w.at?)))
    }

    /// Each part that wished a frame, with its own soonest and whether it's a redraw only.
    pub fn told(&self) -> impl Iterator<Item = Wished> + '_ {
        self.wishes[..self.named]
            .iter()
            .filter_map(|w| Some(Wished { by: w.by, at: w.at?, redraw: !w.waits }))
    }

    /// Another scene's wish joined to this one: each of its parts' frames, of their kinds.
    pub fn join(&mut self, other: &FrameWish) {
        for wished in other.told() {
            if wished.redraw {
                self.redraw(wished.at, wished.by);
            } else {
                self.want(wished.at, wished.by);
            }
        }
        for by in other.loaders() {
            self.load(by);
        }
    }

    /// Nothing wished.
    pub fn clear(&mut self) {
        *self = Self::default();
    }
}

#[cfg(test)]
#[path = "../tests/unit/frame_wish.rs"]
mod tests;
