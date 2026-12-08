//! A multi-line text field (a commit's message): its text wrapped at words to the field's
//! width, a caret moved by characters, words, visual lines and the text's ends, a
//! selection (⇧, a drag, a double click's word, ⌘A), line breaks typed, undo / redo, and its
//! own scroll with the auto-hiding scrollbar once it holds more than its tallest. It grows
//! between a least and a most number of lines ([`MultilineField::height`]).
//!
//! It's laid out when painted (the text system measures): the keys and the mouse use the
//! last layout — the lines and where each character sits on them.

use crate::ds::ScenePen;
use std::ops::Range;

use kernel::{Point, Rect};
use render_api::Quad;
use text_layout::{Font, TextSystem};
use ui_kit::draw_text;

use crate::EdgeScrollbar;
use crate::ds::{self, Ctx, radius};

mod layout;
use layout::untabbed;

/// A state to go back to.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Snapshot {
    text: String,
    cursor: usize,
    anchor: usize,
}

/// The most undo steps kept.
const HISTORY: usize = 200;
/// The room inside its border, a line's height, and the lane kept for its scrollbar on the
/// right (logical pixels): the same where it's measured and where it's drawn.
const PAD: f32 = 10.0;
const LINE_H: f32 = 20.0;
const LANE: f32 = 12.0;

#[derive(Debug, Default)]
pub struct MultilineField {
    text: String,
    cursor: usize,
    anchor: usize,
    /// Moving up and down keeps this x.
    goal: Option<f32>,
    undo: Vec<Snapshot>,
    redo: Vec<Snapshot>,
    /// The last edit was a character typed (they're one step together).
    typing: bool,
    /// The visual lines (byte ranges, without their break) and each character's x on its
    /// line (from the last layout), and what that layout was made for.
    lines: Vec<Range<usize>>,
    stops: Vec<Vec<(usize, f32)>>,
    laid_out: Option<(u64, u32)>,
    /// Scrolled (physical pixels), its scrollbar, where the text was drawn, a line's height.
    scroll: f32,
    bar: EdgeScrollbar,
    area: Rect,
    line_h: f32,
    /// The caret must come into view at the next paint.
    reveal: bool,
    /// Code (the extension of its language): the code font, colored by its words, a tab
    /// drawn as [`TAB_SPACES`] spaces; `None`: prose.
    code: Option<String>,
}

/// A tab's width in code, in spaces.
const TAB_SPACES: usize = 4;
/// A mark's fill and edge (the accent's alpha).
const MARK_FILL: f32 = 0.14;
const MARK_EDGE: f32 = 0.55;

/// What the field shows besides its text.
#[derive(Debug, Clone, Copy)]
pub struct MultilineSpec<'a> {
    pub placeholder: &'a str,
    pub focused: bool,
    /// The first line's length past which a hint shows (`72`: a commit's subject); `None`:
    /// no hint.
    pub subject_limit: Option<usize>,
    /// Parts of the text outlined in the accent (a template's places).
    pub marks: &'a [Range<usize>],
}

impl<'a> MultilineSpec<'a> {
    /// A field showing `placeholder` while empty, without the focus, no hint.
    pub fn new(placeholder: &'a str) -> Self {
        Self { placeholder, focused: false, subject_limit: None, marks: &[] }
    }

    /// It has the keys: the caret and the lit border.
    pub fn focused(self, focused: bool) -> Self {
        Self { focused, ..self }
    }

    /// The first line's length past which its hint shows (a commit's subject).
    pub fn subject_limit(self, limit: usize) -> Self {
        Self { subject_limit: Some(limit), ..self }
    }

    /// Parts of the text outlined (a template's places).
    pub fn marks(self, marks: &'a [Range<usize>]) -> Self {
        Self { marks, ..self }
    }
}

