//! Where each row shown starts, top to bottom. Rows are as high as the list says
//! (`ListLook::row_height`), titles as high as it says for them (`ListLook::header_height`):
//! while both are the same, row `n` starts at `n` rows — nothing kept, nothing walked; when
//! they differ, the rows' tops are summed once for the rows shown (their stamp) and found
//! again by halves.

use std::hash::Hash;

use super::{ListSource, ListView, RowKind, Shape};

/// The rows' tops (physical pixels from the first row's; one more than the rows: the end), for
/// the rows shown and the heights they were summed for.
#[derive(Debug, Default)]
pub(crate) struct Tops {
    found_for: Option<(u64, u32, u32)>,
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
        let (row_h, header_h) = (self.row_h(), self.header_h());
        if row_h == header_h {
            self.tops = Tops::default();
            return;
        }
        let found_for = Some((shape.stamp(), row_h.to_bits(), header_h.to_bits()));
        if self.tops.found_for == found_for {
            return;
        }
        self.tops.tops.clear();
        self.tops.tops.reserve(shape.len() + 1);
        let mut top = 0.0;
        for n in 0..shape.len() {
            self.tops.tops.push(top);
            let header = source.row(shape.source(n)).kind == RowKind::Header;
            top += if header { header_h } else { row_h };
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
