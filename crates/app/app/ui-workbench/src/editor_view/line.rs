//! The line being drawn or measured, as read: whole (up to [`SHOWN_LINE`]), or a long one's
//! window following the horizontal scroll; where a byte of it stands (its x).
//!
//! A long line's window is placed by characters: the columns before it are its characters
//! (a tab, a wide character, a hint before it count as one), its own tabs expanded from where
//! it starts. The scroll's range counts the line's characters too, so its text, its carets
//! and a click agree; only a line with tabs or wide characters is drawn a little off where
//! the window steps on.

use super::*;

impl EditorView {
    /// Line `line` of `doc` into `self.line`, its inlays into `self.line_inlays`: whole, or
    /// a long one's window holding the scrolled-to column.
    pub(super) fn load_line(&mut self, doc: &Document, line: usize) {
        let advance = self.layout.map_or(1.0, |l| l.advance.max(1.0));
        let column = (self.scroll_x.max(0.0) / advance) as usize;
        self.load_window(doc, (line, column));
    }

    /// Whether the loaded line is shown through a window (unwrapped, longer than
    /// [`SHOWN_LINE`]): its bytes and columns counted from where the window starts.
    pub(super) fn windowed(&self) -> bool {
        !self.wraps() && self.line_full > SHOWN_LINE
    }

    /// The x where the loaded line's window starts (0 for a whole line).
    pub(super) fn lead_x(&self) -> f32 {
        self.line_lead as f32 * self.layout.map_or(0.0, |l| l.advance)
    }

    /// Line `line` of `doc` into `self.line`: whole (up to [`SHOWN_LINE`]), or, unwrapped and
    /// longer, the window of it holding `column` ([`WINDOW_STEP`]).
    pub(super) fn load_window(&mut self, doc: &Document, (line, column): (usize, usize)) {
        let buffer = doc.buffer();
        let (start, end) = (buffer.line_start(line), buffer.line_end(line));
        self.line_full = end - start;
        if self.windowed() {
            let wanted = column / WINDOW_STEP * WINDOW_STEP;
            let from = buffer.char_offset(start, (wanted, end));
            let to = buffer.floor_char_boundary((from + SHOWN_LINE).min(end));
            buffer.write_slice(from..to, &mut self.line);
            self.line_from = from - start;
            self.line_lead = buffer.char_count(start..from);
            self.line_cut = to < end;
        } else {
            self.line_cut = buffer.write_line_upto(line, SHOWN_LINE, &mut self.line);
            self.line_from = 0;
            self.line_lead = 0;
        }
        self.loaded = Some((doc.id(), doc.version(), line));
        self.line_inlays.clear();
        if self.inlays.is_empty() {
            return;
        }
        let start = start + self.line_from;
        let end = start + self.line.len();
        let first = self.inlays.partition_point(|i| i.offset < start);
        for inlay in self.inlays[first..].iter().take_while(|i| i.offset <= end) {
            self.line_inlays.push((inlay.offset - start, inlay.columns()));
        }
    }

    /// The x of byte `col` of the loaded line, from the start of its row `seg`.
    pub(super) fn x_in_row(
        &mut self,
        text: &mut TextSystem,
        doc: &Document,
        (seg, col): (Seg, usize),
    ) -> f32 {
        let x = self.x_in_line(text, doc, col);
        if seg.from == 0 { x } else { x - self.x_in_line(text, doc, seg.from) }
    }

    /// The x position (from the start of the text) of byte `col` of the loaded line. Shaped
    /// up to a step of [`X_STEP`] columns past it (from the shaping cache: the whole line for
    /// an ordinary one, not a new prefix per column), so a caret on a minified file's one long
    /// line doesn't shape it whole on every frame.
    pub(super) fn x_in_line(&mut self, text: &mut TextSystem, doc: &Document, col: usize) -> f32 {
        // A long line: placed from the window starting at its column's step (a far one's
        // glyphs drift from their columns, see [`WINDOW_STEP`]), read if it isn't that one.
        if self.windowed()
            && let Some((_, _, line)) = self.loaded
        {
            let start = doc.buffer().line_start(line);
            let column = doc.buffer().char_count(start..start + col);
            if column / WINDOW_STEP * WINDOW_STEP != self.line_lead {
                self.load_window(doc, (line, column));
            }
        }
        let lead = self.lead_x();
        let col = col.saturating_sub(self.line_from).min(self.line.len());
        let tab = doc.tab_width();
        let disp = source_to_display_with((&self.line, col), (tab, &self.line_inlays));
        if disp == 0 {
            return lead;
        }
        // A display byte's columns are at most its offset: this many hold it, and a few more
        // (a ligature across it shaped whole).
        let columns = ((disp + 8) / X_STEP + 1) * X_STEP;
        expand_tabs_with(&self.line, (columns, tab, &self.line_inlays), &mut self.display);
        let font = Font::new(self.font_family.clone(), self.font_size_px);
        lead + text.shape_line(&self.display, &font).x_at(disp)
    }
}
