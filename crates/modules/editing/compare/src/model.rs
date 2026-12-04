//! What a comparison holds and works out: its rows and sides, the hits, the merge being resolved, the columns and the grid it lays out.

use super::*;
use ui_components::FileView;

/// A displayed row: the left, result and right lines (or empty, for alignment)
/// and the difference it belongs to.
#[derive(Debug, Clone, Default)]
pub(crate) struct Row {
    pub(crate) left: Option<usize>,
    pub(crate) result: Option<String>,
    pub(crate) right: Option<usize>,
    pub(crate) change: Option<usize>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Side {
    Left,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Hit {
    Mode(bool),
    Target(Side),
    AllLeft,
    AllRight,
    Prev,
    Next,
    Pick(usize, Pick),
    /// Resolving: the result written by hand, or back to the choices.
    ByHand,
    /// A difference's rows: it becomes the current one.
    Select(usize),
    Overview,
    /// Composing: the result saved into the file being written to.
    Save,
}

/// The keys of the columns' places (fractions of their width) in the project's sizes
/// ([`workbench_model::LayoutSizes`]): where the left column ends comparing, where the left
/// and the result columns end composing.
pub const DIFF_SPLIT: &str = "compare.diff";
pub const MERGE_LEFT: &str = "compare.merge-left";
pub const MERGE_RESULT: &str = "compare.merge-result";

#[derive(Debug, Default)]
pub(crate) struct Compare {
    pub(crate) left_path: PathBuf,
    pub(crate) right_path: PathBuf,
    /// Shown instead of the file names (e.g. `A.php · HEAD`).
    pub(crate) labels: [Option<String>; 2],
    /// Sides that can't be written (a version from git).
    pub(crate) read_only: [bool; 2],
    pub(crate) left: Vec<String>,
    pub(crate) right: Vec<String>,
    /// Line terminator of each file (preserved on write).
    pub(crate) crlf: (bool, bool),
    pub(crate) trailing_newline: (bool, bool),
    pub(crate) chunks: Vec<Chunk>,
    pub(crate) picks: Vec<Pick>,
    pub(crate) merge: bool,
    pub(crate) target: Option<Side>,
    pub(crate) rows: Vec<Row>,
    /// Bumped each time the rows are made again (their heights follow).
    pub(crate) rows_generation: u64,
    /// Lines wrap at their column's width ([`ui_components::TextOptions::word_wrap`]).
    pub(crate) wrap: bool,
    /// Each column's width in characters while wrapping (0: not shown, or not wrapping).
    pub(crate) wrap_columns: [usize; 3],
    /// The rows' heights while wrapping.
    pub(crate) heights: wrap::Heights,
    /// Start row of each difference.
    pub(crate) change_rows: Vec<usize>,
    pub(crate) current: usize,
    pub(crate) scroll: f32,
    /// Scrolled across, each column on its own (left, result, right): how far, how far it
    /// can go, its bar along its bottom.
    pub(crate) across: [Across; 3],
    /// Each column's longest line in characters (a tab as four; the result's: either
    /// side's), measured when the rows are made (never per frame).
    pub(crate) widest: [usize; 3],
    /// The long lines made ready to draw once (`views::lines`), not at every frame.
    pub(crate) lines: crate::views::lines::Lines,
    pub(crate) bounds: Rect,
    pub(crate) scale: f32,
    pub(crate) row_h: f32,
    pub(crate) list: Rect,
    pub(crate) overview: Rect,
    pub(crate) hits: Vec<(Rect, Hit)>,
    pub(crate) hover: Option<Hit>,
    pub(crate) loaded: bool,
    /// The differences, found on a thread (the UI never waits for them: its model), taken
    /// here once found (the app woken: its waker given at the first paint).
    pub(crate) diffing: reactive::Store<Diffing>,
    pub(crate) diffs_seen: reactive::Seen,
    /// A side just saved, its differences being found again: nothing left to save meanwhile.
    pub(crate) saved: bool,
    /// Scroll to the current difference on the next paint (just opened).
    pub(crate) reveal_first: bool,
    /// The separators between the columns (draggable; the second only in "Compose").
    pub(crate) splitters: [Splitter; 2],
    /// Where the columns end, as fractions of their total width: `[left]` in diff mode,
    /// `[left, result]` in "Compose" (`None`: equal columns).
    pub(crate) split_diff: Option<f32>,
    pub(crate) split_merge: Option<[f32; 2]>,
    /// The project's dragged sizes: the columns' places are kept there ([`DIFF_SPLIT`]…).
    pub(crate) sizes: Option<workbench_model::LayoutSizes>,
    /// The gutter's width and the columns' total width, from the last paint (for dragging).
    pub(crate) gutter: f32,
    pub(crate) columns_w: f32,
    /// What the app does next (the result saved from the file's tab).
    pub(crate) pending: Option<ViewerAction>,
    /// Where the mouse last was (⌘A selects the column under it).
    pub(crate) pointer: Point,
    /// The overview's thumb held: where in it (pixels from its top) it was taken.
    pub(crate) overview_grab: Option<f32>,
    /// Resolving a conflicted file (a [`MergeInput`]): always composing, into its file.
    pub(crate) resolving: Option<Resolving>,
    /// The text selected in a column (to copy it), and whether the mouse is selecting.
    pub(crate) selection: Option<select::TextSelection>,
    pub(crate) selecting: bool,
    /// Where each column's code starts (past its numbers) and a character's width, from
    /// the last paint (where a press lands in the text).
    pub(crate) code_x: [f32; 3],
    pub(crate) advance: f32,
    /// The clicks in a row of the press being handled (a word with two, a line with three).
    pub(crate) press_clicks: u32,
    /// Its parts' state of use (see [`Compare::with_controls`]).
    pub(crate) controls: ui_components::control::Controls,
    /// The button a press took (told by its part, handled by the view).
    pub(crate) pressed: Option<Hit>,
    /// A separator is held (its resize cursor wherever the pointer goes).
    pub(crate) resizing: bool,
}

/// A conflicted file being resolved.
#[derive(Debug, Default)]
pub(crate) struct Resolving {
    /// The file written.
    pub(crate) result: PathBuf,
    /// The common ancestor's lines.
    pub(crate) base: Vec<String>,
    /// Per difference: the pick it started with (one side's change alone: that side), it's
    /// a conflict, a choice was made.
    pub(crate) initial: Vec<Pick>,
    pub(crate) conflicts: Vec<bool>,
    pub(crate) chosen: Vec<bool>,
    /// The result was written.
    pub(crate) written: bool,
    /// The result written by hand, in place of the choices (`None`: by the choices).
    pub(crate) by_hand: Option<ui_components::MultilineField>,
}

impl Resolving {
    /// The conflicts left without a choice.
    pub(crate) fn left(&self) -> usize {
        self.conflicts.iter().zip(&self.chosen).filter(|(c, chosen)| **c && !**chosen).count()
    }

    /// Difference `change` is a conflict still waiting for a choice.
    pub(crate) fn open(&self, change: usize) -> bool {
        self.conflicts.get(change).copied().unwrap_or(false)
            && !self.chosen.get(change).copied().unwrap_or(false)
    }
}

pub(crate) fn split_lines(text: &str) -> (Vec<String>, bool, bool) {
    let crlf = text.contains("\r\n");
    let trailing = text.ends_with('\n');
    (text.lines().map(str::to_owned).collect(), crlf, trailing)
}

/// How the resolution stands: the conflicts left, or that it's done (written).
pub(crate) fn resolving_status(resolving: &Resolving) -> String {
    match resolving.left() {
        0 if resolving.written => t("compare.resolved_written"),
        0 => t("compare.resolved"),
        left => tr!("compare.conflicts_left", count = left as i64),
    }
}

pub(crate) fn file_name(path: &Path) -> String {
    path.file_name()
        .map_or_else(|| path.display().to_string(), |n| n.to_string_lossy().into_owned())
}

impl Compare {
    /// The extension of the files compared (the right one's, else the left's): their
    /// language colors the code.
    pub(crate) fn extension(&self) -> &str {
        [&self.right_path, &self.left_path]
            .into_iter()
            .find_map(|p| p.extension().and_then(|e| e.to_str()))
            .unwrap_or_default()
    }

    /// At least one side can be written (otherwise there's no "Compose"), or the result of a
    /// conflicted file.
    pub(crate) fn writable(&self) -> bool {
        self.resolving.is_some() || self.read_only.contains(&false)
    }

    /// A conflicted file taken to resolve: ours on the left, theirs on the right, composing.
    pub(crate) fn take_merge(&mut self, input: &MergeInput) {
        let (ours, crlf, trailing) = split_lines(&input.ours);
        let (theirs, theirs_crlf, theirs_trailing) = split_lines(&input.theirs);
        self.left_path.clone_from(&input.result);
        self.right_path.clone_from(&input.result);
        self.labels = input.labels.clone().map(Some);
        self.read_only = [true, true];
        self.left = ours;
        self.right = theirs;
        self.crlf = (crlf, theirs_crlf);
        self.trailing_newline = (trailing, theirs_trailing);
        self.merge = true;
        self.resolving = Some(Resolving {
            result: input.result.clone(),
            base: input.base.lines().map(str::to_owned).collect(),
            ..Resolving::default()
        });
        self.follow_field();
        self.scroll = 0.0;
        self.loaded = false;
        self.diff_in_background();
    }

    /// The pick difference `change` goes back to (Both / None clicked again): what it started
    /// with when resolving, else the file being written to.
    pub(crate) fn initial_pick(&self, change: usize) -> Pick {
        match &self.resolving {
            Some(resolving) => resolving.initial.get(change).copied().unwrap_or_default(),
            None => self.default_pick(),
        }
    }

    /// Whether the result can be saved now: something chosen (resolving: every conflict, and
    /// not written yet).
    pub(crate) fn can_save(&self) -> bool {
        match &self.resolving {
            Some(resolving) => {
                !resolving.written && (resolving.by_hand.is_some() || resolving.left() == 0)
            }
            None => self.is_dirty(),
        }
    }

    /// Where the left (and, in "Compose", the result) column ends, as fractions.
    pub(crate) fn ends(&self) -> [f32; 2] {
        if self.merge {
            self.split_merge.unwrap_or([1.0 / 3.0, 2.0 / 3.0])
        } else {
            [self.split_diff.unwrap_or(0.5), 1.0]
        }
    }

    pub(crate) fn changes(&self) -> usize {
        self.chunks.iter().filter(|c| c.is_change()).count()
    }

    /// Where "Compose" writes: the chosen side, never a read-only one.
    pub(crate) fn target(&self) -> Side {
        let writable = |side: Side| !self.read_only[side as usize];
        match self.target.filter(|s| writable(*s)) {
            Some(side) => side,
            None if writable(Side::Left) => Side::Left,
            None => Side::Right,
        }
    }

    /// Default pick: the result is the file being written to (nothing changed).
    pub(crate) fn default_pick(&self) -> Pick {
        match self.target() {
            Side::Left => Pick::Left,
            Side::Right => Pick::Right,
        }
    }

    pub(crate) fn result(&self) -> Vec<String> {
        compose((&self.left, &self.right), (&self.chunks, &self.picks))
    }

    pub(crate) fn rebuild_rows(&mut self) {
        // Each side's longest line; the result holds lines of either.
        let longest = |lines: &[String]| lines.iter().map(|l| shown_len(l)).max().unwrap_or(0);
        let (left, right) = (longest(&self.left), longest(&self.right));
        self.widest = [left, left.max(right), right];
        self.rows_generation += 1;
        self.rows.clear();
        self.change_rows.clear();
        let mut change = 0;
        for chunk in &self.chunks {
            match chunk {
                Chunk::Equal { left, right } => {
                    for (l, r) in left.clone().zip(right.clone()) {
                        self.rows.push(Row {
                            left: Some(l),
                            result: Some(self.left[l].clone()),
                            right: Some(r),
                            change: None,
                        });
                    }
                }
                Chunk::Change { left, right } => {
                    let pick = self.picks.get(change).copied().unwrap_or_default();
                    let mut result: Vec<String> = Vec::new();
                    if matches!(pick, Pick::Left | Pick::Both) {
                        result.extend(self.left[left.clone()].iter().cloned());
                    }
                    if matches!(pick, Pick::Right | Pick::Both) {
                        result.extend(self.right[right.clone()].iter().cloned());
                    }
                    let rows = left
                        .len()
                        .max(right.len())
                        .max(if self.merge { result.len() } else { 0 })
                        .max(1);
                    self.change_rows.push(self.rows.len());
                    for i in 0..rows {
                        self.rows.push(Row {
                            left: (i < left.len()).then(|| left.start + i),
                            result: result.get(i).cloned(),
                            right: (i < right.len()).then(|| right.start + i),
                            change: Some(change),
                        });
                    }
                    change += 1;
                }
            }
        }
    }

    pub(crate) fn reveal_change(&mut self, i: usize) {
        let Some(&row) = self.change_rows.get(i) else { return };
        self.current = i;
        let view = self.list.size.height;
        self.scroll = (self.row_top(row) - view / 3.0).max(0.0);
        self.clamp_scroll();
    }

    pub(crate) fn set_pick(&mut self, change: usize, pick: Pick) {
        if let Some(p) = self.picks.get_mut(change) {
            *p = pick;
            self.current = change;
            if let Some(chosen) = self.resolving.as_mut().and_then(|r| r.chosen.get_mut(change)) {
                *chosen = true;
            }
            self.rebuild_rows();
        }
    }

    /// The field the result is written by hand in, if it is.
    pub(crate) fn by_hand(&mut self) -> Option<&mut ui_components::MultilineField> {
        self.resolving.as_mut()?.by_hand.as_mut()
    }

    /// The result written by hand from what's composed so far, or back to the choices.
    pub(crate) fn toggle_by_hand(&mut self) {
        let composed = self.result().join("\n");
        if let Some(resolving) = &mut self.resolving {
            resolving.by_hand = match resolving.by_hand {
                Some(_) => None,
                None => {
                    let mut field = ui_components::MultilineField::new(&composed);
                    field.set_text(&composed);
                    Some(field)
                }
            };
        }
        self.follow_field();
    }

    /// The focus follows the field written by hand (opened or gone), so what's asked from
    /// `&self` (the text it wants, what it has selected) reads the part with the keys.
    pub(crate) fn follow_field(&mut self) {
        self.with_controls(|_, _| ());
    }

    /// Every difference to `pick` ("all from…"); resolving, only the conflicts (what one side
    /// changed alone stays taken).
    pub(crate) fn pick_all(&mut self, pick: Pick) {
        let count = self.changes();
        match &mut self.resolving {
            Some(resolving) => {
                for change in 0..count {
                    if resolving.conflicts.get(change).copied().unwrap_or(false) {
                        self.picks[change] = pick;
                        resolving.chosen[change] = true;
                    }
                }
            }
            None => self.picks = vec![pick; count],
        }
        self.rebuild_rows();
    }
}

/// The columns' rectangles (the result's only while composing) and the gutter between them.
pub(crate) struct Columns {
    pub(crate) left: Rect,
    pub(crate) mid: Option<Rect>,
    pub(crate) right: Rect,
    pub(crate) gutter: f32,
}

/// What every row of the columns is drawn with: the fonts, the line numbers' width, the
/// rows in view.
pub(crate) struct Grid {
    pub(crate) font: Font,
    pub(crate) number_font: Font,
    pub(crate) number_w: f32,
    pub(crate) first: usize,
    pub(crate) visible: usize,
}

/// A column's scroll across: how far, how far it can go, the room its code has, where the
/// column is and its bar (from the last paint).
#[derive(Debug, Default)]
pub(crate) struct Across {
    pub(crate) offset: f32,
    pub(crate) max: f32,
    pub(crate) room: f32,
    pub(crate) area: Rect,
    pub(crate) bar: Option<ui_components::Scrollbar>,
}

impl Across {
    pub(crate) fn clamp(&mut self) {
        self.offset = self.offset.clamp(0.0, self.max);
    }

    /// Its bar's state now.
    pub(crate) fn metrics(&self) -> ui_components::ScrollMetrics {
        ui_components::ScrollMetrics {
            content: self.room + self.max,
            viewport: self.room,
            offset: self.offset,
        }
    }

    /// Scrolled to `offset` (kept within its reach). `true` if it moved.
    pub(crate) fn go(&mut self, offset: f32) -> bool {
        let before = self.offset;
        self.offset = offset;
        self.clamp();
        self.offset != before
    }
}

/// A line's length as shown, in characters (a tab as four spaces).
pub(crate) fn shown_len(line: &str) -> usize {
    line.chars().map(|c| if c == '\t' { 4 } else { 1 }).sum()
}

/// What of a column is drawn: its background (the tints, the line numbers, the current
/// difference's border: they never scroll across), or its code (clipped after the numbers,
/// scrolled across).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Pass {
    Back,
    Code,
}

/// A cell to draw: its column and row, its line number and text, the difference's tint
/// and changed part, the gutter's width, the fonts and the baseline.
pub(crate) struct CellSpec<'a> {
    pub(crate) pass: Pass,
    /// How far the code is scrolled across.
    pub(crate) hscroll: f32,
    /// The extension of the file compared (its language colors the code).
    pub(crate) extension: &'a str,
    pub(crate) col: Rect,
    pub(crate) y: f32,
    /// One row's height, and the cell's (its rows, wrapped).
    pub(crate) row_h: f32,
    pub(crate) height: f32,
    /// The columns its line wraps at (0: it doesn't).
    pub(crate) wrap: usize,
    pub(crate) number: Option<usize>,
    pub(crate) source: Option<&'a str>,
    pub(crate) tint: Option<Rgba>,
    pub(crate) inline: Option<(std::ops::Range<usize>, Rgba)>,
    pub(crate) number_w: f32,
    pub(crate) font: &'a Font,
    pub(crate) number_font: &'a Font,
    pub(crate) base: f32,
    /// The line made ready once (a long one): drawn from it, nothing made again.
    pub(crate) prepared: Option<&'a crate::views::lines::Prepared>,
}
