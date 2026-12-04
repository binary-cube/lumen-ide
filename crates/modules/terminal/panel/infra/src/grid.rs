//! What the terminal's grid holds, read: the selection's text, a cell's colors, a snapshot of what's shown, the history cleared, the emulator's config.

use super::*;

/// How many times a copy tries the emulator while its reader parses, and the pause between
/// (at most ~20 ms on the UI thread, once per copy).
pub(super) const COPY_TRIES: u32 = 20;

pub(super) const COPY_RETRY: Duration = Duration::from_millis(1);

/// The text `selection` covers in `term`, its history included (see
/// `TerminalSession::selection_text`): a cell after a wide character skipped, a row wrapped
/// by the program joined to the next as it was written.
pub(crate) fn selection_text_of<L>(
    term: &Term<L>,
    selection: &terminal_session::text::TermSelection,
    history: usize,
) -> String {
    use alacritty_terminal::index::{Column, Line};
    let grid = term.grid();
    // Rows pushed into the history since the selection's snapshot: its lines are that many
    // higher now.
    let moved = i32::try_from(grid.history_size().saturating_sub(history)).unwrap_or(i32::MAX);
    let at = |p: terminal_session::text::TermPoint| terminal_session::text::TermPoint {
        line: p.line.saturating_sub(moved),
        col: p.col,
    };
    let selection = &terminal_session::text::TermSelection {
        anchor: at(selection.anchor),
        head: at(selection.head),
    };
    let cols = grid.columns();
    let Ok(width) = u16::try_from(cols) else { return String::new() };
    let (start, end) = selection.ordered();
    let top = -(i32::try_from(grid.history_size()).unwrap_or(i32::MAX));
    let bottom = i32::try_from(grid.screen_lines()).unwrap_or(0) - 1;
    let mut out = String::new();
    for line in start.line.max(top)..=end.line.min(bottom) {
        let Some(range) = selection.columns(line, width) else { continue };
        let row = &grid[Line(line)];
        let mut text: String = (range.start..range.end)
            .map(|c| &row[Column(usize::from(c))])
            .filter(|cell| {
                !cell.flags.intersects(Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER)
            })
            .flat_map(|cell| {
                // A cell's character and what's drawn with it (combining marks, joiners).
                let c = if cell.c == '\0' { ' ' } else { cell.c };
                std::iter::once(c).chain(cell.zerowidth().into_iter().flatten().copied())
            })
            .collect();
        let wrapped = line < end.line
            && usize::from(range.end) == cols
            && row[Column(cols - 1)].flags.contains(Flags::WRAPLINE);
        if !wrapped {
            text.truncate(text.trim_end().len());
        }
        out.push_str(&text);
        if line < end.line.min(bottom) && !wrapped {
            out.push('\n');
        }
    }
    out
}

pub(super) fn color(c: Color) -> (TermColor, u8) {
    match c {
        Color::Spec(rgb) => (TermColor::Rgb(rgb.r, rgb.g, rgb.b), 0),
        Color::Indexed(i) => (TermColor::Indexed(i), 0),
        Color::Named(named) => {
            let index = named as usize;
            match index {
                0..=15 => (TermColor::Indexed(index as u8), 0),
                _ => match named {
                    NamedColor::DimBlack => (TermColor::Indexed(0), flags::DIM),
                    NamedColor::DimRed => (TermColor::Indexed(1), flags::DIM),
                    NamedColor::DimGreen => (TermColor::Indexed(2), flags::DIM),
                    NamedColor::DimYellow => (TermColor::Indexed(3), flags::DIM),
                    NamedColor::DimBlue => (TermColor::Indexed(4), flags::DIM),
                    NamedColor::DimMagenta => (TermColor::Indexed(5), flags::DIM),
                    NamedColor::DimCyan => (TermColor::Indexed(6), flags::DIM),
                    NamedColor::DimWhite => (TermColor::Indexed(7), flags::DIM),
                    NamedColor::DimForeground => (TermColor::Default, flags::DIM),
                    _ => (TermColor::Default, 0),
                },
            }
        }
    }
}

/// What `term` shows now, copied into `out` (its allocations reused): the visible cells, the
/// cursor, the modes that change what keys and the wheel send, the history's length.
/// One of alacritty's cells as the view's.
pub(super) fn term_cell(cell: &alacritty_terminal::term::cell::Cell) -> TermCell {
    let (fg, fg_flags) = color(cell.fg);
    let (bg, _) = color(cell.bg);
    let mut f = fg_flags;
    let src = cell.flags;
    for (from, to) in [
        (Flags::BOLD, flags::BOLD),
        (Flags::ITALIC, flags::ITALIC),
        (Flags::INVERSE, flags::INVERSE),
        (Flags::DIM, flags::DIM),
        (Flags::STRIKEOUT, flags::STRIKE),
        (Flags::HIDDEN, flags::HIDDEN),
        (Flags::WIDE_CHAR, flags::WIDE),
    ] {
        if src.contains(from) {
            f |= to;
        }
    }
    if src.intersects(Flags::ALL_UNDERLINES) {
        f |= flags::UNDERLINE;
    }
    let spacer = src.intersects(Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER);
    TermCell { ch: if spacer { ' ' } else { cell.c }, fg, bg, flags: f }
}

