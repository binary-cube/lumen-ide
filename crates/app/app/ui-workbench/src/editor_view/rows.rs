//! The editor's rows: one per shown line, or, with word wrap on, as many as the line takes
//! at the text's width ([`WrapRows`]). Every place that turns a row into a line (the
//! frame, a click, the scroll, the cursor's row) asks here, so wrapped and unwrapped rows
//! are one thing: a line's part, from a byte to a byte ([`Seg`]).

use super::*;

/// The part of its line a row shows: bytes `from..to` of the line, whether it's the
/// line's first row (its number) and its last (what's after the text: a folded label, a
/// lens; else the wrap's mark at its end), and how many columns in it starts (a wrapped
/// line's later rows: under its text, at its indentation).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Seg {
    pub from: usize,
    pub to: usize,
    pub first: bool,
    pub last: bool,
    pub hang: usize,
}

/// The columns a wrapped line's later rows start in: its indentation (the text under its
/// first row's), never more than half the row.
pub(super) fn hang_of(line: &str, tab: u32, columns: usize) -> usize {
    indent_width(line, tab).unwrap_or(0).min(columns / 2)
}

impl Seg {
    /// The whole line (`len` bytes): its only row.
    pub fn whole(len: usize) -> Self {
        Self { from: 0, to: len, first: true, last: true, hang: 0 }
    }

    /// Whether the line's byte `at` shows on this row (a break belongs to the row after
    /// it; the line's end to its last row).
    pub fn holds(&self, at: usize) -> bool {
        self.from <= at && (at < self.to || (self.last && at == self.to))
    }
}

/// A cursor's move over the rows shown: from byte `head`, `rows` rows (down when positive),
/// at the place along the row it keeps (`goal`, in columns; `None`: where it is now).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RowMove {
    pub head: usize,
    pub goal: Option<usize>,
    pub rows: i64,
}

/// How many times the lines a cursor's move crosses are settled in a row (settling them moves
/// where it lands: looked at again, never for ever).
const CROSSING_PASSES: usize = 4;

impl EditorView {
    /// How text is shown (word wrap…): from now on, at the next frame.
    pub fn set_text_options(&mut self, options: &ui_components::TextOptions) {
        if self.wrap != options.word_wrap {
            self.wrap = options.word_wrap;
            if self.wrap {
                self.scroll_x = 0.0;
            }
        }
    }

    /// Lines wrap now (on, and the text's width known since a frame).
    pub fn wraps(&self) -> bool {
        self.wrap && self.wrap_columns > 0
    }

    /// The wrapped rows brought up to date (nothing when wrap is off or nothing changed).
    pub(super) fn refresh_rows(&mut self, doc: &Document, folds: &Folds) {
        if self.wraps() {
            self.wrap_rows.refresh((doc, folds), (self.wrap_columns, &self.inlays));
        }
    }

    /// The lines a view `height` tall shows at its scroll (and a screen's worth above and
    /// below, ready for a scroll) given their real rows, before they're drawn: a long file's
    /// lines estimated at a new width are wrapped only here, a few at a time
    /// (`ui_components::wrapped`). The line at the top stays where it is (one above it counted
    /// again moves the scroll with it, never the text under the eye) — unless the scrollbar's
    /// thumb is held: then it says where the view is.
    pub(super) fn settle_shown(
        &mut self,
        (doc, folds): (&Document, &Folds),
        (line_height, height): (f32, f32),
    ) {
        if !self.wraps() || line_height <= 0.0 {
            return;
        }
        let screen = (height / line_height).ceil() as u32 + 1;
        let top = (self.scroll_y / line_height).floor().max(0.0) as u32;
        let moved = self.wrap_rows.anchor((doc, folds), (top, screen));
        if moved != 0 && !self.vbar.is_dragging() {
            self.scroll_y += moved as f32 * line_height;
            self.clamp_scroll_y(doc, folds);
        }
    }

    /// Lines `range` given their real rows (a cursor about to move over them): `true` if a
    /// count changed.
    fn settle_lines(
        &mut self,
        (doc, folds): (&Document, &Folds),
        range: std::ops::Range<usize>,
    ) -> bool {
        self.wraps() && self.wrap_rows.settle((doc, folds), range)
    }

    /// How many rows are shown.
    pub(super) fn total_rows(&self, doc: &Document, folds: &Folds) -> u32 {
        if self.wraps() {
            self.wrap_rows.total()
        } else {
            folds.visible_rows(doc.buffer().line_count() as u32)
        }
    }

    /// Line `line`'s first row (a hidden one: its region's).
    pub(super) fn row_of_line(&self, folds: &Folds, line: u32) -> u32 {
        if self.wraps() { self.wrap_rows.first_row(folds, line) } else { folds.row_of(line) }
    }

    /// Row `row`'s line, and which of its rows it is.
    pub(super) fn row_at(&self, folds: &Folds, row: u32) -> (u32, u32) {
        if self.wraps() { self.wrap_rows.at(row) } else { (folds.line_of(row), 0) }
    }

