//! The editor's rows when lines wrap ([`ui_components::TextOptions::word_wrap`]): each shown
//! line takes the rows `text_options::wrap_rows` gives it at the text's width, over what
//! the collapsed regions leave ([`Folds`]). Kept as each line's display width (whatever the
//! view's width), its rows and its first row:
//! - a new text (or tab width) is measured in one pass over it, nothing copied;
//! - after edits, only the lines they touched are read again;
//! - a new width (a resize, a zoom) or new folds read **nothing**: a line wider than a row is
//!   estimated from its width (`ceil(width / columns)`), and wrapped for real only when it's
//!   shown ([`WrapRows::settle`], asked by the view for what it draws) — a resize of a long
//!   file costs a pass over numbers per frame, never a pass over its text.
//!
//! A row's line is found by a binary search, a line's row read. Off, the rows are the
//! folds' own and none of this is made.

use std::ops::Range;

use document::Document;

use crate::folding::Folds;

/// What the lines' widths hold for: the document and its tab width.
type WidthKey = (kernel::DocumentId, u32);

/// What the rows hold for besides the widths: the folds' generation, the columns a row
/// holds, the inlay hints shown (their list's identity: a new one counts the rows again).
type RowsKey = (u64, usize, usize);

/// The wrapped rows (see the module's doc).
#[derive(Debug, Default)]
pub(super) struct WrapRows {
    width_key: Option<WidthKey>,
    rows_key: Option<RowsKey>,
    /// The text's version and length the lines were measured for (another: its edits
    /// followed).
    version: Option<(u64, usize)>,
    /// Each document line's display columns.
    widths: Vec<u32>,
    /// Each document line's rows (0: hidden in a collapsed region), real or estimated, and its
    /// first row: the shared mechanism every wrapping view uses (`ui_components::wrapped`).
    rows: ui_components::wrapped::WrappedRows,
    /// The columns a row holds, the rows were made for.
    columns: usize,
    /// The inlay hints shown (sorted by offset): a line's count as room in it.
    hints: std::sync::Arc<[super::Inlay]>,
    /// Scratch, reused: a line's text, its hints' room, its parts.
    scratch: Scratch,
}

impl WrapRows {
    /// Made again for `doc`, `folds` and `columns` when one changed (see the module's doc).
    pub(super) fn refresh(
        &mut self,
        (doc, folds): (&Document, &Folds),
        (columns, hints): (usize, &std::sync::Arc<[super::Inlay]>),
    ) {
        let buffer = doc.buffer();
        let width_key = (doc.id(), doc.tab_width());
        let hints_id = std::sync::Arc::as_ptr(hints).cast::<()>() as usize;
        let rows_key = (folds.generation(), columns, hints_id);
        self.hints = std::sync::Arc::clone(hints);
        let version = (doc.version(), buffer.len());
        let same_widths = self.width_key == Some(width_key);
        let same_rows = self.rows_key == Some(rows_key);
        if same_widths && self.version == Some(version) && same_rows {
            return;
        }
        if !same_widths || self.version != Some(version) {
            let followed = same_widths
                && self.version.and_then(|(was, _)| doc.changes_since(was)).is_some_and(
                    |changes| self.follow((doc, folds), (columns, &changes, same_rows)),
                );
            if !followed {
                self.measure_widths(doc);
            }
            self.width_key = Some(width_key);
            self.version = Some(version);
            if followed && same_rows {
                return;
            }
        }
        self.estimate_all(doc, folds, columns);
        self.rows_key = Some(rows_key);
    }

    /// Lines `range` given their real rows (those still estimated: the view's, before it
    /// draws them, or the cursor's before it moves); `true` if a count changed.
    pub(super) fn settle(
        &mut self,
        (doc, folds): (&Document, &Folds),
        range: Range<usize>,
    ) -> bool {
        let Self { rows, scratch, widths, hints, columns, .. } = self;
        rows.settle(range, |line| {
            scratch.real_rows((doc, folds), (widths, hints), (line, *columns))
        })
    }

    /// The lines around a view's `top` row (`screen` rows tall) given their real rows, the line
    /// at the top kept where it is: the rows its scroll moves by.
    pub(super) fn anchor(
        &mut self,
        (doc, folds): (&Document, &Folds),
        (top, screen): (u32, u32),
    ) -> i64 {
        let Self { rows, scratch, widths, hints, columns, .. } = self;
        rows.anchor((top, screen), |line| {
            scratch.real_rows((doc, folds), (widths, hints), (line, *columns))
        })
    }

