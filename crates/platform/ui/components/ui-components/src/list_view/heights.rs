//! Where each row shown starts, top to bottom. Rows are as high as the list says
//! (`ListLook::row_height`), titles as high as it says for them (`ListLook::header_height`),
//! or as high as each says (`Row::height`, with `ListLook::own_heights`): while every row is
//! the same, row `n` starts at `n` rows — nothing kept, nothing walked; when they differ, the
//! rows' tops are summed once for the rows shown (their stamp) and found again by halves.

use std::hash::Hash;

use super::{ListSource, ListView, RowKind, Shape};

/// The rows' tops (physical pixels from the first row's; one more than the rows: the end), for
/// the rows shown and the heights they were summed for.
#[derive(Debug, Default)]
pub(crate) struct Tops {
    found_for: Option<(u64, u32, u32, bool)>,
    tops: Vec<f32>,
}

impl<K: Clone + Eq + Hash> ListView<K> {
    /// A title's height (physical pixels).
    pub(crate) fn header_h(&self) -> f32 {
        (self.look.header_height * self.scale).round()
    }

    /// The tops summed for `shape`'s rows, when titles are another height than rows (else
    /// let go: every top is a multiple).
    pub(crate) fn measure<S: ListSource<Key = K> + ?Sized>(
        &mut self,
        (source, shape): (&S, &dyn Shape),
    ) {
        let (row_h, header_h, own) = (self.row_h(), self.header_h(), self.look.own_heights);
        if row_h == header_h && !own {
            self.tops = Tops::default();
            return;
        }
        let found_for = Some((shape.stamp(), row_h.to_bits(), header_h.to_bits(), own));
        if self.tops.found_for == found_for {
            return;
        }
        self.tops.tops.clear();
        self.tops.tops.reserve(shape.len() + 1);
        let mut top = 0.0;
        for n in 0..shape.len() {
            self.tops.tops.push(top);
            let row = source.row(shape.source(n));
            let kind = if row.kind == RowKind::Header { header_h } else { row_h };
            top += row.height.filter(|_| own).map_or(kind, |h| (h * self.scale).round());
        }
        self.tops.tops.push(top);
        self.tops.found_for = found_for;
    }

    /// Where row `n` starts (from the first row's top; `n` past the rows: their end).
    pub(crate) fn top_of(&self, n: usize) -> f32 {
        match self.tops.tops.as_slice() {
            [] => n as f32 * self.row_h(),
            tops => tops.get(n).or(tops.last()).copied().unwrap_or_default(),
        }
    }

    /// Row `n`'s height.
    pub(crate) fn height_of(&self, n: usize) -> f32 {
        self.top_of(n + 1) - self.top_of(n)
    }

    /// How far the rows below a folder opening or closing slide: the block's height (the
    /// rows that came, as laid out now; those that went, as their ghosts keep them, the ones
    /// past what they keep a row's height each).
    pub(crate) fn block_h(&self, unfold: &crate::tree::Unfold) -> f32 {
        if unfold.opening() {
            return self.top_of(unfold.at() + unfold.rows()) - self.top_of(unfold.at());
        }
        let kept: f32 = self.ghosts.iter().map(|g| self.ghost_h(g)).sum();
        let rest = unfold.rows().saturating_sub(self.ghosts.len());
        kept + rest as f32 * self.row_h()
    }

    /// A ghost row's height (physical pixels), as its row was laid out: its own, a title's or
    /// a row's.
    pub(crate) fn ghost_h(&self, ghost: &super::ghost::Ghost<K>) -> f32 {
        match ghost.height().filter(|_| self.look.own_heights) {
            Some(h) => (h * self.scale).round(),
            None if ghost.is_header() => self.header_h(),
            None => self.row_h(),
        }
    }

    /// The rows from `from` (from the first row's top) that fit in `height`, when rows differ
    /// in height (`None` when every row is one: a division says it).
    pub(crate) fn rows_within(&self, from: f32, height: f32) -> Option<usize> {
        if self.tops.tops.is_empty() {
            return None;
        }
        // Only the rows wholly inside: row `n` ends at top `n + 1`, so the tops reached
        // (`past`) end `past - 1` rows; the one cut at the bottom isn't counted.
        let past = self.tops.tops.partition_point(|&top| top <= from + height);
        Some(past.saturating_sub(1).saturating_sub(self.row_at(from)))
    }

    /// The row at `y` (from the first row's top): the one whose span holds it, or the last.
    pub(crate) fn row_at(&self, y: f32) -> usize {
        match self.tops.tops.as_slice() {
            [] => {
                let row_h = self.row_h();
                if row_h > 0.0 { (y.max(0.0) / row_h) as usize } else { 0 }
            }
            tops => tops.partition_point(|&top| top <= y).saturating_sub(1),
        }
    }
}

impl<K: Clone + Eq + std::hash::Hash> super::ListView<K> {
    /// How tall its rows are together, as drawn last (physical pixels): an owner scrolling
    /// them with more ([`super::ListLook::bar_by_owner`]) sums it with the rest.
    pub fn content_height(&self) -> f32 {
        self.content_h
    }
}
