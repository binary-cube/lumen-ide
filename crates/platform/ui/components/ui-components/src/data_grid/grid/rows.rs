//! The rows the grid shows: asked of its source as the range moves, followed as the data changes, found by position.

use super::*;

impl<S: GridSource> DataGrid<S> {
    /// The source's news: `true` if something changed (drawn again).
    pub fn poll(&mut self) -> bool {
        let changed = self.source.poll();
        if changed {
            self.sync_columns();
            self.changed_data();
            self.follow_whole();
        }
        let loading = self.source.status() == SourceStatus::Loading;
        match (loading, self.loading_since) {
            (true, None) => self.loading_since = Some(kernel::time::now()),
            (false, Some(_)) => self.loading_since = None,
            _ => {}
        }
        changed
    }

    /// Reading something (a loader turns).
    pub fn is_loading(&self) -> bool {
        self.source.status() == SourceStatus::Loading
    }

    /// The columns changed (another structure): a new layout, unless they're the same.
    pub(super) fn sync_columns(&mut self) {
        let names: Vec<String> = self.source.columns().iter().map(|c| c.name.clone()).collect();
        let keyed: Vec<bool> = self.source.columns().iter().map(|c| c.key).collect();
        let before = std::mem::replace(&mut self.keyed, keyed);
        if self.layout.same_columns(&names) {
            // The same columns, a key found since (the structure read after the rows): its
            // width fitted again, with room for the key's mark.
            if before.len() == self.keyed.len() {
                for col in (0..self.keyed.len()).filter(|&c| self.keyed[c] && !before[c]) {
                    self.layout.unmeasure(col);
                    self.measure = true;
                }
            }
            return;
        }
        let kept = (!self.layout.is_empty()).then(|| self.layout.save());
        self.layout = ColumnLayout::new(&names);
        if let Some(saved) = self.pending_layout.take() {
            self.apply_saved(&saved);
        } else if let Some(kept) = kept {
            self.layout.restore(&kept);
        }
        self.measure = true;
        self.selection.clear();
    }

    /// Rows came or went: what's derived from them is worked out again.
    pub(super) fn changed_data(&mut self) {
        self.find.stale = true;
        self.aggregates = None;
        self.measure |= (0..self.layout.len()).any(|c| !self.layout.is_measured(c));
    }

    /// Another page, size or order: the view starts at its top.
    pub(super) fn changed_rows(&mut self) {
        self.selection.clear();
        self.changed_data();
    }

    pub(super) fn query_changed(&mut self) {
        self.layout_touched();
        self.paging.first();
        self.scroll_y = 0.0;
        self.end = None;
        self.changed_rows();
    }

    /// The page's rows, as far as known: total counted, the rows left of it; else a whole
    /// page, up to the first the source said isn't there.
    pub(in crate::data_grid) fn page_rows(&self) -> u64 {
        let total = self.source.total();
        let known = total.known();
        let loaded = match total.approximate().or(total.at_least()) {
            Some(n) => n,
            None => self.end.unwrap_or_else(|| self.paging.start + 200),
        };
        let mut rows = self.paging.rows(known, loaded);
        if let Some(end) = self.end {
            rows = rows.min(end.saturating_sub(self.paging.start));
        }
        rows
    }

    /// The rows shown: the page's, then the new ones (not submitted yet).
    pub(in crate::data_grid) fn shown_rows(&self) -> u64 {
        self.page_rows() + self.new_rows.len() as u64
    }

    /// The source's row at place `i` of those shown (past the page's: a new row's id).
    pub(in crate::data_grid) fn row_at(&self, i: u64) -> u64 {
        let rows = self.page_rows();
        if i < rows {
            self.paging.start + i
        } else {
            self.new_rows
                .get((i - rows) as usize)
                .copied()
                .unwrap_or(super::super::source::NEW_ROWS)
        }
    }

    /// The source's row at place `place` of those shown (a selection's), for a view.
    pub fn row_of(&self, place: u64) -> u64 {
        self.row_at(place)
    }

    /// The source's column shown at place `pos` (a selection's), for a view.
    pub fn source_column(&self, pos: usize) -> Option<usize> {
        self.layout.visible().get(pos).copied()
    }

    /// The new rows as the source has them now (at each paint and after an edit).
    pub(in crate::data_grid) fn sync_new_rows(&mut self) {
        self.new_rows = self.source.new_rows();
    }

    /// The rows in view (the page's places), and asks the source for them (a screen more
    /// on each side) when that changed.
    pub(in crate::data_grid) fn request_visible(&mut self, body_h: f32) {
        let rows = self.page_rows();
        let row_h = self.geometry.row_h.max(1.0);
        let first = (self.scroll_y / row_h).floor().max(0.0) as u64;
        let count = (body_h / row_h).ceil() as u64 + 1;
        let from = first.saturating_sub(count);
        // All rows, total not known: a little past what's known, to find where they end.
        let to = if self.paging.size.is_none() && self.source.total().known().is_none() {
            first + count * 2
        } else {
            (first + count * 2).min(rows)
        };
        let range = self.paging.start + from..self.paging.start + to.max(from);
        let asked = Some((self.query.clone(), range.clone()));
        if self.requested != asked {
            self.source.request(&self.query, range);
            self.requested = asked;
        }
    }

    /// Notes rows the source says aren't there (where the page ends).
    pub(in crate::data_grid) fn note_missing(&mut self, row: u64) {
        if self.end.is_none_or(|e| row < e) && self.source.row_state(row) == RowState::Missing {
            self.end = Some(row);
        }
    }

    /// The selection's figures worked out again (its values changed).
    pub(in crate::data_grid) fn aggregates_stale(&mut self) {
        self.aggregates = None;
    }
}
