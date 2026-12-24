//! The mouse over the grid: the cell under it, a selection begun, dragged (scrolling past
//! the edge) and ended, the link under it and the file it names.

use super::*;
use terminal_session::text::Snapped;
use ui_components::Selecting;

impl TerminalView {
    /// The visible cell (row, column) under `p`; outside the grid, the nearest one when
    /// `clamp` (dragging a selection past the edge).
    pub(super) fn cell_at(&self, p: Point, clamp: bool) -> Option<(u16, u16)> {
        let (w, h) = self.cell;
        let a = self.grid_area;
        if w <= 0.0 || h <= 0.0 || self.grid.rows == 0 || (!clamp && !a.contains(p)) {
            return None;
        }
        let col = ((p.x - a.min_x()) / w).floor().clamp(0.0, f32::from(self.grid.cols) - 1.0);
        // The grid drawn shifted down while scrolled by part of a line.
        let top = a.min_y() + self.smooth.shift(h);
        let row = ((p.y - top) / h).floor().clamp(0.0, f32::from(self.grid.rows) - 1.0);
        Some((row as u16, col as u16))
    }

    /// How many lines a step scrolls with the mouse at `p` while selecting: up (positive)
    /// above the grid, down below it, more the farther it is (at most [`AUTO_MOST`]); 0 inside.
    pub(super) fn edge_lines(&self, p: Point) -> i32 {
        let a = self.grid_area;
        let line = self.cell.1.max(1.0);
        let (past, up) = if p.y < a.min_y() {
            (a.min_y() - p.y, true)
        } else if p.y > a.max_y() {
            (p.y - a.max_y(), false)
        } else {
            return 0;
        };
        let lines = ((past / line).floor() as i32 + 1).min(AUTO_MOST);
        if up { lines } else { -lines }
    }

    /// The history scrolled a step, at `now`, while the mouse is held past an edge of the
    /// grid selecting (one step every [`AUTO_EVERY`]), the selection's end following. `true`
    /// if it scrolled.
    pub(super) fn auto_scroll(&mut self, now: std::time::Instant) -> bool {
        let Some(p) = self.drag_at.filter(|_| self.selecting) else {
            self.auto_next = None;
            return false;
        };
        let lines = self.edge_lines(p);
        if lines == 0 {
            self.auto_next = None;
            return false;
        }
        if self.auto_next.is_some_and(|due| now < due) {
            return false;
        }
        self.scroll_lines(lines);
        self.show_scrolled();
        self.auto_next = Some(now + AUTO_EVERY);
        self.follow_drag(p);
        true
    }

    /// The mouse pressed on the grid: starts a selection (a double click selects the word).
    pub fn begin_selection(&mut self, p: Point, clicks: u32) -> bool {
        let Some((row, col)) = self.cell_at(p, false) else { return false };
        let at = self.grid.point(row, col);
        self.selection = Some(TermSelection { anchor: at, head: at });
        self.selecting = true;
        if clicks >= 2
            && let Some(word) = word_at(&self.grid.row_chars(row), col)
        {
            self.selection = Some(TermSelection {
                anchor: self.grid.point(row, word.start),
                head: self.grid.point(row, word.end.saturating_sub(1)),
            });
            self.selecting = false;
        }
        true
    }

    /// The mouse moved with the button down: the selection follows it; past the grid's top
    /// or bottom, the history scrolls that way too (and goes on while it's held there).
    pub fn drag_selection(&mut self, p: Point) -> bool {
        if !self.selecting {
            return false;
        }
        self.drag_at = Some(p);
        let scrolled = self.auto_scroll(kernel::time::now());
        scrolled | self.follow_drag(p)
    }

    /// The selection's moving end where the mouse is (clamped to the grid's edges).
    fn follow_drag(&mut self, p: Point) -> bool {
        let Some((row, col)) = self.cell_at(p, true) else { return false };
        let head = self.grid.point(row, col);
        match &mut self.selection {
            Some(selection) if selection.head != head => {
                selection.head = head;
                true
            }
            _ => false,
        }
    }

    /// The button released: an empty selection (a plain click) is dropped; another one is
    /// copied at once when the settings say so.
    pub fn end_selection(&mut self) -> bool {
        let was = std::mem::take(&mut self.selecting);
        self.drag_at = None;
        self.auto_next = None;
        if self.selection.is_some_and(|s| s.is_empty()) {
            self.selection = None;
        }
        if self.selection.is_some()
            && self.config().copy_on_select
            && let Some(text) = self.selected_text()
        {
            self.action = Some(ViewerAction::Request(ui_components::AppRequest::CopyText(text)));
        }
        was
    }

    /// The link under `p`: a URL, or a file that exists (relative to the terminal's start
    /// directory, `~` or absolute) as the disk said when the mouse came over it
    /// ([`Self::hover_link`]).
    pub fn link_under(&self, p: Point) -> Option<(i32, std::ops::Range<u16>, TerminalLink)> {
        let (line, cols, target) = self.link_written(p)?;
        let target = match target {
            Written::Url(url) => TerminalLink::Url(url),
            Written::File { path, line, column } => {
                self.link_files.0.get(&path).copied().filter(|f| *f)?;
                TerminalLink::File { path, line, column }
            }
        };
        Some((line, cols, target))
    }

