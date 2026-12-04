//! A long line made ready to draw once, not at every frame: its text with the tabs as four
//! spaces, the rows it wraps into, its pieces' colors and where every `STEP`-th column starts.
//! A line of megabytes (a minified file, a dump) was copied, wrapped and colored whole for
//! each frame and each column (110-330 ms a frame, plan 107i); kept here, a frame draws only
//! the rows and the columns in view.
//!
//! What's kept holds while the rows (their generation), the wrap's columns, the file's kind
//! and the palette stay the same; anything else lets all of it go. Only lines past [`LONG`]
//! are kept: a short line costs less to make again than to keep.

use std::collections::HashMap;
use std::ops::Range;

use kernel::Rgba;
use ui_components::Palette;

/// Lines at least this long (bytes) are made ready once and kept.
pub(crate) const LONG: usize = 1024;

/// At most this many lines kept: past it, all are let go (made again as they're drawn).
const MOST: usize = 256;

/// The columns between two places noted in [`Prepared::columns_at`].
pub(crate) const STEP: usize = 1024;

/// A line ready to draw.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Prepared {
    /// The line, its tabs four spaces.
    pub text: String,
    /// Its rows (bytes of `text`): one, or the parts it wraps into.
    pub parts: Vec<Range<usize>>,
    /// Its pieces (bytes of `text`) in order, with their colors.
    pub runs: Vec<(Range<usize>, Rgba)>,
    /// Where column `k * STEP` starts in `text` (bytes), for every `k` the line reaches.
    pub columns_at: Vec<usize>,
}

impl Prepared {
    /// `raw` made ready: wrapped at `wrap` columns (0: not wrapped), colored for `extension`.
    pub fn new(raw: &str, (wrap, extension, palette): (usize, &str, &Palette)) -> Self {
        let text = raw.replace('\t', "    ");
        let mut parts = Vec::new();
        if wrap > 0 {
            ui_components::text_options::wrap_rows(&text, (wrap, 4), &mut parts);
        } else {
            parts.push(0..text.len());
        }
        let runs = ui_components::code_tokens::run_ranges(&text, extension, palette);
        let mut columns_at = vec![0];
        let mut columns = 0usize;
        for (at, c) in text.char_indices() {
            if columns >= STEP * columns_at.len() {
                columns_at.push(at);
            }
            columns += ui_components::text_options::char_columns(c);
        }
        Self { text, parts, runs, columns_at }
    }

    /// Where drawing starts for a view scrolled `columns` across: the byte and the column of
    /// the last noted place at or before it.
    pub fn start_for(&self, columns: usize) -> (usize, usize) {
        let k = (columns / STEP).min(self.columns_at.len().saturating_sub(1));
        (self.columns_at.get(k).copied().unwrap_or(0), k * STEP)
    }
}

/// What the kept lines were made for: the rows' generation, the wrap's columns, the file's
/// kind, the palette.
type LinesKey = (u64, [usize; 3], String, Palette);

/// The long lines kept, by column (0 left, 1 result, 2 right) and line.
#[derive(Debug, Default)]
pub(crate) struct Lines {
    key: Option<LinesKey>,
    kept: HashMap<(usize, usize), Prepared>,
    /// A long changed line's difference with its other side (bytes of each raw line), by row.
    inline: HashMap<usize, (Range<usize>, Range<usize>)>,
}

impl Lines {
    /// Everything kept is let go unless it was made for `key`.
    pub fn follow(&mut self, key: LinesKey) {
        if self.key.as_ref() != Some(&key) {
            self.kept.clear();
            self.inline.clear();
            self.key = Some(key);
        }
    }

    /// Line `line` of column `which`, made ready by `make` the first time.
    pub fn get(
        &mut self,
        (which, line): (usize, usize),
        make: impl FnOnce() -> Prepared,
    ) -> &Prepared {
        if self.kept.len() >= MOST && !self.kept.contains_key(&(which, line)) {
            self.kept.clear();
        }
        self.kept.entry((which, line)).or_insert_with(make)
    }

    /// Row `row`'s difference within its line, worked out by `make` the first time.
    pub fn inline(
        &mut self,
        row: usize,
        make: impl FnOnce() -> (Range<usize>, Range<usize>),
    ) -> (Range<usize>, Range<usize>) {
        if self.inline.len() >= MOST && !self.inline.contains_key(&row) {
            self.inline.clear();
        }
        self.inline.entry(row).or_insert_with(make).clone()
    }
}

#[cfg(test)]
#[path = "../../tests/unit/views/lines.rs"]
mod tests;