    /// Every line's rows at `columns` from what's known already (the widths, the folds, the
    /// hints): a line no wider than a row one, a wider one estimated (see the module's doc).
    fn estimate_all(&mut self, doc: &Document, folds: &Folds, columns: usize) {
        let buffer = doc.buffer();
        let hidden = folds.hidden_ranges();
        let mut next_hidden = 0;
        let mut next_hint = 0;
        self.columns = columns;
        let hints = &self.hints;
        let estimates = self.widths.iter().enumerate().map(|(line, &width)| {
            while hidden.get(next_hidden).is_some_and(|&(_, end)| (end as usize) < line) {
                next_hidden += 1;
            }
            let is_hidden = hidden
                .get(next_hidden)
                .is_some_and(|&(start, end)| (start as usize..=end as usize).contains(&line));
            if is_hidden {
                return (0, true);
            }
            // Its hints' room, counted in its width (hints are few: walked once, in order).
            let mut room = 0usize;
            if !hints.is_empty() {
                let (start, end) = (buffer.line_start(line), buffer.line_end(line));
                while hints.get(next_hint).is_some_and(|h| h.offset < start) {
                    next_hint += 1;
                }
                room = hints[next_hint..]
                    .iter()
                    .take_while(|h| h.offset <= end)
                    .map(super::Inlay::columns)
                    .sum();
            }
            ui_components::wrapped::estimate(width as usize + room, columns)
        });
        self.rows.fill(estimates);
    }

    /// Every line's width, in one pass over the text (nothing copied).
    fn measure_widths(&mut self, doc: &Document) {
        let tab = doc.tab_width().max(1) as usize;
        self.widths.clear();
        let mut columns = 0usize;
        for chunk in doc.buffer().chunks() {
            for (i, &b) in chunk.as_bytes().iter().enumerate() {
                match b {
                    b'\n' => {
                        self.widths.push(saturated(columns));
                        columns = 0;
                    }
                    b'\t' => columns += tab - columns % tab,
                    b'\r' => {}
                    0..0x80 => columns += 1,
                    // A continuation byte.
                    0x80..0xC0 => {}
                    _ => {
                        let c = chunk[i..].chars().next();
                        columns += c.map_or(1, ui_components::text_options::char_columns);
                    }
                }
            }
        }
        self.widths.push(saturated(columns));
    }

    /// One line's width read again.
    fn measure_line(&mut self, doc: &Document, line: usize) {
        doc.buffer().write_line_upto(line, super::SHOWN_LINE, &mut self.scratch.line);
        let tab = doc.tab_width().max(1) as usize;
        let mut columns = 0usize;
        for c in self.scratch.line.chars() {
            columns += if c == '\t' {
                tab - columns % tab
            } else {
                ui_components::text_options::char_columns(c)
            };
        }
        #[cfg(test)]
        {
            self.scratch.measured += 1;
        }
        if let Some(width) = self.widths.get_mut(line) {
            *width = saturated(columns);
        }
    }

    /// Lines `range` counted for real (an edit changed them).
    fn count(
        &mut self,
        (doc, folds): (&Document, &Folds),
        (columns, range): (usize, Range<usize>),
    ) {
        let Self { rows, scratch, widths, hints, .. } = self;
        rows.recount(range, |line| {
            scratch.real_rows((doc, folds), (widths, hints), (line, columns))
        });
    }

