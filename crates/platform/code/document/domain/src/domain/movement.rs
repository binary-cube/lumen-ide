//! Cursor movements: graphemes, words, lines, visual columns.

use unicode_segmentation::UnicodeSegmentation;

use super::buffer::TextBuffer;

/// The direction or target of a cursor movement.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Motion {
    Left,
    Right,
    Up,
    Down,
    WordLeft,
    WordRight,
    /// The line's first non-whitespace character; if already there, the start of the line.
    LineStart,
    LineEnd,
    DocumentStart,
    DocumentEnd,
    PageUp(u32),
    PageDown(u32),
}

/// How far into its line a movement reads around its offset (bytes): a step (a character, a
/// word, a column) never copies a long line whole (a minified file's: hundreds of megabytes).
pub const STEP_READ: usize = 64 * 1024;

/// How far before its offset a grapheme is looked for (a cluster it's inside), and after.
const CLUSTER_READ: usize = 1024;

/// The text of `line` between `from` and `to` (clamped to the line, on characters' starts),
/// and where it starts: what a movement reads of its line.
fn around(buffer: &TextBuffer, line: usize, (from, to): (usize, usize)) -> (usize, String) {
    let (start, end) = (buffer.line_start(line), buffer.line_end(line));
    let from = buffer.floor_char_boundary(from.clamp(start, end));
    let to = buffer.floor_char_boundary(to.clamp(from, end));
    (from, buffer.slice(from..to))
}

/// The grapheme boundary before `offset` (a composed emoji or a letter with a combining
/// diacritic are traversed in one step).
pub fn prev_grapheme(buffer: &TextBuffer, offset: usize) -> usize {
    let line = buffer.line_of(offset);
    let start = buffer.line_start(line);
    if offset <= start {
        return offset.saturating_sub(1).max(if line == 0 { 0 } else { start - 1 });
    }
    let (from, text) = around(buffer, line, (offset.saturating_sub(CLUSTER_READ), offset));
    let col = offset - from;
    text.grapheme_indices(true)
        .map(|(i, _)| i)
        .take_while(|&i| i < col)
        .last()
        .map_or(from, |i| from + i)
}

