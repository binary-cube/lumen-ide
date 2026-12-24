//! Editing commands. They all work on all cursors (multi-cursor).

mod transform;
pub use transform::*;
mod lines;
pub use lines::*;
mod selection;
pub use selection::*;
use std::ops::Range;

use crate::domain::document::{Document, Indent};
use crate::domain::edit::{Edit, Transaction};
use crate::domain::history::EditKind;
use crate::domain::movement::{self, Motion};
use crate::domain::selection::{Selection, Selections};

/// Pairs auto-closed on Enter (a cursor between them produces an indented block).
const BRACKETS: &[(char, char)] = &[('{', '}'), ('(', ')'), ('[', ']')];

/// Inserts text at each cursor, replacing the selections.
pub fn insert_text(doc: &mut Document, text: &str) {
    if text.is_empty() {
        return;
    }
    let edits = doc.selections().iter().map(|s| Edit::new(s.range(), text)).collect();
    let kind = if text.chars().count() == 1 && text != "\n" {
        EditKind::Typing
    } else {
        EditKind::Command
    };
    doc.apply(Transaction::new(edits), None, kind);
}

/// Replaces `range` with `text` (the cursors follow), as part of the typing: one undo step
/// with it (a line re-indented as a closing tag is typed).
pub fn replace_range(doc: &mut Document, range: Range<usize>, text: &str) {
    doc.apply(Transaction::new(vec![Edit::new(range, text)]), None, EditKind::Typing);
}

/// A typed character, with auto-closed pairs:
/// - `(` `[` `{` and the `quotes` are auto-closed if the cursor is followed by whitespace,
///   end of line or a closing bracket (not in the middle of a word);
/// - a closing character typed right before an existing one just steps over it;
/// - over a selection, the pair wraps it;
/// - quotes are not doubled next to letters (`don't`).
pub fn type_char(doc: &mut Document, c: char, quotes: &[char]) {
    let buffer = doc.buffer();
    let close_of = |c: char| BRACKETS.iter().find(|(o, _)| *o == c).map(|(_, cl)| *cl);
    let is_closer = |c: char| BRACKETS.iter().any(|(_, cl)| *cl == c);
    let quote = quotes.contains(&c);
    let mut edits = Vec::new();
    let mut cursors = Vec::new();
    let mut delta: isize = 0;
    for sel in doc.selections().iter() {
        let range = sel.range();
        let before = buffer.char_before(range.start);
        let after = buffer.char_after(range.end);
        let shift = |offset: usize| (offset as isize + delta) as usize;
        let pair = close_of(c).or(quote.then_some(c));
        // Over a selection: wrap it.
        if !sel.is_empty()
            && let Some(close) = pair
        {
            let inner = buffer.slice(range.clone());
            let start = shift(range.start);
            cursors.push(Selection::new(start + c.len_utf8(), start + c.len_utf8() + inner.len()));
            delta += (c.len_utf8() + close.len_utf8()) as isize;
            edits.push(Edit::new(range, format!("{c}{inner}{close}")));
            continue;
        }
        // An existing closing character: just step over it.
        if sel.is_empty() && after == Some(c) && (is_closer(c) || quote) {
            cursors.push(Selection::cursor(shift(range.end) + c.len_utf8()));
            continue;
        }
        // A closer typed first on its line: the line goes back to its opener's indentation.
        if sel.is_empty()
            && let Some((open, _)) = BRACKETS.iter().find(|(_, cl)| *cl == c)
        {
            let line_start = buffer.line_start(buffer.line_of(range.start));
            let leading = buffer.slice(line_start..range.start);
            let opener = (!leading.is_empty() && leading.chars().all(|ch| ch == ' ' || ch == '\t'))
                .then(|| unmatched_opener(&buffer.slice(0..line_start), *open, c))
                .flatten();
            if let Some(at) = opener {
                let indent: String = buffer
                    .line_text(buffer.line_of(at))
                    .chars()
                    .take_while(|ch| *ch == ' ' || *ch == '\t')
                    .collect();
                if indent != leading {
                    let text = format!("{indent}{c}");
                    cursors.push(Selection::cursor(shift(line_start) + text.len()));
                    delta += text.len() as isize - leading.len() as isize;
                    edits.push(Edit::new(line_start..range.start, text));
                    continue;
                }
            }
        }
        let free_after =
            after.is_none_or(|a| a.is_whitespace() || is_closer(a) || matches!(a, ',' | ';' | ':'));
        let word = |ch: Option<char>| ch.is_some_and(|x| x.is_alphanumeric() || x == '_');
        let auto = match pair {
            Some(_) if quote => free_after && !word(before) && before != Some(c),
            Some(_) => free_after,
            None => false,
        };
        let text = match (auto, pair) {
            (true, Some(close)) => format!("{c}{close}"),
            _ => c.to_string(),
        };
        let start = shift(range.start);
        cursors.push(Selection::cursor(start + c.len_utf8()));
        delta += text.len() as isize - range.len() as isize;
        edits.push(Edit::new(range, text));
    }
    let primary = doc.selections().primary_index();
    let selections = Selections::new(cursors, primary);
    if edits.is_empty() {
        doc.set_selections(selections);
    } else {
        doc.apply(Transaction::new(edits), Some(selections), EditKind::Typing);
    }
}

