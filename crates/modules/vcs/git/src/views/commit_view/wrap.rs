//! The changes' rows when lines wrap ([`ui_components::TextOptions::word_wrap`]): a code
//! line takes the rows `text_options::wrap_rows` gives it at the code's width (a hunk's
//! header stays one). Kept in the shared `ui_components::wrapped::WrappedRows`: at a new width
//! the rows are estimated from the lines' lengths (nothing read), and only the rows a paint
//! shows are wrapped for real, their parts' first columns kept ([`DiffWrap::settle_shown`]) — a
//! resize of a long diff never reads it again. Off, every row is one high and none of this is
//! made.

use std::ops::Range;

use ui_components::wrapped::{WrappedRows, estimate};

use super::*;

/// What the rows were made for: the changes (their reading's id), the columns.
type WrapKey = (u64, usize);

/// The changes' wrapped rows (see the module's doc).
#[derive(Debug, Default)]
pub(super) struct DiffWrap {
    key: Option<WrapKey>,
    /// The columns a row holds (0: not wrapping).
    pub(super) columns: usize,
    rows: WrappedRows,
    /// Each row's parts' first columns, once wrapped for real (empty: one part, from 0).
    starts: Vec<Vec<usize>>,
}

/// Code row `row`'s line (`None`: a hunk's header, one row).
fn line_of(diff: &FileDiff, row: usize) -> Option<&str> {
    let DiffRow::Line(h, l) = *diff.rows.get(row)? else { return None };
    Some(diff.hunks[h].lines[l].text.trim_end_matches(['\n', '\r']))
}

impl DiffWrap {
    /// Laid out again for `diff` at `columns` (0: off) when either changed: estimated, nothing
    /// read.
    pub(super) fn refresh(&mut self, diff: &FileDiff, columns: usize) {
        let key = (diff.id, columns);
        if self.key == Some(key) {
            return;
        }
        self.key = Some(key);
        self.columns = columns;
        self.starts.clear();
        if columns == 0 {
            self.rows.fill(std::iter::empty());
            return;
        }
        self.starts.resize(diff.rows.len(), Vec::new());
        self.rows.fill((0..diff.rows.len()).map(|row| match line_of(diff, row) {
            // Short enough for any tab: one row, not read.
            Some(line) if line.len() * 4 > columns => estimate(line.len(), columns),
            _ => (1, true),
        }));
    }

    /// The rows around screen row `top` (a view `screen` rows tall) wrapped for real before
    /// they're drawn, the row at the top kept: the screen rows the scroll moves by.
    pub(super) fn settle_shown(&mut self, diff: &FileDiff, (top, screen): (u32, u32)) -> i64 {
        if !self.on() {
            return 0;
        }
        let Self { rows, starts, columns, .. } = self;
        let (mut drawn, mut parts): (String, Vec<Range<usize>>) = (String::new(), Vec::new());
        rows.anchor((top, screen), |row| {
            let Some(line) = line_of(diff, row) else { return 1 };
            drawn.clear();
            for c in line.chars() {
                if c == '\t' {
                    drawn.push_str("    ");
                } else {
                    drawn.push(c);
                }
            }
            ui_components::text_options::wrap_rows(&drawn, (*columns, 4), &mut parts);
            if parts.len() > 1 {
                let column = |byte: usize| drawn[..byte].chars().count();
                starts[row] = parts.iter().map(|p| column(p.start)).collect();
            }
            parts.len() as u32
        })
    }

    /// Lines wrap now.
    pub(super) fn on(&self) -> bool {
        self.columns > 0 && !self.rows.is_empty()
    }

    /// Row `row`'s first screen row.
    pub(super) fn first(&self, row: usize) -> u32 {
        if !self.on() {
            return row as u32;
        }
        self.rows.first(row)
    }

    /// How many screen rows row `row` takes.
    pub(super) fn rows(&self, row: usize) -> u32 {
        if !self.on() {
            return 1;
        }
        self.rows.rows(row).max(1)
    }

    /// All the screen rows of `rows` rows.
    pub(super) fn total(&self, rows: usize) -> u32 {
        if self.on() { self.rows.total() } else { rows as u32 }
    }

    /// The row at screen row `screen`, and which of its parts.
    pub(super) fn at(&self, screen: u32) -> (usize, usize) {
        if !self.on() {
            return (screen as usize, 0);
        }
        let (row, k) = self.rows.at(screen);
        (row as usize, k as usize)
    }

    /// Row `row`'s parts' first columns, and where each ends (the last at `width`).
    pub(super) fn parts(&self, row: usize, width: usize) -> Vec<(usize, usize)> {
        let starts = self.starts.get(row).filter(|s| !s.is_empty());
        let Some(starts) = starts else { return vec![(0, width)] };
        starts
            .iter()
            .enumerate()
            .map(|(k, &from)| (from, starts.get(k + 1).copied().unwrap_or(width)))
            .collect()
    }
}