/// A running hash of a snapshot's text (FNV-1a over words): cheap enough for every cell
/// of every frame, never 0 (0 says "not worked out").
pub(super) struct Fingerprint(u64);

impl Fingerprint {
    const OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
    const PRIME: u64 = 0x0100_0000_01b3;

    pub(super) fn new(words: &[u64]) -> Self {
        let mut f = Self(Self::OFFSET);
        for w in words {
            f.add(*w);
        }
        f
    }

    pub(super) fn add(&mut self, word: u64) {
        self.0 = (self.0 ^ word).wrapping_mul(Self::PRIME);
    }

    pub(super) fn done(&self) -> u64 {
        self.0.max(1)
    }
}

pub(super) fn snapshot_of<L: EventListener>(term: &Term<L>, out: &mut GridSnapshot) {
    let content = term.renderable_content();
    let (cols, rows) = (term.columns(), term.screen_lines());
    out.cols = cols as u16;
    out.rows = rows as u16;
    out.cells.clear();
    out.cells.resize(cols * rows, TermCell::default());
    out.display_offset = content.display_offset;
    out.app_cursor = content.mode.contains(TermMode::APP_CURSOR);
    out.bracketed_paste = content.mode.contains(TermMode::BRACKETED_PASTE);
    out.history = term.grid().history_size();
    out.alt_screen = content.mode.contains(TermMode::ALT_SCREEN);
    out.alternate_scroll = content.mode.contains(TermMode::ALTERNATE_SCROLL);
    out.mouse = if !content.mode.intersects(TermMode::MOUSE_MODE) {
        MouseReport::Off
    } else if content.mode.contains(TermMode::SGR_MOUSE) {
        MouseReport::Sgr
    } else {
        MouseReport::Normal
    };
    let offset = content.display_offset as i32;
    let mut fingerprint = Fingerprint::new(&[
        out.history as u64,
        content.display_offset as u64,
        cols as u64,
        rows as u64,
    ]);
    for indexed in content.display_iter {
        let row = indexed.point.line.0 + offset;
        let col = indexed.point.column.0;
        if row < 0 || row as usize >= rows || col >= cols {
            continue;
        }
        fingerprint.add(u64::from(indexed.cell.c));
        out.cells[row as usize * cols + col] = term_cell(indexed.cell);
    }
    out.fingerprint = fingerprint.done();
    // The history line just above the screen, when the view asked (scrolled by part of a
    // line): drawn in the gap.
    out.above.clear();
    let offset_lines = content.display_offset;
    if out.want_above && offset_lines < term.grid().history_size() {
        use alacritty_terminal::index::{Column, Line};
        let row = &term.grid()[Line(-(offset_lines as i32) - 1)];
        out.above.extend((0..cols).map(|c| term_cell(&row[Column(c)])));
    }
    let cursor_row = content.cursor.point.line.0 + offset;
    out.cursor = (cursor_row >= 0 && (cursor_row as usize) < rows)
        .then_some((cursor_row as u16, content.cursor.point.column.0 as u16));
    out.cursor_shape = match content.cursor.shape {
        VtCursor::Block | VtCursor::HollowBlock => CursorShape::Block,
        VtCursor::Beam => CursorShape::Beam,
        VtCursor::Underline => CursorShape::Underline,
        VtCursor::Hidden => CursorShape::Hidden,
    };
    out.palette_overrides.clear();
    for index in [256usize, 257, 258].into_iter().chain(0..256) {
        if let Some(rgb) = content.colors[index] {
            out.palette_overrides.insert(index as u16, (rgb.r, rgb.g, rgb.b));
        }
    }
}

/// Clear Terminal: the history emptied, and the screen above the cursor's line, that line
/// (the prompt) moved to the top — as other terminals do; a full-screen program's own
/// screen is left to it (it has no history).
pub(super) fn clear_history_of<L: EventListener>(term: &mut Term<L>) {
    use alacritty_terminal::vte::ansi::{ClearMode, Handler};
    term.scroll_display(Scroll::Bottom);
    if !term.mode().contains(TermMode::ALT_SCREEN) {
        let line = term.grid().cursor.point.line.0;
        if line > 0 {
            // Above the cursor into the history, then the history gone.
            term.scroll_up(line as usize);
            term.goto_line(0);
        }
    }
    term.clear_screen(ClearMode::Saved);
}

/// The view that scrolls reads the grid again and repaints at once: no extra wake-up.
/// The emulator's settings, as the user chose: the history kept (10k lines are ~50 MB for
/// a busy terminal at typical widths, so bounded by the settings) and the cursor's shape
/// when the program doesn't ask for one.
pub(super) fn term_config(options: TermOptions) -> Config {
    let shape = match options.cursor {
        CursorShape::Beam => VtCursor::Beam,
        CursorShape::Underline => VtCursor::Underline,
        CursorShape::Block | CursorShape::Hidden => VtCursor::Block,
    };
    Config {
        scrolling_history: options.scrollback,
        default_cursor_style: alacritty_terminal::vte::ansi::CursorStyle { shape, blinking: false },
        ..Config::default()
    }
}