/// Enter: new line with the current line's indentation; after `{` / `(` / `[` adds a level,
/// and if the closing bracket follows, moves it to the next line. If the opening
/// bracket has no pair yet (e.g. `function a() {` + Enter), the closing one is added on
/// the line after.
pub fn newline(doc: &mut Document) {
    newline_with(doc, &|_| None);
}

/// Enter, the syntax tree knowing better: `base_of(offset)` is the indentation of the line
/// where the innermost block still open at `offset` starts (`None`: unknown — the text's
/// rules above). The new line goes one level in from that base, or stays at it when it
/// starts with what closes the block (`}`, `]`, `)`, `</…>`); between a pair (`{|}`,
/// `<div>|</div>`) the closer gets its own line at the base.
pub fn newline_with(doc: &mut Document, base_of: &dyn Fn(usize) -> Option<String>) {
    let buffer = doc.buffer();
    let unit = doc.indent().unit();
    let mut edits = Vec::new();
    let mut cursors = Vec::new();
    let mut delta: isize = 0;
    for sel in doc.selections().iter() {
        let range = sel.range();
        let line = buffer.line_of(range.start);
        let text = buffer.line_text(line);
        let col = range.start - buffer.line_start(line);
        let indent: String = text[..col].chars().take_while(|c| *c == ' ' || *c == '\t').collect();

        let before = buffer.char_before(range.start);
        let after = buffer.char_after(range.end);
        let opens = before.and_then(|b| BRACKETS.iter().find(|(o, _)| *o == b));
        let mut insert = format!("\n{indent}");
        let mut cursor_offset = insert.len();
        let line_before = &text[..col.min(text.len())];
        let rest = &text[col.min(text.len())..];
        let next_line = buffer.line_text((line + 1).min(buffer.line_count().saturating_sub(1)));
        let doc_line = line_before.trim_start();
        if line_before.trim_end().ends_with("/**") && rest.trim().is_empty() {
            // `/**` + Enter: the doc block is closed, the cursor goes inside it.
            insert = format!("\n{indent} * ");
            cursor_offset = insert.len();
            if !next_line.trim_start().starts_with('*') || line + 1 >= buffer.line_count() {
                insert.push_str(&format!("\n{indent} */"));
            }
        } else if (doc_line.starts_with("* ") || doc_line == "*" || doc_line.starts_with("/*"))
            && !doc_line.contains("*/")
            && !line_before.trim_end().ends_with("/*")
        {
            // Inside a block comment: the next line continues with `* `.
            let star = if doc_line.starts_with("/*") { " * " } else { "* " };
            insert = format!("\n{indent}{star}");
            cursor_offset = insert.len();
        } else if let Some(base) = base_of(range.start) {
            (insert, cursor_offset) =
                on_base((&base, &unit), (rest.trim_start(), before, after), (opens, buffer));
        } else if let Some((open, close)) = opens {
            insert.push_str(&unit);
            cursor_offset = insert.len();
            let rest_empty = text[col.min(text.len())..].trim().is_empty();
            if after == Some(*close) {
                insert.push('\n');
                insert.push_str(&indent);
            } else if rest_empty && unbalanced(buffer.chunks().flat_map(str::chars), *open, *close)
            {
                insert.push('\n');
                insert.push_str(&indent);
                insert.push(*close);
            }
        }
        let start = (range.start as isize + delta) as usize;
        cursors.push(Selection::cursor(start + cursor_offset));
        delta += insert.len() as isize - range.len() as isize;
        edits.push(Edit::new(range, insert));
    }
    let primary = doc.selections().primary_index();
    doc.apply(Transaction::new(edits), Some(Selections::new(cursors, primary)), EditKind::Command);
}

