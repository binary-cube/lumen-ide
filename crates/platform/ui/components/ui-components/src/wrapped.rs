//! A list's rows when its lines wrap, made cheaply for any size ([`WrappedRows`]): every view
//! that wraps lines (the editor, a comparison, a commit's changes, a response) keeps each
//! line's rows and its first row here. At a new width nothing is read: each line's rows are
//! the caller's estimate (from its length, already known), and only the lines a view is about
//! to draw are counted for real ([`WrappedRows::settle`]) — a resize of a long file costs a
//! pass over numbers per frame, never a pass over its text. The row at the top of a view stays
//! where it is when a line above it is counted again ([`WrappedRows::anchor`]).

use std::ops::Range;

/// Each line's rows (real or estimated), its first row, and all the rows.
#[derive(Debug, Default, Clone)]
pub struct WrappedRows {
    counts: Vec<u32>,
    /// The line's rows are its real ones (else estimated, until it's shown).
    exact: Vec<bool>,
    firsts: Vec<u32>,
    total: u32,
    /// How many lines are still estimated (none: nothing to settle, at once).
    estimated: usize,
}

/// How many screens' worth of rows around a view are settled (one above, one below the one
/// shown): a scroll of up to a screen finds its lines real already.
const SCREENS_AROUND: u32 = 1;

/// How many times the lines around a view are settled in a row: counting them may change
/// how many lines a screen holds (looked at again, never for ever).
const SETTLE_PASSES: usize = 4;

/// A line's rows estimated from its length: one when it fits `columns`, else as many as its
/// length fills (a word wrapped early may add one: corrected once it's shown).
pub fn estimate(length: usize, columns: usize) -> (u32, bool) {
    if length <= columns {
        (1, true)
    } else {
        (u32::try_from(length.div_ceil(columns.max(1))).unwrap_or(u32::MAX), false)
    }
}

impl WrappedRows {
    /// Laid out again from each line's `(rows, exact)` (an [`estimate`], or its real count when
    /// it's cheap to know: a line no wider than a row is one).
    pub fn fill(&mut self, lines: impl IntoIterator<Item = (u32, bool)>) {
        self.counts.clear();
        self.exact.clear();
        for (rows, exact) in lines {
            self.counts.push(rows);
            self.exact.push(exact);
        }
        self.estimated = self.exact.iter().filter(|e| !**e).count();
        self.sum();
    }

    /// Lines `range` replaced by `count` new ones (an edit), estimated as one row each until
    /// [`Self::recount`]ed (the rows aren't summed: the caller recounts, then they are).
    pub fn splice(&mut self, range: Range<usize>, count: usize) {
        let gone = self.exact[range.clone()].iter().filter(|e| !**e).count();
        self.counts.splice(range.clone(), std::iter::repeat_n(1, count));
        self.exact.splice(range, std::iter::repeat_n(false, count));
        self.estimated = self.estimated - gone + count;
    }

    /// Lines `range` counted for real (`rows(line)`), known or not (an edit changed them).
    pub fn recount(&mut self, range: Range<usize>, mut rows: impl FnMut(usize) -> u32) {
        let end = range.end.min(self.counts.len());
        for line in range.start.min(end)..end {
            if !self.exact[line] {
                self.estimated -= 1;
            }
            self.counts[line] = rows(line);
            self.exact[line] = true;
        }
        self.sum();
    }

    /// Lines `range` given their real rows (`rows(line)`, for those still estimated): what a
    /// view does for the lines it's about to draw. `true` if a count changed (the lines after
    /// them moved).
    pub fn settle(&mut self, range: Range<usize>, mut rows: impl FnMut(usize) -> u32) -> bool {
        if self.estimated == 0 {
            return false;
        }
        let end = range.end.min(self.counts.len());
        let mut changed = false;
        for line in range.start.min(end)..end {
            if self.exact[line] {
                continue;
            }
            let real = rows(line);
            changed |= real != self.counts[line];
            self.counts[line] = real;
            self.exact[line] = true;
            self.estimated -= 1;
        }
        if changed {
            self.sum();
        }
        changed
    }

    /// Line `line` counted again (an edit): its real rows now.
    pub fn set(&mut self, line: usize, rows: u32) {
        self.recount(line..line + 1, |_| rows);
    }

    /// The lines a view starting at row `top` and `screen` rows tall shows, with a screen's
    /// worth above and below (ready for a scroll): what to [`Self::settle`] before drawing.
    pub fn around(&self, top: u32, screen: u32) -> Range<usize> {
        // By rows, found by a binary search: lines of no rows (hidden in a folded region)
        // are passed over, never walked.
        let reach = screen.saturating_mul(SCREENS_AROUND);
        let (from, _) = self.at(top.saturating_sub(reach));
        let last = top.saturating_add(screen).saturating_add(reach);
        let to = self.firsts.partition_point(|&first| first <= last);
        from as usize..to.max(from as usize + 1).min(self.counts.len())
    }

    /// [`Self::settle`]s the lines around a view's `top` row (`screen` rows tall), keeping the
    /// line at the top where it is: the rows the view must move its scroll by (a line above it
    /// counted again), positive when its top went down.
    pub fn anchor(&mut self, (top, screen): (u32, u32), mut rows: impl FnMut(usize) -> u32) -> i64 {
        let (line, _) = self.at(top);
        let before = self.first(line as usize);
        if self.estimated == 0 {
            return 0;
        }
        for _ in 0..SETTLE_PASSES {
            let shown = self.around(top, screen);
            if !self.settle(shown, &mut rows) {
                break;
            }
        }
        i64::from(self.first(line as usize)) - i64::from(before)
    }

    fn sum(&mut self) {
        self.firsts.clear();
        self.firsts.reserve(self.counts.len());
        let mut row: u32 = 0;
        for &count in &self.counts {
            self.firsts.push(row);
            row = row.saturating_add(count);
        }
        self.total = row;
    }

    /// How many lines.
    pub fn len(&self) -> usize {
        self.counts.len()
    }

    pub fn is_empty(&self) -> bool {
        self.counts.is_empty()
    }

    /// All the rows.
    pub fn total(&self) -> u32 {
        self.total
    }

    /// Line `line`'s first row (past the end: all of them).
    pub fn first(&self, line: usize) -> u32 {
        self.firsts.get(line).copied().unwrap_or(self.total)
    }

    /// How many rows line `line` takes.
    pub fn rows(&self, line: usize) -> u32 {
        self.counts.get(line).copied().unwrap_or(1)
    }

    /// Lines are still estimated (a view has some to settle).
    pub fn any_estimated(&self) -> bool {
        self.estimated > 0
    }

    /// Line `line`'s rows are its real ones.
    pub fn exact(&self, line: usize) -> bool {
        self.exact.get(line).copied().unwrap_or(true)
    }

    /// Row `row`'s line, and which of its rows it is (0: its first).
    pub fn at(&self, row: u32) -> (u32, u32) {
        let row = row.min(self.total.saturating_sub(1));
        let line = self.firsts.partition_point(|&first| first <= row).saturating_sub(1);
        let first = self.firsts.get(line).copied().unwrap_or(0);
        (line as u32, row - first)
    }
}

#[cfg(test)]
#[path = "../tests/unit/wrapped.rs"]
mod tests;
