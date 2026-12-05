//! The commands on whole lines and the clipboard: copy, cut and paste, comments toggled, the cleanup before a save, lines swapped and moved.

use super::*;

/// The text to copy: the selections joined with `\n`; without a selection, the whole lines
/// (with `\n`).
pub fn copy(doc: &Document) -> String {
    let buffer = doc.buffer();
    if doc.selections().iter().all(Selection::is_empty) {
        return line_ranges(doc)
            .into_iter()
            .map(|(first, last)| {
                format!("{}\n", buffer.slice(buffer.line_start(first)..buffer.line_end(last)))
            })
            .collect();
    }
    doc.selections()
        .iter()
        .filter(|s| !s.is_empty())
        .map(|s| buffer.slice(s.range()))
        .collect::<Vec<_>>()
        .join("\n")
}

pub fn cut(doc: &mut Document) -> String {
    let text = copy(doc);
    if doc.selections().iter().all(Selection::is_empty) {
        delete_lines(doc);
    } else {
        let edits = doc.selections().iter().map(|s| Edit::new(s.range(), "")).collect();
        doc.apply(Transaction::new(edits), None, EditKind::Command);
    }
    text
}

/// Paste: if the text has one line per cursor, each cursor gets its own line.
pub fn paste(doc: &mut Document, text: &str) {
    let text = text.replace("\r\n", "\n");
    let count = doc.selections().len();
    let lines: Vec<&str> = text.trim_end_matches('\n').split('\n').collect();
    let edits = if count > 1 && lines.len() == count {
        doc.selections().iter().zip(lines).map(|(s, l)| Edit::new(s.range(), l)).collect()
    } else {
        doc.selections().iter().map(|s| Edit::new(s.range(), text.as_str())).collect()
    };
    doc.apply(Transaction::new(edits), None, EditKind::Command);
}

/// Comments / uncomments the lines touched by the cursors with a line comment
/// (e.g. `//`, `#`). If all non-empty lines are already commented, the comment is removed.
pub fn toggle_line_comment(doc: &mut Document, token: &str) {
    let buffer = doc.buffer();
    let mut edits = Vec::new();
    for (first, last) in line_ranges(doc) {
        let lines: Vec<(usize, String)> = (first..=last)
            .map(|l| (l, buffer.line_text(l)))
            .filter(|(_, t)| !t.trim().is_empty())
            .collect();
        if lines.is_empty() {
            continue;
        }
        let commented = lines.iter().all(|(_, t)| t.trim_start().starts_with(token));
        // The comment goes at the minimum indentation, so the block stays aligned.
        let indent = lines.iter().map(|(_, t)| t.len() - t.trim_start().len()).min().unwrap_or(0);
        for (line, text) in lines {
            let start = buffer.line_start(line);
            if commented {
                let at = text.len() - text.trim_start().len();
                let after = &text[at + token.len()..];
                let len = token.len() + usize::from(after.starts_with(' '));
                edits.push(Edit::new(start + at..start + at + len, ""));
            } else {
                edits.push(Edit::new(start + indent..start + indent, format!("{token} ")));
            }
        }
    }
    doc.apply(Transaction::new(edits), None, EditKind::Command);
}

/// Comments / uncomments with a block comment (e.g. `<!--` `-->`, `/*` `*/`):
/// the selection, or the current line's content if nothing is selected.
pub fn toggle_block_comment(doc: &mut Document, open: &str, close: &str) {
    let buffer = doc.buffer();
    let mut edits = Vec::new();
    for s in doc.selections().iter() {
        let range = if s.is_empty() {
            // A collapsed region's line: from its first line's content to its last's.
            let line = buffer.line_of(s.head);
            let (first, last) = doc.grow_lines(line, line);
            let (text, end_text) = (buffer.line_text(first), buffer.line_text(last));
            let start = buffer.line_start(first) + (text.len() - text.trim_start().len());
            start..buffer.line_start(last) + end_text.trim_end().len()
        } else {
            s.range()
        };
        let text = buffer.slice(range.clone());
        let trimmed = text.trim();
        if trimmed.starts_with(open)
            && trimmed.ends_with(close)
            && trimmed.len() >= open.len() + close.len()
        {
            let inner = &trimmed[open.len()..trimmed.len() - close.len()];
            let lead = text.len() - text.trim_start().len();
            let inner = inner.strip_prefix(' ').unwrap_or(inner);
            let inner = inner.strip_suffix(' ').unwrap_or(inner);
            edits.push(Edit::new(range.start + lead..range.start + lead + trimmed.len(), inner));
        } else if !range.is_empty() {
            edits.push(Edit::new(range.start..range.start, format!("{open} ")));
            edits.push(Edit::new(range.end..range.end, format!(" {close}")));
        }
    }
    doc.apply(Transaction::new(edits), None, EditKind::Command);
}

