//! A tab coming or going without a jump (plan 111e): a tab opened grows from nothing to its
//! width (drawn whole, clipped, its title never squeezed), the tabs after it making room
//! smoothly; a tab closed leaves its room closing smoothly. Found by comparing the titles
//! painted before and now (`tree::Unfold`: one tab came or went), never at the first paint.

use std::time::Instant;

use ui_components::tree::Unfold;

/// The tabs as last painted, and the one coming or going.
#[derive(Debug, Default)]
pub(super) struct TabMotion {
    seen: Vec<String>,
    change: Option<Unfold>,
    /// The width the tab that went had.
    gone: f32,
    /// The widths of the last paint (the one that goes had its own there).
    widths: Vec<f32>,
}

/// What a paint does with the tab moving now.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Moving {
    /// Tab `at` growing: its width now, and its whole width.
    Growing { at: usize, width: f32, whole: f32 },
    /// Room of `width` left before tab `at` (the one that went), closing.
    Closing { at: usize, width: f32 },
}

impl TabMotion {
    /// The titles painted now (their widths): a tab that came or went since the last paint
    /// starts moving; what moves at `now`.
    pub fn follow(&mut self, titles: &[&str], widths: &[f32], now: Instant) -> Option<Moving> {
        if titles.len() != self.seen.len() {
            let before: Vec<&str> = self.seen.iter().map(String::as_str).collect();
            let change = (!before.is_empty()).then(|| Unfold::between(&before, titles, now));
            self.change = change.flatten().filter(|u| u.rows() == 1);
            if let Some(u) = self.change.filter(|u| !u.opening()) {
                // The width it had: the old paint's, kept in `seen` order.
                self.gone = self.widths.get(u.at()).copied().unwrap_or(0.0);
            }
            self.seen = titles.iter().map(|t| (*t).to_owned()).collect();
        }
        self.widths = widths.to_vec();
        let u = self.change.filter(|u| u.animating(now))?;
        let p = u.progress(now);
        Some(if u.opening() {
            let whole = widths.get(u.at()).copied().unwrap_or(0.0);
            Moving::Growing { at: u.at(), width: whole * p, whole }
        } else {
            Moving::Closing { at: u.at(), width: self.gone * (1.0 - p) }
        })
    }

    /// Something moves at `now` (frames wanted).
    pub fn animating(&self, now: Instant) -> bool {
        self.change.is_some_and(|u| u.animating(now))
    }
}

#[cfg(test)]
#[path = "../../tests/unit/tab_bar/motion.rs"]
mod tests;