impl MultilineField {
    pub fn new(text: &str) -> Self {
        let mut field = Self { bar: EdgeScrollbar::auto_hiding(), ..Self::default() };
        field.set_text(text);
        field
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    /// It holds code of the language of files with `extension` (the code font, its words
    /// colored, tabs as spaces); `None`: prose (the default).
    pub fn set_code(&mut self, extension: Option<&str>) {
        if self.code.as_deref() != extension {
            self.code = extension.map(str::to_owned);
            self.laid_out = None;
        }
    }

    /// The font it's drawn in.
    fn font(&self, ds: &Ctx<'_>) -> Font {
        match self.code {
            Some(_) => Font::new(ds.palette.code_font.clone(), ds.px(ds.palette.code_font_size)),
            None => ds.ui_font(0.0),
        }
    }

    /// Its whole text replaced (the history starts over).
    pub fn set_text(&mut self, text: &str) {
        self.text = text.replace("\r\n", "\n");
        self.cursor = self.text.len();
        self.anchor = self.cursor;
        self.undo.clear();
        self.redo.clear();
        self.laid_out = None;
        self.bar.set_auto_hiding(true);
    }

    pub fn selection(&self) -> Range<usize> {
        self.cursor.min(self.anchor)..self.cursor.max(self.anchor)
    }

    pub fn selected_text(&self) -> &str {
        &self.text[self.selection()]
    }

    pub fn cursor(&self) -> usize {
        self.cursor
    }

    pub fn select_all(&mut self) {
        self.anchor = 0;
        self.cursor = self.text.len();
        self.typing = false;
    }

    fn snapshot(&self) -> Snapshot {
        Snapshot { text: self.text.clone(), cursor: self.cursor, anchor: self.anchor }
    }

    /// Before an edit: the state kept for Undo (characters typed in a row: one step).
    fn remember(&mut self, typing: bool) {
        if !(typing && self.typing) {
            self.undo.push(self.snapshot());
            if self.undo.len() > HISTORY {
                self.undo.remove(0);
            }
        }
        self.typing = typing;
        self.redo.clear();
    }

    /// Typed or pasted text, replacing the selection (line breaks kept).
    pub fn insert(&mut self, typed: &str) {
        let clean: String =
            typed.replace("\r\n", "\n").chars().filter(|c| *c == '\n' || !c.is_control()).collect();
        let range = self.selection();
        if range.is_empty() && clean.is_empty() {
            return;
        }
        let one = range.is_empty() && clean.chars().count() == 1 && clean != "\n";
        self.remember(one);
        self.text.replace_range(range.clone(), &clean);
        self.cursor = range.start + clean.len();
        self.anchor = self.cursor;
        self.edited();
    }

    /// A line break (Enter).
    pub fn newline(&mut self) {
        self.insert("\n");
    }

    fn edited(&mut self) {
        self.goal = None;
        self.reveal = true;
        self.laid_out = None;
    }

    pub fn undo(&mut self) -> bool {
        let Some(before) = self.undo.pop() else { return false };
        self.redo.push(self.snapshot());
        (self.text, self.cursor, self.anchor) = (before.text, before.cursor, before.anchor);
        self.typing = false;
        self.edited();
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some(after) = self.redo.pop() else { return false };
        self.undo.push(self.snapshot());
        (self.text, self.cursor, self.anchor) = (after.text, after.cursor, after.anchor);
        self.typing = false;
        self.edited();
        true
    }

    fn prev_char(&self, at: usize) -> usize {
        self.text[..at].char_indices().next_back().map_or(0, |(i, _)| i)
    }

    fn next_char(&self, at: usize) -> usize {
        self.text[at..].chars().next().map_or(at, |c| at + c.len_utf8())
    }

    /// The start of the word before `at` (spaces skipped first).
    fn word_left(&self, at: usize) -> usize {
        let before = &self.text[..at];
        let trimmed = before.trim_end_matches(|c: char| !c.is_alphanumeric());
        trimmed
            .char_indices()
            .rev()
            .take_while(|(_, c)| c.is_alphanumeric())
            .last()
            .map_or(trimmed.len().min(before.len()), |(i, _)| i)
    }

    /// The end of the word after `at`.
    fn word_right(&self, at: usize) -> usize {
        let after = &self.text[at..];
        let skip = after.len() - after.trim_start_matches(|c: char| !c.is_alphanumeric()).len();
        let rest = &after[skip..];
        let word =
            rest.char_indices().find(|(_, c)| !c.is_alphanumeric()).map_or(rest.len(), |(i, _)| i);
        at + skip + word
    }

    fn move_to(&mut self, at: usize, extend: bool) {
        self.cursor = at;
        if !extend {
            self.anchor = at;
        }
        self.typing = false;
        self.reveal = true;
    }

    pub fn left(&mut self, word: bool, extend: bool) {
        self.goal = None;
        let sel = self.selection();
        let at = if !extend && !sel.is_empty() {
            sel.start
        } else if word {
            self.word_left(self.cursor)
        } else {
            self.prev_char(self.cursor)
        };
        self.move_to(at, extend);
    }

    pub fn right(&mut self, word: bool, extend: bool) {
        self.goal = None;
        let sel = self.selection();
        let at = if !extend && !sel.is_empty() {
            sel.end
        } else if word {
            self.word_right(self.cursor)
        } else {
            self.next_char(self.cursor)
        };
        self.move_to(at, extend);
    }

    /// Backspace (a word with ⌥ / Ctrl), or the selection deleted.
    pub fn backspace(&mut self, word: bool) {
        if self.selection().is_empty() {
            let from = if word { self.word_left(self.cursor) } else { self.prev_char(self.cursor) };
            self.anchor = from;
        }
        self.insert("");
    }

    pub fn delete(&mut self) {
        if self.selection().is_empty() {
            self.anchor = self.next_char(self.cursor);
        }
        self.insert("");
    }

    /// The visual line holding `at` (from the last layout).
    fn line_of(&self, at: usize) -> usize {
        // Where a line wraps, its end is the next one's start: the caret goes there.
        (0..self.lines.len())
            .find(|&i| {
                let r = &self.lines[i];
                let wraps = self.lines.get(i + 1).is_some_and(|n| n.start == r.end);
                at >= r.start && (at < r.end || (at == r.end && !wraps))
            })
            .unwrap_or(self.lines.len().saturating_sub(1))
    }

    fn x_of(&self, line: usize, at: usize) -> f32 {
        self.stops
            .get(line)
            .and_then(|s| s.iter().find(|(i, _)| *i == at).or(s.last()))
            .map_or(0.0, |(_, x)| *x)
    }

    /// The byte on `line` nearest `x`.
    fn at_x(&self, line: usize, x: f32) -> usize {
        let Some(stops) = self.stops.get(line) else { return self.text.len() };
        stops
            .iter()
            .min_by(|a, b| (a.1 - x).abs().total_cmp(&(b.1 - x).abs()))
            .map_or(self.text.len(), |(i, _)| *i)
    }

    /// Home / End: of the visual line, or of the text (`far`: ⌘).
    pub fn home(&mut self, far: bool, extend: bool) {
        self.goal = None;
        let at = if far || self.lines.is_empty() {
            0
        } else {
            self.lines[self.line_of(self.cursor)].start
        };
        self.move_to(at, extend);
    }

    pub fn end(&mut self, far: bool, extend: bool) {
        self.goal = None;
        let at = if far || self.lines.is_empty() {
            self.text.len()
        } else {
            self.lines[self.line_of(self.cursor)].end
        };
        self.move_to(at, extend);
    }

    /// ↑ / ↓: the visual line above / below, at the same x (the text's ends past them).
    pub fn vertical(&mut self, down: bool, extend: bool) {
        if self.lines.is_empty() {
            return;
        }
        let line = self.line_of(self.cursor);
        let x = self.goal.unwrap_or_else(|| self.x_of(line, self.cursor));
        let at = match (down, line) {
            (false, 0) => 0,
            (true, l) if l + 1 >= self.lines.len() => self.text.len(),
            (false, l) => self.at_x(l - 1, x),
            (true, l) => self.at_x(l + 1, x),
        };
        self.move_to(at, extend);
        self.goal = Some(x);
    }

    /// The byte under `p` (from the last layout).
    fn at_point(&self, p: Point) -> usize {
        if self.lines.is_empty() {
            return self.text.len();
        }
        let row = ((p.y - self.area.min_y() + self.scroll) / self.line_h.max(1.0)).floor();
        let line = (row.max(0.0) as usize).min(self.lines.len() - 1);
        self.at_x(line, p.x - self.area.min_x())
    }

    /// The field contains `p` (its text area).
    pub fn contains(&self, p: Point) -> bool {
        self.area.contains(p)
    }

    /// A press at `p`, `clicks` in a row: the caret there (⇧: the selection to there), two:
    /// its word, three: its line. Its scrollbar first. `false`: not on it.
    pub fn press(&mut self, p: Point, clicks: u32, extend: bool) -> bool {
        if let Some(offset) = self.bar.press(p) {
            self.scroll = offset;
            return true;
        }
        if !self.area.contains(p) {
            return false;
        }
        let at = self.at_point(p);
        self.goal = None;
        self.typing = false;
        match clicks {
            0 | 1 => self.move_to(at, extend),
            2 => {
                let word = |c: char| c.is_alphanumeric() || c == '_';
                let start = self.text[..at]
                    .char_indices()
                    .rev()
                    .take_while(|(_, c)| word(*c))
                    .last()
                    .map_or(at, |(i, _)| i);
                let end = self.text[at..]
                    .char_indices()
                    .find(|(_, c)| !word(*c))
                    .map_or(self.text.len(), |(i, _)| at + i);
                self.anchor = start;
                self.cursor = end;
            }
            _ => {
                let line = &self.lines[self.line_of(at)];
                self.anchor = line.start;
                self.cursor = line.end;
            }
        }
        true
    }

    /// The mouse dragged from a press in it: the selection follows (its scrollbar's thumb
    /// first). `true` if it took it.
    pub fn drag(&mut self, p: Point) -> bool {
        if let Some(offset) = self.bar.drag(p) {
            self.scroll = offset;
            return true;
        }
        self.cursor = self.at_point(p);
        self.reveal = true;
        true
    }

    pub fn release(&mut self) -> bool {
        self.bar.release()
    }

    /// The pointer at `p` (its scrollbar shows on its lane). `true` if it changed.
    pub fn hover(&mut self, p: Point) -> bool {
        self.bar.hover(p)
    }

    /// The wheel over it: scrolled (never past its ends). `true` if it moved.
    pub fn scroll_by(&mut self, dy: f32) -> bool {
        let before = self.scroll;
        let content = self.lines.len() as f32 * self.line_h;
        self.scroll = (self.scroll + dy).clamp(0.0, (content - self.area.size.height).max(0.0));
        self.scroll != before
    }

    /// When its scrollbar next needs a frame (fading).
    pub fn next_frame(&self) -> Option<std::time::Instant> {
        self.bar.next_frame()
    }

    /// How tall it is for `width` (the field's outer width): between `min` and `max` lines
    /// of its text, with its padding.
    pub fn height(
        &mut self,
        (text, ds): (&mut TextSystem, &Ctx<'_>),
        width: f32,
        (min, max): (usize, usize),
    ) -> f32 {
        let font = self.font(ds);
        let pad = ds.px(PAD);
        self.layout(text, &font, (width - pad * 2.0 - ds.px(LANE)).max(1.0));
        let line_h = ds.px(LINE_H);
        let lines = self.lines.len().clamp(min, max);
        lines as f32 * line_h + pad * 2.0
    }

    /// The field in `rect`: its box, its text wrapped and scrolled (the caret kept in view),
    /// the selection, the caret, the placeholder while it's empty, the subject's hint.
    pub fn paint(&mut self, pen: &mut ScenePen<'_, '_>, rect: Rect, spec: MultilineSpec<'_>) {
        let ScenePen { scene, text, ds, .. } = pen.lend();
        // To a screen reader: a text area named by its placeholder, its text as its value,
        // its caret and selection in it (its lines' texts drawn are its own).
        let _told = ui_kit::access::open(|| {
            use ui_kit::access::{Described, Role, TextLines};
            let lines = self.text.split('\n').count();
            let caret = TextLines {
                lines: vec![rect; lines],
                anchor: self.anchor,
                focus: self.cursor,
                caret: None,
            };
            Described::new(Role::TextArea, spec.placeholder, rect)
                .value(self.text.as_str())
                .lines(caret)
                .focused(spec.focused)
        });
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        let font = self.font(ds);
        let pad = px(PAD);
        let line_h = px(LINE_H);
        self.line_h = line_h;
        let border =
            if spec.focused { p.search_field_border_focused } else { p.search_field_border };
        let layer = scene.push_layer(None);
        layer.quad(
            Quad::filled(rect, p.search_field_background)
                .rounded(px(radius::MD))
                .bordered(ds.line(), border),
        );
        // The text leaves its scrollbar a lane on the right.
        let area = Rect::new(
            (rect.min_x() + pad, rect.min_y() + pad),
            (
                (rect.size.width - pad * 2.0 - px(LANE)).max(1.0),
                (rect.size.height - pad * 2.0).max(line_h),
            ),
        );
        self.area = area;
        self.layout(text, &font, area.size.width);
        let content = self.lines.len() as f32 * line_h;
        if std::mem::take(&mut self.reveal) {
            let line = self.line_of(self.cursor) as f32;
            let top = line * line_h;
            if top < self.scroll {
                self.scroll = top;
            } else if top + line_h > self.scroll + area.size.height {
                self.scroll = top + line_h - area.size.height;
            }
        }
        self.scroll = self.scroll.clamp(0.0, (content - area.size.height).max(0.0)).round();
        let layer = scene.push_layer(Some(Rect::new(
            (area.min_x() - px(2.0), area.min_y()),
            (area.size.width + px(4.0), area.size.height),
        )));
        if self.text.is_empty() {
            let shaped = text.shape_line(spec.placeholder, &font);
            draw_text(
                layer,
                (
                    &shaped,
                    (area.min_x(), ds::optical_baseline(area.min_y(), line_h, &font)),
                    p.text_muted,
                ),
            );
        }
        let sel = self.selection();
        let caret_line = self.line_of(self.cursor);
        for (i, range) in self.lines.iter().enumerate() {
            let top = area.min_y() + i as f32 * line_h - self.scroll;
            if top + line_h < area.min_y() || top > area.max_y() {
                continue;
            }
            // The selection on this line.
            let (a, b) = (sel.start.max(range.start), sel.end.min(range.end));
            if spec.focused
                && !sel.is_empty()
                && (a < b || (sel.start <= range.end && sel.end > range.end))
            {
                let xa = self.x_of(i, a);
                let mut xb = self.x_of(i, b);
                // A selected line break: a little past the text.
                if sel.end > range.end {
                    xb += px(6.0);
                }
                layer.quad(Quad::filled(
                    Rect::new(
                        (area.min_x() + xa, top + px(1.0)),
                        ((xb - xa).max(0.0), line_h - px(2.0)),
                    ),
                    p.selection,
                ));
            }
            // The marks on this line, under its text.
            for mark in spec.marks {
                if mark.start > range.end || mark.end < range.start {
                    continue;
                }
                let xa = self.x_of(i, mark.start.max(range.start));
                let xb = self.x_of(i, mark.end.min(range.end)).max(xa + px(2.0));
                layer.quad(
                    Quad::filled(
                        Rect::new(
                            ((area.min_x() + xa).round(), top + px(1.0)),
                            ((xb - xa).round(), line_h - px(2.0)),
                        ),
                        p.accent.with_alpha(MARK_FILL),
                    )
                    .rounded(px(2.0))
                    .bordered(ds.line(), p.accent.with_alpha(MARK_EDGE)),
                );
            }
            let line = &self.text[range.clone()];
            let baseline = ds::optical_baseline(top, line_h, &font);
            match self.code.as_deref() {
                Some(extension) => {
                    let source = untabbed(line);
                    let spec = crate::code_tokens::CodeLine {
                        source: &source,
                        extension,
                        font: &font,
                        x: area.min_x(),
                        baseline,
                        palette: p,
                        max_x: area.max_x() + px(2.0),
                    };
                    crate::code_tokens::draw_code(layer, text, spec);
                }
                None => {
                    let shaped = text.shape_line(line, &font);
                    draw_text(layer, (&shaped, (area.min_x(), baseline), p.text));
                }
            }
            if spec.focused && i == caret_line {
                let x = area.min_x() + self.x_of(i, self.cursor);
                ui_kit::caret::paint(
                    layer,
                    ui_kit::caret::CaretPaint {
                        id: std::ptr::from_ref(self) as u64,
                        cell: Rect::new(
                            (x.round(), top + px(2.0)),
                            (px(1.5).max(1.0), line_h - px(4.0)),
                        ),
                        color: p.caret,
                        scale: 1.0,
                        shape: Some(theming::caret::CaretShape::Bar),
                        thickness: Some(px(1.5).max(1.0)),
                        steady: false,
                    },
                );
            }
        }
        // The subject's length, once it nears its limit.
        if let Some(limit) = spec.subject_limit {
            let subject = self.text.split('\n').next().unwrap_or_default().chars().count();
            if subject > limit * 2 / 3 {
                let small = ds.ui_font(-2.0);
                let label = format!("{subject}/{limit}");
                let shaped = text.shape_line(&label, &small);
                let color = if subject > limit { p.warning } else { p.text_muted.with_alpha(0.7) };
                let layer = scene.push_layer(Some(rect));
                draw_text(
                    layer,
                    (
                        &shaped,
                        (
                            rect.max_x() - pad - px(LANE) - shaped.width,
                            rect.min_y() + pad * 0.5 + small.size,
                        ),
                        color,
                    ),
                );
            }
        }
        self.bar.set_auto_hiding(true);
        let lane =
            Rect::new((rect.min_x(), area.min_y()), (rect.size.width - px(2.0), area.size.height));
        self.bar.paint(scene, (p, ds.scale), (lane, content, self.scroll));
    }
}

/// A field of several lines as a form's control: a press puts the caret (⇧ extends, two a
/// word, three a line), a drag selects, its scrollbar's thumb is held; with the focus it
/// takes the text, the editing keys (↵ a new line) and the edit commands.
impl crate::control::Control for MultilineField {
    fn hit(&self, p: Point) -> bool {
        self.contains(p)
    }

    fn press_with(
        &mut self,
        p: Point,
        clicks: u32,
        mods: crate::PressMods,
    ) -> crate::control::Press {
        if MultilineField::press(self, p, clicks, mods.shift) {
            crate::control::Press::Held
        } else {
            crate::control::Press::Ignored
        }
    }

    fn drag(&mut self, p: Point) -> bool {
        MultilineField::drag(self, p)
    }

    fn release(&mut self) -> bool {
        MultilineField::release(self)
    }

    fn hover(&mut self, p: Option<Point>) -> bool {
        MultilineField::hover(self, p.unwrap_or(crate::control::NOWHERE))
    }

    fn cursor(&self, _p: Point) -> Option<crate::ViewerCursor> {
        Some(crate::ViewerCursor::Text)
    }

    fn scroll(&mut self, _dx: f32, dy: f32) -> bool {
        self.scroll_by(dy)
    }

    fn focusable(&self) -> bool {
        true
    }

    fn key(&mut self, key: crate::ViewerKey, reach: crate::KeyReach) -> bool {
        use crate::ViewerKey;
        let crate::KeyReach { word, extend } = reach;
        match key {
            ViewerKey::Backspace => self.backspace(word),
            ViewerKey::Delete => self.delete(),
            ViewerKey::Left => self.left(word, extend),
            ViewerKey::Right => self.right(word, extend),
            ViewerKey::Up => self.vertical(false, extend),
            ViewerKey::Down => self.vertical(true, extend),
            ViewerKey::Home => self.home(word, extend),
            ViewerKey::End => self.end(word, extend),
            ViewerKey::Enter => self.newline(),
            _ => return false,
        }
        true
    }

    fn text(&mut self, typed: &str) -> bool {
        self.insert(typed);
        true
    }

    fn selected_text(&self) -> Option<String> {
        Some(MultilineField::selected_text(self).to_owned()).filter(|s| !s.is_empty())
    }

    /// The edit commands every field runs (`ui_kit::EditableText`).
    fn command(&mut self, id: &str) -> bool {
        self.edit_command(id).is_some_and(|e| e.used)
    }

    fn frame_deadline(&self) -> Option<std::time::Instant> {
        self.next_frame()
    }
}

/// The few operations the edit commands and the text transforms are made of
/// (`ui_kit::EditableText`: written once for every field).
impl ui_kit::EditableText for MultilineField {
    fn editable_text(&self) -> &str {
        &self.text
    }

    fn ends(&self) -> (usize, usize) {
        (self.anchor, self.cursor)
    }

    fn set_ends(&mut self, anchor: usize, caret: usize) {
        (self.anchor, self.cursor) = (anchor.min(self.text.len()), caret.min(self.text.len()));
        self.typing = false;
        self.reveal = true;
    }

    fn replace(&mut self, text: &str) {
        self.insert(text);
    }

    fn undo_step(&mut self) -> bool {
        self.undo()
    }

    fn redo_step(&mut self) -> bool {
        self.redo()
    }
}

impl MultilineField {
    /// Edit command `id` run on the field (`ui_kit::EditableText::edit_command`).
    pub fn edit_command(&mut self, id: &str) -> Option<ui_kit::Edited> {
        ui_kit::EditableText::edit_command(self, id)
    }
}

#[cfg(test)]
#[path = "../tests/unit/multiline.rs"]
mod tests;