    /// The lines the edits replaced given room for the ones they wrote, those measured (and
    /// their rows counted when `rows_too`); `false` when that's most of the text (measured
    /// whole instead).
    fn follow(
        &mut self,
        (doc, folds): (&Document, &Folds),
        (columns, changes, rows_too): (usize, &[document::TextChange], bool),
    ) -> bool {
        let mut dirty: Vec<(usize, usize)> = Vec::with_capacity(changes.len());
        for c in changes {
            let (start, old_end, new_end) = (
                c.start_point.line.0 as usize,
                c.old_end_point.line.0 as usize,
                c.new_end_point.line.0 as usize,
            );
            if old_end < start || old_end >= self.widths.len() || new_end < start {
                return false;
            }
            // Its lines replaced by as many as it wrote (measured below).
            let wrote = new_end - start + 1;
            self.widths.splice(start..=old_end, std::iter::repeat_n(0, wrote));
            if rows_too {
                self.rows.splice(start..old_end + 1, wrote);
            }
            // What earlier edits touched, where it is now.
            let map = |l: usize, inside: usize| {
                if l < start {
                    l
                } else if l > old_end {
                    l + new_end - old_end
                } else {
                    inside
                }
            };
            for d in &mut dirty {
                let from = map(d.0, start);
                *d = (from, map(d.1, new_end).max(from));
            }
            dirty.push((start, new_end));
        }
        let lines = doc.buffer().line_count();
        if self.widths.len() != lines || (rows_too && self.rows.len() != lines) {
            return false;
        }
        let touched: usize = dirty.iter().map(|(a, b)| b.saturating_sub(*a) + 1).sum();
        if touched > lines / 2 + 1 {
            return false;
        }
        for (a, b) in dirty {
            let range = a..(b + 1).min(lines);
            for line in range.clone() {
                self.measure_line(doc, line);
            }
            if rows_too {
                self.count((doc, folds), (columns, range));
            }
        }
        true
    }

    /// How many rows line `line` takes (0: hidden).
    pub(super) fn rows(&self, line: u32) -> u32 {
        self.rows.rows(line as usize)
    }

    /// How many rows are shown.
    pub(super) fn total(&self) -> u32 {
        self.rows.total()
    }

    /// The first row of line `line` (a hidden one: its region's line's).
    pub(super) fn first_row(&self, folds: &Folds, line: u32) -> u32 {
        self.rows.first(folds.shown_line(line) as usize)
    }

    /// Row `row`'s line, and which of its rows it is (0: its first).
    pub(super) fn at(&self, row: u32) -> (u32, u32) {
        self.rows.at(row)
    }

    /// Line `line`'s rows are its real ones.
    #[cfg(test)]
    pub(super) fn exact(&self, line: usize) -> bool {
        self.rows.exact(line)
    }

    /// How many lines were read (measured or wrapped).
    #[cfg(test)]
    pub(super) fn measured(&self) -> usize {
        self.scratch.measured
    }
}

/// A line's text, its hints' room and its parts, reused from line to line.
#[derive(Debug, Default)]
struct Scratch {
    line: String,
    room: Vec<(usize, usize)>,
    parts: Vec<Range<usize>>,
    /// How many lines were read (the tests check a resize reads none, an edit its own).
    #[cfg(test)]
    measured: usize,
}

impl Scratch {
    /// Line `line`'s real rows at `columns`: none hidden in a folded region, one when it fits
    /// (with its hints' room), else read and wrapped.
    fn real_rows(
        &mut self,
        (doc, folds): (&Document, &Folds),
        (widths, hints): (&[u32], &[super::Inlay]),
        (line, columns): (usize, usize),
    ) -> u32 {
        if folds.is_hidden(line as u32) {
            return 0;
        }
        let buffer = doc.buffer();
        self.room.clear();
        let (start, end) = (buffer.line_start(line), buffer.line_end(line));
        let first = hints.partition_point(|h| h.offset < start);
        for hint in hints[first..].iter().take_while(|h| h.offset <= end) {
            self.room.push((hint.offset - start, hint.columns()));
        }
        let room: usize = self.room.iter().map(|(_, c)| c).sum();
        if widths.get(line).is_none_or(|&w| w as usize + room <= columns) {
            return 1;
        }
        let tab = doc.tab_width();
        buffer.write_line_upto(line, super::SHOWN_LINE, &mut self.line);
        let hang = super::rows::hang_of(&self.line, tab, columns);
        ui_components::text_options::wrap_rows_with(
            &self.line,
            ((columns, tab, hang), &self.room),
            &mut self.parts,
        );
        #[cfg(test)]
        {
            self.measured += 1;
        }
        self.parts.len() as u32
    }
}

/// A count of columns held in a `u32` (a line that wide is wide whatever it holds).
fn saturated(columns: usize) -> u32 {
    u32::try_from(columns).unwrap_or(u32::MAX)
}

#[cfg(test)]
#[path = "../../tests/unit/editor_view/wrap.rs"]
mod tests;
