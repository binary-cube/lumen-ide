//! What a table source reads in the background: its structure, its count, its pages of rows in blocks.

use super::*;

impl TableSource {
    pub(super) fn ask_structure(&mut self) {
        match self.repo.structure() {
            Fetch::Ready(structure) => self.take_structure(structure),
            Fetch::Pending => {}
            Fetch::Failed(e) => self.error = Some(message(&e)),
        }
    }

    pub(super) fn take_structure(&mut self, structure: Arc<Structure>) {
        let columns = grid_columns(&structure);
        if columns != self.columns {
            self.columns = columns;
            for block in self.blocks.values_mut() {
                block.at = positions(&self.columns, &block.rows);
            }
        }
        self.structure = Some(structure);
        self.news = true;
    }

    /// The total, asked unless the table is huge (then its estimate, until asked).
    pub(super) fn ask_count(&mut self, forced: bool) {
        if (self.count_asked || self.cancelled) && !forced {
            return;
        }
        let huge = self.filter.is_none() && self.estimate.is_some_and(|n| n > COUNT_ON_REQUEST);
        if huge && !forced {
            self.total = Total::Estimate(self.estimate.unwrap_or(0));
            return;
        }
        self.count_asked = true;
        let fetch = self.repo.count(self.filter.as_ref());
        self.take_count(fetch);
    }

    pub(super) fn take_count(&mut self, fetch: Fetch<u64>) {
        match fetch {
            Fetch::Ready(n) => self.total = Total::Known(n),
            Fetch::Pending => {
                if !matches!(self.total, Total::Known(_)) {
                    self.total = match self.estimate.filter(|_| self.filter.is_none()) {
                        Some(n) => Total::Estimate(n),
                        None => Total::Pending,
                    };
                }
            }
            Fetch::Failed(e) => {
                self.total = Total::Unknown;
                if e != DbError::Cancelled {
                    self.error = Some(message(&e));
                }
            }
        }
    }

    pub(super) fn page(&self, block: u64) -> Page {
        Page {
            offset: block * u64::from(self.block),
            limit: self.block,
            order: self.order.clone(),
            filter: self.filter.clone(),
        }
    }

    /// The first block of the wanted rows not here: asked (one at a time); those the
    /// repository has cached come at once, and the next is looked at.
    pub(super) fn ask_rows(&mut self) {
        if self.asked.is_some() || self.wanted.is_empty() || self.cancelled {
            return;
        }
        let size = u64::from(self.block);
        let (first, last) = (self.wanted.start / size, (self.wanted.end - 1) / size);
        for block in first..=last {
            if self.blocks.contains_key(&block)
                || self.failed.as_ref().is_some_and(|(b, _)| *b == block)
            {
                continue;
            }
            // Past the end: nothing to ask.
            if self.total.known().is_some_and(|t| block * size >= t && t > 0) {
                break;
            }
            let page = self.page(block);
            match self.repo.page(&page) {
                Fetch::Ready(rows) => self.take_block(block, rows),
                Fetch::Pending => {
                    self.asked = Some(block);
                    return;
                }
                Fetch::Failed(e) => {
                    if e != DbError::Cancelled {
                        self.error = Some(message(&e));
                        self.failed = Some((block, e));
                    }
                    return;
                }
            }
        }
    }

    pub(super) fn take_block(&mut self, block: u64, rows: Arc<Rows>) {
        let size = u64::from(self.block);
        // A short block: the rows end there (the total is known without counting).
        if (rows.len() as u64) < size && !matches!(self.total, Total::Known(_)) {
            self.total = Total::Known(block * size + rows.len() as u64);
        }
        let at = positions(&self.columns, &rows);
        self.blocks.insert(block, Block { rows, at });
        // Only what's near the rows wanted is kept (the repository has the rest).
        let (first, last) = (self.wanted.start / size, self.wanted.end.saturating_sub(1) / size);
        self.blocks.retain(|b, _| *b + 1 >= first && *b <= last + 1);
        self.news = true;
    }

    /// Everything known let go (a refresh, a commit): read again.
    pub(super) fn reset(&mut self) {
        self.blocks.clear();
        self.asked = None;
        self.failed = None;
        self.count_asked = false;
        if !matches!(self.total, Total::Estimate(_)) {
            self.total = Total::Pending;
        }
        self.error = None;
        self.news = true;
    }

    pub(super) fn block_of(&self, row: u64) -> (u64, usize) {
        let size = u64::from(self.block);
        (row / size, (row % size) as usize)
    }
}