pub fn next_grapheme(buffer: &TextBuffer, offset: usize) -> usize {
    let line = buffer.line_of(offset);
    let end = buffer.line_end(line);
    if offset >= end {
        return if line + 1 < buffer.line_count() { buffer.line_start(line + 1) } else { end };
    }
    let window = (offset.saturating_sub(CLUSTER_READ), offset + CLUSTER_READ);
    let (from, text) = around(buffer, line, window);
    let col = offset - from;
    text.grapheme_indices(true)
        .map(|(i, g)| i + g.len())
        .find(|&i| i > col)
        .map_or(end, |i| from + i)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CharClass {
    Space,
    Word,
    Punct,
}

fn class(c: char) -> CharClass {
    if c.is_whitespace() {
        CharClass::Space
    } else if c.is_alphanumeric() || c == '_' {
        CharClass::Word
    } else {
        CharClass::Punct
    }
}

/// The start of the word to the left (skips whitespace, then characters of the same class).
pub fn word_left(buffer: &TextBuffer, offset: usize) -> usize {
    let line = buffer.line_of(offset);
    let start = buffer.line_start(line);
    if offset <= start {
        return prev_grapheme(buffer, offset);
    }
    let (from, text) = around(buffer, line, (offset.saturating_sub(STEP_READ), offset));
    let mut col = offset - from;
    let mut chars = text[..col].char_indices().rev().peekable();
    while let Some(&(i, c)) = chars.peek() {
        if class(c) != CharClass::Space {
            break;
        }
        col = i;
        chars.next();
    }
    if let Some(&(_, c)) = chars.peek() {
        let cls = class(c);
        for (i, c) in chars {
            if class(c) != cls {
                break;
            }
            col = i;
        }
    }
    from + col
}

/// The end of the word to the right.
pub fn word_right(buffer: &TextBuffer, offset: usize) -> usize {
    let line = buffer.line_of(offset);
    let end = buffer.line_end(line);
    if offset >= end {
        return next_grapheme(buffer, offset);
    }
    let (from, text) = around(buffer, line, (offset, offset + STEP_READ));
    let mut col = 0;
    let base = col;
    let mut chars = text[base..].char_indices().map(|(i, c)| (i + base, c)).peekable();
    while let Some(&(i, c)) = chars.peek() {
        if class(c) != CharClass::Space {
            break;
        }
        col = i + c.len_utf8();
        chars.next();
    }
    if let Some(&(_, c)) = chars.peek() {
        let cls = class(c);
        for (i, c) in chars {
            if class(c) != cls {
                break;
            }
            col = i + c.len_utf8();
        }
    }
    from + col
}

/// The visual column of an offset (tabs expand to the next multiple of `tab_width`). On a line
/// longer than [`STEP_READ`], its characters counted instead (from the index: a long line is
/// data, its tabs counted as one), as [`offset_at_column`] finds them back.
pub fn visual_column(buffer: &TextBuffer, offset: usize, tab_width: u32) -> u32 {
    let line = buffer.line_of(offset);
    let start = buffer.line_start(line);
    let end = buffer.line_end(line);
    let offset = offset.min(end);
    if end - start > STEP_READ {
        return u32::try_from(buffer.char_count(start..offset)).unwrap_or(u32::MAX);
    }
    visual_width(&buffer.slice(start..offset), tab_width)
}

pub fn visual_width(text: &str, tab_width: u32) -> u32 {
    text.chars()
        .fold(0, |col, c| if c == '\t' { col + tab_width - col % tab_width } else { col + 1 })
}

/// The offset on `line` at visual column `column` (or the end of the line).
pub fn offset_at_column(
    buffer: &TextBuffer,
    (line, column, tab_width): (usize, u32, u32),
) -> usize {
    let start = buffer.line_start(line);
    let end = buffer.line_end(line);
    // A long line: as [`visual_column`] counts it, by characters.
    if end - start > STEP_READ {
        return buffer.char_offset(start, (column as usize, end));
    }
    // A column is at least a character, a character at most four bytes.
    let (_, text) = around(buffer, line, (start, start + column as usize * 4 + 4));
    let mut col = 0;
    for (i, c) in text.char_indices() {
        let width = if c == '\t' { tab_width - col % tab_width } else { 1 };
        if col + width > column {
            // Halfway through a tab: go to the nearest edge.
            return start + if column - col > width / 2 { i + c.len_utf8() } else { i };
        }
        col += width;
    }
    start + text.len()
}

/// The target of a movement starting from `head`. Returns the new offset and the desired column.
pub fn move_head(
    buffer: &TextBuffer,
    (head, goal): (usize, Option<u32>),
    (motion, tab_width): (Motion, u32),
) -> (usize, Option<u32>) {
    let vertical = |lines: isize| {
        let goal = goal.unwrap_or_else(|| visual_column(buffer, head, tab_width));
        let line = buffer.line_of(head) as isize + lines;
        if line < 0 {
            return (0, Some(goal));
        }
        if line as usize >= buffer.line_count() {
            return (buffer.len(), Some(goal));
        }
        (offset_at_column(buffer, (line as usize, goal, tab_width)), Some(goal))
    };
    match motion {
        Motion::Left => (prev_grapheme(buffer, head), None),
        Motion::Right => (next_grapheme(buffer, head), None),
        Motion::Up => vertical(-1),
        Motion::Down => vertical(1),
        Motion::PageUp(n) => vertical(-(n as isize)),
        Motion::PageDown(n) => vertical(n as isize),
        Motion::WordLeft => (word_left(buffer, head), None),
        Motion::WordRight => (word_right(buffer, head), None),
        Motion::LineStart => {
            let line = buffer.line_of(head);
            let start = buffer.line_start(line);
            let (_, text) = around(buffer, line, (start, start + STEP_READ));
            let indent = start + (text.len() - text.trim_start().len());
            (if head == indent { start } else { indent }, None)
        }
        Motion::LineEnd => (buffer.line_end(buffer.line_of(head)), None),
        Motion::DocumentStart => (0, None),
        Motion::DocumentEnd => (buffer.len(), None),
    }
}

#[cfg(test)]
#[path = "../../tests/unit/domain/movement.rs"]
mod tests;
