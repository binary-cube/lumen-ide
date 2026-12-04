//! The comparison's layout: its columns' sizes kept, a separator dragged, the scroll clamped, the overview and its thumb.

use crate::*;

impl Compare {
    /// The project's sizes: the columns where they were last dragged in the project.
    pub(crate) fn take_sizes(&mut self, sizes: &workbench_model::LayoutSizes) {
        if let Some(at) = sizes.get(DIFF_SPLIT).filter(|a| *a > 0.0 && *a < 1.0) {
            self.split_diff = Some(at);
        }
        if let (Some(a), Some(b)) = (sizes.get(MERGE_LEFT), sizes.get(MERGE_RESULT))
            && 0.0 < a
            && a < b
            && b < 1.0
        {
            self.split_merge = Some([a, b]);
        }
        self.sizes = Some(sizes.clone());
    }

    /// The separators let go: their places kept in the project (its next comparisons, its
    /// next session).
    pub(crate) fn keep_splits(&self) {
        let Some(sizes) = &self.sizes else { return };
        let round = |v: f32| (v * 1000.0).round() / 1000.0;
        if let Some(at) = self.split_diff {
            sizes.set(DIFF_SPLIT, round(at));
        }
        if let Some([a, b]) = self.split_merge {
            sizes.set(MERGE_LEFT, round(a));
            sizes.set(MERGE_RESULT, round(b));
        }
    }

    /// Separator `i` dragged to `x`: the columns on both sides resize (each keeps a minimum).
    pub(crate) fn drag_separator(&mut self, i: usize, x: f32) {
        if self.columns_w <= 0.0 {
            return;
        }
        let min = (self.scale * 120.0 / self.columns_w).min(0.3);
        let at =
            (x - self.list.min_x() - i as f32 * self.gutter - self.gutter / 2.0) / self.columns_w;
        let mut ends = self.ends();
        let low = if i == 0 { 0.0 } else { ends[0] } + min;
        let high = if self.merge && i == 0 { ends[1] } else { 1.0 } - min;
        ends[i] = at.clamp(low, high.max(low));
        if self.merge {
            self.split_merge = Some(ends);
        } else {
            self.split_diff = Some(ends[0]);
        }
    }

    pub(crate) fn clamp_scroll(&mut self) {
        let max = (self.rows_height() - self.list.size.height + self.row_h).max(0.0);
        self.scroll = self.scroll.clamp(0.0, max);
        for across in &mut self.across {
            across.clamp();
        }
    }

    /// The overview's thumb: where the rows in view are along it.
    pub(crate) fn overview_thumb(&self) -> Rect {
        let content = self.rows_height().max(self.row_h).max(1.0);
        let o = self.overview;
        let top = self.scroll / content * o.size.height;
        let h = (self.list.size.height / content * o.size.height).min(o.size.height);
        Rect::new((o.min_x(), o.min_y() + top), (o.size.width, h))
    }

    /// The thumb's top at `y` (it held `grab` pixels below its top): the rows scrolled
    /// there.
    pub(crate) fn drag_overview(&mut self, y: f32, grab: f32) {
        let content = self.rows_height().max(self.row_h);
        let top = y - grab - self.overview.min_y();
        self.scroll = top / self.overview.size.height.max(1.0) * content;
        self.clamp_scroll();
    }

    /// The column (0 left, 1 result, 2 right) whose place holds `p`.
    pub(crate) fn column_at(&self, p: Point) -> Option<usize> {
        self.across.iter().position(|a| a.area.contains(p))
    }
}