/// Enter where the syntax tree knows the block's base: the text put and where the cursor goes
/// in it. Between a pair: inside one level in, the closer on its own line at the base; before
/// a closer: at the base; else one level in (and a missing closer added below).
fn on_base(
    (base, unit): (&str, &str),
    (rest, before, after): (&str, Option<char>, Option<char>),
    (opens, buffer): (Option<&(char, char)>, &crate::TextBuffer),
) -> (String, usize) {
    let closes = rest.starts_with([')', ']', '}']) || rest.starts_with("</");
    let pair = opens.is_some_and(|(_, close)| after == Some(*close))
        || (before == Some('>') && rest.starts_with("</"));
    if pair {
        let insert = format!("\n{base}{unit}");
        let at = insert.len();
        (format!("{insert}\n{base}"), at)
    } else if closes {
        let insert = format!("\n{base}");
        let at = insert.len();
        (insert, at)
    } else {
        let mut insert = format!("\n{base}{unit}");
        let at = insert.len();
        // `function a() {` + Enter with no `}` yet: added below, at the base.
        if let Some((open, close)) = opens
            && rest.is_empty()
            && unbalanced(buffer.chunks().flat_map(str::chars), *open, *close)
        {
            insert.push_str(&format!("\n{base}{close}"));
        }
        (insert, at)
    }
}

/// Where the last `open` bracket not closed in `text` is (ignoring strings and single-line
/// comments, approximately): what a `close` typed after it closes.
fn unmatched_opener(text: &str, open: char, close: char) -> Option<usize> {
    let mut stack = Vec::new();
    let mut quote: Option<char> = None;
    let mut escaped = false;
    let mut chars = text.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        if let Some(q) = quote {
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == q || c == '\n' {
                quote = None;
            }
            continue;
        }
        match c {
            '"' | '\'' | '`' => quote = Some(c),
            '/' if chars.peek().is_some_and(|(_, n)| *n == '/') => {
                for (_, n) in chars.by_ref() {
                    if n == '\n' {
                        break;
                    }
                }
            }
            c if c == open => stack.push(i),
            c if c == close => {
                stack.pop();
            }
            _ => {}
        }
    }
    stack.pop()
}

/// More `open` brackets than `close` in the text (ignoring strings and
/// single-line comments, approximately): auto-closing on Enter doesn't double a
/// bracket already closed further down. Read straight from the buffer (no copy of the file).
fn unbalanced(text: impl Iterator<Item = char>, open: char, close: char) -> bool {
    let mut depth: isize = 0;
    let mut quote: Option<char> = None;
    let mut escaped = false;
    let mut chars = text.peekable();
    while let Some(c) = chars.next() {
        if let Some(q) = quote {
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == q || c == '\n' {
                quote = None;
            }
            continue;
        }
        match c {
            '"' | '\'' | '`' => quote = Some(c),
            '/' if chars.peek() == Some(&'/') => {
                for n in chars.by_ref() {
                    if n == '\n' {
                        break;
                    }
                }
            }
            c if c == open => depth += 1,
            c if c == close => depth -= 1,
            _ => {}
        }
    }
    depth > 0
}