    /// The mouse over `p` with ⌘ / Ctrl held (`None`: gone): the link there, a file's asked
    /// of the disk on a worker when it isn't known yet.
    pub fn hover_link(&mut self, p: Option<Point>) -> Option<(i32, std::ops::Range<u16>)> {
        self.link_point = p;
        let p = p?;
        if let Some((_, _, Written::File { path, .. })) = self.link_written(p) {
            self.link_files.0.ask(path, |p| p.is_file());
        }
        self.link_under(p).map(|(line, cols, _)| (line, cols))
    }

    /// The answer about a path come back: the link under the mouse found again (`true`: it
    /// changed what's shown).
    pub(super) fn poll_link_files(&mut self) -> bool {
        if !self.link_files.0.poll() {
            return false;
        }
        let link = self.link_point.and_then(|p| self.link_under(p)).map(|(l, c, _)| (l, c));
        let changed = link != self.link;
        self.link = link;
        changed
    }

    /// The link written under `p`, its file's path resolved but not looked for.
    fn link_written(&self, p: Point) -> Option<(i32, std::ops::Range<u16>, Written)> {
        if !self.config().highlight_links {
            return None;
        }
        let (row, col) = self.cell_at(p, false)?;
        let link = links(&self.grid.row_chars(row)).into_iter().find(|l| l.cols.contains(&col))?;
        let target = match link.target {
            LinkTarget::Url(url) => Written::Url(url),
            LinkTarget::File { path, line, column } => {
                Written::File { path: self.resolve_path(&path)?, line, column }
            }
        };
        Some((self.grid.point(row, 0).line, link.cols, target))
    }

    fn resolve_path(&self, written: &str) -> Option<PathBuf> {
        // `~/` (and PowerShell's `~\\` on Windows): the home folder.
        let home = written
            .strip_prefix("~/")
            .or_else(|| cfg!(windows).then(|| written.strip_prefix("~\\")).flatten());
        let path = match home {
            Some(rest) => std::env::var_os("HOME")
                .or_else(|| std::env::var_os("USERPROFILE"))
                .map(|home| PathBuf::from(home).join(rest))?,
            None => PathBuf::from(written),
        };
        Some(if path.is_absolute() { path } else { self.cwd.as_ref()?.join(path) })
    }
}

/// A link as written in the text, its file not looked for yet.
enum Written {
    Url(String),
    File { path: PathBuf, line: Option<u32>, column: Option<u32> },
}

/// A selection's whole text, made in the same look at the emulator as the snapshot shown (so
/// it's the text highlighted): a copy that finds the emulator busy (the program's output
/// being parsed) takes this instead of the screen's part alone. Kept while the snapshots'
/// fingerprint stays the same (nothing built again on a repaint with nothing new); made only
/// for a selection reaching off the screen, of at most [`COPY_READY_MOST`] lines, once it's
/// no longer being dragged.
#[derive(Debug, Clone)]
pub(super) struct ReadyCopy {
    /// The selection it was made for.
    selection: TermSelection,
    /// The fingerprint of the snapshot it was made with (`GridSnapshot::fingerprint`).
    fingerprint: u64,
    text: String,
}

impl TerminalView {
    /// The selection a copy should find made ready: reaching off the screen, not dragged,
    /// not too long (the screen has the rest whole).
    fn copy_wanted(&self) -> Option<TermSelection> {
        let selection = self.selection.filter(|s| !s.is_empty() && !self.selecting)?;
        let (start, end) = selection.ordered();
        let on_screen = self.grid.visible_row(start.line).is_some()
            && self.grid.visible_row(end.line).is_some();
        let lines = usize::try_from(end.line.saturating_sub(start.line)).unwrap_or(usize::MAX);
        (!on_screen && lines < COPY_READY_MOST).then_some(selection)
    }

    /// The screen copied if the emulator is free now (never a wait: `false`, nothing
    /// copied), the selection's whole text made ready in the same look when it changed.
    pub(super) fn try_snapshot(&mut self) -> bool {
        let Some(session) = self.session.as_ref() else { return false };
        let Some(selection) = self.copy_wanted() else {
            self.ready_copy = None;
            return session.try_snapshot(&mut self.grid);
        };
        let made_at =
            self.ready_copy.as_ref().filter(|r| r.selection == selection).map(|r| r.fingerprint);
        let ask = terminal_session::text::SelectionAsk { selection: &selection, made_at };
        match session.try_snapshot_selecting(&mut self.grid, ask) {
            Snapped::Busy => return false,
            Snapped::Taken => {}
            Snapped::With(text) => {
                let fingerprint = self.grid.fingerprint;
                self.ready_copy = Some(ReadyCopy { selection, fingerprint, text });
            }
        }
        true
    }

    /// A snapshot was taken by waiting (a scroll, Clear Terminal): the text made ready kept
    /// only if it shows the same.
    pub(super) fn snapshot_waited(&mut self) {
        if self.ready_copy.as_ref().is_some_and(|r| r.fingerprint != self.grid.fingerprint) {
            self.ready_copy = None;
        }
    }

    /// The whole text made ready for `selection` with what's shown now, if it was.
    pub(super) fn ready_copy_of(&self, selection: &TermSelection) -> Option<String> {
        let ready = self.ready_copy.as_ref()?;
        let shown = ready.fingerprint != 0 && ready.fingerprint == self.grid.fingerprint;
        (ready.selection == *selection && shown).then(|| ready.text.clone())
    }
}