/// Cleanup before saving: trailing whitespace (except on lines with a
/// cursor, so freshly typed indentation doesn't vanish) and the final newline. A single undo
/// step; nothing if the document is already clean, or locked (saved as it is).
pub fn cleanup_for_save(doc: &mut Document) {
    if doc.is_read_only() {
        return;
    }
    let cleanup = doc.save_cleanup();
    let buffer = doc.buffer();
    let mut edits = Vec::new();
    // Over a large file, every line isn't walked on each save.
    if cleanup.trim_trailing_whitespace && !buffer.is_outside() {
        let cursor_lines: Vec<usize> =
            doc.selections().iter().map(|s| buffer.line_of(s.head)).collect();
        let mut line = String::new();
        for i in 0..buffer.line_count() {
            if cursor_lines.contains(&i) {
                continue;
            }
            buffer.write_line(i, &mut line);
            let trimmed = line.trim_end_matches([' ', '\t']).len();
            if trimmed < line.len() {
                let start = buffer.line_start(i);
                edits.push(Edit::new(start + trimmed..start + line.len(), ""));
            }
        }
    }
    let end = buffer.len();
    let final_newline = cleanup.insert_final_newline == Some(true)
        && !buffer.is_empty()
        && buffer.char_before(end) != Some('\n');
    if final_newline {
        edits.push(Edit::new(end..end, "\n"));
    }
    if !edits.is_empty() {
        doc.apply(Transaction::new(edits), None, EditKind::Command);
    }
    // A cursor at the end stays before the added newline (saving, e.g. automatically,
    // while typing on the last line doesn't move it).
    if final_newline {
        let new_end = doc.buffer().len();
        let selections = doc.selections().transform(|s| {
            let back = |o: usize| if o == new_end { o - 1 } else { o };
            Selection { anchor: back(s.anchor), head: back(s.head), goal: s.goal }
        });
        doc.set_selections(selections);
    }
}

/// The line ranges (first, last) touched by the cursors, without duplicates.
/// The lines of the primary selection (0-based, end exclusive); a selection ending at a
/// line's start doesn't take that line.
pub fn selected_lines(doc: &Document) -> Range<usize> {
    let buffer = doc.buffer();
    let r = doc.selections().primary().range();
    let first = buffer.line_of(r.start);
    let mut last = buffer.line_of(r.end);
    if last > first && r.end == buffer.line_start(last) {
        last -= 1;
    }
    let (first, last) = doc.grow_lines(first, last);
    first..last + 1
}

/// Lines `unit` and the lines `past` next to it (above or below) trade places — "Move
/// Line", "Move Statement": the lines between them stay between, the selections in `unit`
/// move with it. One undo step. `false` if the ranges don't make sense.
pub fn swap_lines(doc: &mut Document, unit: Range<usize>, past: Range<usize>) -> bool {
    let buffer = doc.buffer();
    let count = buffer.line_count();
    let overlap = unit.start < past.end && past.start < unit.end;
    if unit.is_empty() || past.is_empty() || overlap || unit.end > count || past.end > count {
        return false;
    }
    let up = past.start < unit.start;
    let (first, second) = if up { (&past, &unit) } else { (&unit, &past) };
    let lines =
        |r: &Range<usize>| buffer.slice(buffer.line_start(r.start)..buffer.line_end(r.end - 1));
    let gap = first.end..second.start;
    let mut text = lines(second);
    text.push('\n');
    if !gap.is_empty() {
        text.push_str(&lines(&gap));
        text.push('\n');
    }
    let moved_from = buffer.line_start(unit.start);
    let moved_end = buffer.line_end(unit.end - 1);
    let span = buffer.line_start(first.start)..buffer.line_end(second.end - 1);
    // Where the unit starts after: first when it goes up, after the rest when it goes down.
    let moved_to = if up { span.start } else { span.start + text.len() };
    text.push_str(&lines(first));
    let shift = |at: usize| {
        if (moved_from..=moved_end).contains(&at) { at - moved_from + moved_to } else { at }
    };
    let selections: Vec<Selection> =
        doc.selections().iter().map(|s| Selection::new(shift(s.anchor), shift(s.head))).collect();
    let primary = doc.selections().primary_index();
    doc.apply(
        Transaction::single(span, text),
        Some(Selections::new(selections, primary)),
        EditKind::Command,
    );
    true
}

/// "Move Line": the selected lines past the line above / below. `false` at the start /
/// the end of the text.
pub fn move_lines(doc: &mut Document, up: bool) -> bool {
    let unit = selected_lines(doc);
    let past = if up {
        let Some(above) = unit.start.checked_sub(1) else { return false };
        above..unit.start
    } else {
        if unit.end >= doc.buffer().line_count() {
            return false;
        }
        unit.end..unit.end + 1
    };
    swap_lines(doc, unit, past)
}

pub(super) fn line_ranges(doc: &Document) -> Vec<(usize, usize)> {
    let buffer = doc.buffer();
    let mut ranges: Vec<(usize, usize)> = Vec::new();
    for s in doc.selections().iter() {
        let r = s.range();
        let first = buffer.line_of(r.start);
        let mut last = buffer.line_of(r.end);
        // A selection ending at the start of a line doesn't include it.
        if last > first && r.end == buffer.line_start(last) {
            last -= 1;
        }
        // A collapsed region's lines go together.
        let (first, last) = doc.grow_lines(first, last);
        match ranges.last_mut() {
            Some(prev) if first <= prev.1 + 1 => prev.1 = prev.1.max(last),
            _ => ranges.push((first, last)),
        }
    }
    ranges
}