/// Backspace: deletes the selection, otherwise the previous grapheme; in indentation made of
/// spaces, deletes back to the previous level. Inside an empty pair (`(|)`, `"|"`) deletes
/// both characters.
pub fn backspace(doc: &mut Document) {
    let buffer = doc.buffer();
    let empty_pair = |offset: usize| {
        let (before, after) = (buffer.char_before(offset), buffer.char_after(offset));
        matches!(
            (before, after),
            (Some('('), Some(')'))
                | (Some('['), Some(']'))
                | (Some('{'), Some('}'))
                | (Some('"'), Some('"'))
                | (Some('\''), Some('\''))
                | (Some('`'), Some('`'))
        )
    };
    let width = match doc.indent() {
        Indent::Spaces(n) => n as usize,
        Indent::Tabs => 1,
    };
    let edits = doc
        .selections()
        .iter()
        .map(|s| {
            if !s.is_empty() {
                return Edit::new(s.range(), "");
            }
            if empty_pair(s.head) {
                return Edit::new(s.head - 1..s.head + 1, "");
            }
            let line = buffer.line_of(s.head);
            let start = buffer.line_start(line);
            let before = buffer.slice(start..s.head);
            let col = before.len();
            if col > 0 && width > 1 && before.bytes().all(|b| b == b' ') {
                let remove = match col % width {
                    0 => width,
                    r => r,
                };
                return Edit::new(s.head - remove..s.head, "");
            }
            Edit::new(movement::prev_grapheme(buffer, s.head)..s.head, "")
        })
        .collect();
    doc.apply(Transaction::new(edits), None, EditKind::Deletion);
}

/// Delete: deletes the selection or the next grapheme.
pub fn delete_forward(doc: &mut Document) {
    let buffer = doc.buffer();
    let edits = doc
        .selections()
        .iter()
        .map(|s| {
            if s.is_empty() {
                Edit::new(s.head..movement::next_grapheme(buffer, s.head), "")
            } else {
                Edit::new(s.range(), "")
            }
        })
        .collect();
    doc.apply(Transaction::new(edits), None, EditKind::Deletion);
}

/// Deletes back to the start of the word (Alt/Ctrl+Backspace).
pub fn delete_word_left(doc: &mut Document) {
    let buffer = doc.buffer();
    let edits = doc
        .selections()
        .iter()
        .map(|s| {
            if s.is_empty() {
                Edit::new(movement::word_left(buffer, s.head)..s.head, "")
            } else {
                Edit::new(s.range(), "")
            }
        })
        .collect();
    doc.apply(Transaction::new(edits), None, EditKind::Command);
}

/// Deletes the lines touched by the cursors (Cmd/Ctrl+Backspace).
pub fn delete_lines(doc: &mut Document) {
    let buffer = doc.buffer();
    let edits = line_ranges(doc)
        .into_iter()
        .map(|(first, last)| {
            let start = buffer.line_start(first);
            let end = if last + 1 < buffer.line_count() {
                buffer.line_start(last + 1)
            } else if first > 0 {
                // Last line: also delete the `\n` before it.
                return Edit::new(buffer.line_end(first - 1)..buffer.line_end(last), "");
            } else {
                buffer.line_end(last)
            };
            Edit::new(start..end, "")
        })
        .collect();
    doc.apply(Transaction::new(edits), None, EditKind::Command);
}