    /// How many rows line `line` takes (1 unwrapped; a hidden one's region's line's).
    pub(super) fn rows_of_line(&self, folds: &Folds, line: u32) -> u32 {
        if !self.wraps() {
            return 1;
        }
        self.wrap_rows.rows(folds.shown_line(line)).max(1)
    }

    /// Row `row`'s line.
    pub(super) fn line_of_row(&self, folds: &Folds, row: u32) -> u32 {
        self.row_at(folds, row).0
    }

    /// The `k`th part of `line` (in `self.line`, loaded): the whole line when it doesn't
    /// wrap.
    pub(super) fn seg_of(&mut self, doc: &Document, k: u32) -> Seg {
        if !self.wraps() {
            return Seg::whole(self.line_full);
        }
        self.wrap_loaded(doc);
        let parts = &self.wrap_parts;
        let k = (k as usize).min(parts.len().saturating_sub(1));
        let hang = if k == 0 { 0 } else { self.wrap_hang };
        parts.get(k).map_or(Seg::whole(self.line.len()), |r| Seg {
            from: r.start,
            to: r.end,
            first: k == 0,
            last: k + 1 >= parts.len(),
            hang,
        })
    }

    /// The loaded line's parts, wrapped once for it (its rows asked again and again —
    /// each row of a long line drawn, the cursor's row found — read them, never rewrap).
    fn wrap_loaded(&mut self, doc: &Document) {
        let Some((id, version, line)) = self.loaded else { return };
        // The hints shown in it count too (a new list: its rows again).
        let key = (id, version, line, self.wrap_columns, doc.tab_width());
        let same_hints =
            self.wrap_parts_hints.as_ref().is_some_and(|h| Arc::ptr_eq(h, &self.inlays));
        if self.wrap_parts_for == Some(key) && same_hints {
            return;
        }
        let tab = doc.tab_width();
        self.wrap_hang = hang_of(&self.line, tab, self.wrap_columns);
        ui_components::text_options::wrap_rows_with(
            &self.line,
            ((self.wrap_columns, tab, self.wrap_hang), &self.line_inlays),
            &mut self.wrap_parts,
        );
        self.wrap_parts_for = Some(key);
        self.wrap_parts_hints = Some(Arc::clone(&self.inlays));
    }

    /// The row (and its part) the byte `offset` of `doc` shows on.
    pub(super) fn row_of_offset(
        &mut self,
        doc: &Document,
        folds: &Folds,
        offset: usize,
    ) -> (u32, Seg) {
        let buffer = doc.buffer();
        let line = buffer.line_of(offset);
        // Its line's real rows (an estimate would put its later parts on the next line's).
        self.settle_lines((doc, folds), line..line + 1);
        let first = self.row_of_line(folds, line as u32);
        if !self.wraps() {
            return (first, Seg::whole(buffer.line_len(line)));
        }
        self.load_line(doc, line);
        let at = offset - buffer.line_start(line);
        self.wrap_loaded(doc);
        // The part holding it: the last one starting at or before it (a break belongs to
        // the row after it).
        let k = self.wrap_parts.partition_point(|p| p.start <= at).saturating_sub(1) as u32;
        (first + k, self.seg_of(doc, k))
    }

    /// Visible row `i`'s place among the frame's rows, for the byte `offset` (its line
    /// loaded in `self.line`): the frame's row showing it.
    pub(super) fn visible_row_of(&self, line: usize, at: usize) -> Option<usize> {
        let first = self.lines.partition_point(|&l| (l as usize) < line);
        (first..self.lines.len())
            .take_while(|&i| self.lines[i] as usize == line)
            .find(|&i| self.segs.get(i).is_some_and(|s| s.holds(at)))
    }

    /// The frame's rows, `first_row` on (`count` of them at most): their lines in
    /// `self.lines`, their parts in `self.segs`.
    pub(super) fn fill_rows(
        &mut self,
        (doc, folds): (&Document, &Folds),
        (first_row, count): (u32, u32),
    ) {
        self.lines.clear();
        self.segs.clear();
        let end = (first_row + count).min(self.total_rows(doc, folds));
        let mut loaded: Option<u32> = None;
        for row in first_row..end {
            let (line, k) = self.row_at(folds, row);
            if loaded != Some(line) {
                self.load_line(doc, line as usize);
                loaded = Some(line);
            }
            let seg = self.seg_of(doc, k);
            self.lines.push(line);
            self.segs.push(seg);
        }
    }

    /// Visible row `i`'s part (the whole line when there's none).
    pub(super) fn seg(&self, i: usize) -> Seg {
        self.segs.get(i).copied().unwrap_or(Seg {
            from: 0,
            to: usize::MAX,
            first: true,
            last: true,
            hang: 0,
        })
    }

