//! The grid's layout kept and given back: its columns' widths and order, saved and restored with what changed.

use super::*;

impl<S: GridSource> DataGrid<S> {
    /// The columns' layout, the order, the filter and the page size chosen: what's kept
    /// for the table.
    pub fn saved_layout(&self) -> SavedLayout {
        let mut saved = self.layout.save();
        saved.sort = self.query.sort.clone();
        saved.filter = self.query.filter.as_ref().map(where_text).unwrap_or_default();
        saved.page = self.page_chosen.then_some(self.paging.size);
        saved
    }

    /// Changes whenever [`Self::saved_layout`] may have (a resize, a move, a column
    /// hidden, another order, filter or page size).
    pub fn layout_version(&self) -> u64 {
        self.layout_version
    }

    pub(in crate::data_grid) fn layout_touched(&mut self) {
        self.layout_version += 1;
    }

    /// A kept layout, put back once the columns are known (now if they are): what names
    /// columns the table no longer has is ignored (a filter not understood any more is
    /// dropped).
    pub fn restore_layout(&mut self, saved: SavedLayout) {
        if let Some(page) = saved.page {
            self.page_chosen = true;
            self.set_page_size(page);
        }
        if self.layout.is_empty() {
            self.pending_layout = Some(saved);
        } else {
            self.apply_saved(&saved);
        }
    }

    /// A kept layout put back over the known columns.
    pub(super) fn apply_saved(&mut self, saved: &SavedLayout) {
        self.layout.restore(saved);
        let columns = self.source.columns().to_vec();
        let known = |name: &str| columns.iter().any(|c| c.name == name);
        let sort: Vec<SortKey> = saved.sort.iter().filter(|k| known(&k.column)).cloned().collect();
        let filter = parse_where(&saved.filter, &columns).ok().flatten();
        let caps = self.source.capabilities();
        let sort = if caps.sort { sort } else { Vec::new() };
        let filter = if caps.filter { filter } else { None };
        if sort != self.query.sort || filter != self.query.filter {
            self.order_input.set_text(&order_text(&sort));
            self.where_input.set_text(&filter.as_ref().map(where_text).unwrap_or_default());
            self.query.sort = sort;
            self.query.filter = filter;
            self.query_changed();
        }
    }
}