/// Duplicates the selection, or the current line if nothing is selected (Cmd/Ctrl+D).
pub fn duplicate(doc: &mut Document) {
    let buffer = doc.buffer();
    let mut edits = Vec::new();
    let mut cursors = Vec::new();
    let mut delta: isize = 0;
    for s in doc.selections().iter() {
        if s.is_empty() {
            // A collapsed region's line: the region with it.
            let line = buffer.line_of(s.head);
            let (first, last) = doc.grow_lines(line, line);
            let (start, end) = (buffer.line_start(first), buffer.line_end(last));
            let text = format!("\n{}", buffer.slice(start..end));
            let head = (s.head as isize + delta) as usize + text.len();
            cursors.push(Selection::cursor(head));
            delta += text.len() as isize;
            edits.push(Edit::new(end..end, text));
        } else {
            let r = s.range();
            let text = buffer.slice(r.clone());
            let start = (r.end as isize + delta) as usize;
            cursors.push(Selection::new(start, start + text.len()));
            delta += text.len() as isize;
            edits.push(Edit::new(r.end..r.end, text));
        }
    }
    let primary = doc.selections().primary_index();
    doc.apply(Transaction::new(edits), Some(Selections::new(cursors, primary)), EditKind::Command);
}

/// Tab: with a multi-line selection indents the lines; otherwise inserts indentation
/// up to the next level.
pub fn indent(doc: &mut Document) {
    let multiline = doc.selections().iter().any(|s| {
        let r = s.range();
        doc.buffer().line_of(r.start) != doc.buffer().line_of(r.end)
    });
    if multiline {
        return shift_lines(doc, true);
    }
    let buffer = doc.buffer();
    let tab = doc.tab_width();
    let edits = doc
        .selections()
        .iter()
        .map(|s| {
            let text = match doc.indent() {
                Indent::Tabs => "\t".to_owned(),
                Indent::Spaces(n) => {
                    let col = movement::visual_column(buffer, s.range().start, tab);
                    " ".repeat((u32::from(n) - col % u32::from(n)) as usize)
                }
            };
            Edit::new(s.range(), text)
        })
        .collect();
    doc.apply(Transaction::new(edits), None, EditKind::Command);
}

/// Shift+Tab: removes one indentation level from the touched lines.
pub fn outdent(doc: &mut Document) {
    shift_lines(doc, false);
}

fn shift_lines(doc: &mut Document, right: bool) {
    let buffer = doc.buffer();
    let unit = doc.indent().unit();
    let mut edits = Vec::new();
    for (first, last) in line_ranges(doc) {
        for line in first..=last {
            let start = buffer.line_start(line);
            let text = buffer.line_text(line);
            if right {
                if !text.trim().is_empty() {
                    edits.push(Edit::new(start..start, unit.clone()));
                }
            } else {
                let remove = if text.starts_with('\t') {
                    1
                } else {
                    text.bytes().take(unit.len().max(1)).take_while(|b| *b == b' ').count()
                };
                if remove > 0 {
                    edits.push(Edit::new(start..start + remove, ""));
                }
            }
        }
    }
    // Selections are mapped through the transaction, so they stay on the same lines.
    doc.apply(Transaction::new(edits), None, EditKind::Command);
}

/// Moves all cursors. With `extend`, selections are extended instead of collapsed.
pub fn move_cursors(doc: &mut Document, motion: Motion, extend: bool) {
    let buffer = doc.buffer();
    let tab = doc.tab_width();
    let selections = doc.selections().transform(|s| {
        // Left/right without Shift on a selection: the cursor jumps to its end.
        if !extend && !s.is_empty() {
            match motion {
                Motion::Left => return Selection::cursor(s.range().start),
                Motion::Right => return Selection::cursor(s.range().end),
                _ => {}
            }
        }
        let (head, goal) = movement::move_head(buffer, (s.head, s.goal), (motion, tab));
        let anchor = if extend { s.anchor } else { head };
        Selection { anchor, head, goal }
    });
    doc.set_selections(selections);
}

#[cfg(test)]
#[path = "../../tests/unit/application/commands.rs"]
mod tests;