    /// Visible row `i` loaded: its line in `self.line` (and its inlays), the row's part of
    /// it as shown (tabs expanded) in `self.display`; returns where that part starts in the
    /// whole line's display (its bytes before it are left out).
    pub(super) fn load_row(&mut self, doc: &Document, i: usize, max_columns: usize) -> usize {
        let line = self.lines[i] as usize;
        self.load_line(doc, line);
        self.reload_row_display(doc, i, max_columns)
    }

    /// Visible row `i`'s part as shown, from the line already in `self.line` (masked, a
    /// secret's marks): as [`Self::load_row`].
    pub(super) fn reload_row_display(
        &mut self,
        doc: &Document,
        i: usize,
        max_columns: usize,
    ) -> usize {
        let tab = doc.tab_width();
        let seg = self.seg(i);
        let whole = seg.from == 0 && seg.last;
        // A window's columns counted from where it starts.
        let columns = if whole { max_columns.saturating_sub(self.line_lead) } else { usize::MAX };
        expand_tabs_with(&self.line, (columns, tab, &self.line_inlays), &mut self.display);
        if whole {
            return 0;
        }
        let to = seg.to.min(self.line.len());
        let base = source_to_display_with((&self.line, seg.from), (tab, &self.line_inlays));
        let end = if seg.last {
            self.display.len()
        } else {
            source_to_display_with((&self.line, to), (tab, &self.line_inlays))
        };
        self.display.truncate(end.min(self.display.len()));
        self.display.drain(..base.min(self.display.len()));
        base
    }

    /// Where a cursor at `head` goes moved `rows` rows (down when positive) while lines
    /// wrap: the row that far, at the same place along it (`goal`: that place, in columns
    /// from the row's start, kept from the first move); past the first or the last row, the
    /// text's start or end. Returns the byte and the place kept.
    pub fn moved_by_rows(
        &mut self,
        (doc, folds): (&Document, &Folds),
        (text, palette): (&mut TextSystem, &Palette),
        RowMove { head, goal, rows }: RowMove,
    ) -> (usize, usize) {
        let advance = self.layout(text, doc, palette).advance.max(1.0);
        self.refresh_rows(doc, folds);
        let buffer = doc.buffer();
        let line = buffer.line_of(head);
        // The lines it crosses given their real rows first (estimated ones would put it on
        // the wrong row): settling one may move the rest, so looked at again.
        for _ in 0..CROSSING_PASSES {
            let (row, _) = self.row_of_offset(doc, folds, head);
            let target =
                (i64::from(row) + rows).clamp(0, i64::from(self.total_rows(doc, folds)).max(1) - 1);
            let (to, _) = self.row_at(folds, target as u32);
            let (a, b) = (line.min(to as usize), line.max(to as usize));
            if !self.settle_lines((doc, folds), a..b + 1) {
                break;
            }
        }
        let (row, seg) = self.row_of_offset(doc, folds, head);
        self.load_line(doc, line);
        // The place on screen (its row's hang counted): a row that hangs in keeps it.
        let goal = goal.unwrap_or_else(|| {
            let x = self.x_in_row(text, doc, (seg, head - buffer.line_start(line)));
            (x / advance).round() as usize + seg.hang
        });
        let target = i64::from(row) + rows;
        let total = i64::from(self.total_rows(doc, folds));
        if target < 0 {
            return (0, goal);
        }
        if target >= total {
            return (buffer.len(), goal);
        }
        let (line, k) = self.row_at(folds, target as u32);
        self.load_line(doc, line as usize);
        let seg = self.seg_of(doc, k);
        let along = goal.saturating_sub(seg.hang) as f32 * advance;
        let at = self.byte_in_row((text, palette), doc, (seg, along));
        (buffer.line_start(line as usize) + at, goal)
    }

    /// While lines wrap, where Home / End go from `head` on its row: the row's start, and
    /// the last place before its end (the row after it starts at the end) — `None` on a
    /// line's only row, or where the line's own start or end is meant (its first row's
    /// Home, its last row's End, a second press).
    pub fn row_home_end(
        &mut self,
        (doc, folds): (&Document, &Folds),
        (head, end): (usize, bool),
    ) -> Option<usize> {
        if !self.wraps() {
            return None;
        }
        self.refresh_rows(doc, folds);
        let (_, seg) = self.row_of_offset(doc, folds, head);
        let start = doc.buffer().line_start(doc.buffer().line_of(head));
        let target = if end {
            if seg.last {
                return None;
            }
            let before =
                self.line[..seg.to].char_indices().next_back().map_or(seg.from, |(i, _)| i);
            start + before
        } else {
            if seg.first {
                return None;
            }
            start + seg.from
        };
        (target != head).then_some(target)
    }

    /// The `k`th line the last frame told a screen reader (a wrapped line once).
    pub fn told_line(&self, k: usize) -> Option<u32> {
        let mut told = None;
        let mut count = 0;
        for &line in &self.lines {
            if told != Some(line) {
                if count == k {
                    return Some(line);
                }
                told = Some(line);
                count += 1;
            }
        }
        None
    }
}
