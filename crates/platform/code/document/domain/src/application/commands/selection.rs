//! The selections and the cursors: a click or a drag, a word or a line taken, moved up and down, occurrences added and dropped, cursors added in a column.

use super::*;

/// Click in text: moves the cursor, extends the selection (`extend`) or adds a cursor (`add`).
pub fn click(doc: &mut Document, (offset, extend, add): (usize, bool, bool)) {
    let selections = if add {
        doc.selections().add(Selection::cursor(offset))
    } else if extend {
        let p = doc.selections().primary();
        Selections::single(Selection::new(p.anchor, offset))
    } else {
        Selections::single(Selection::cursor(offset))
    };
    doc.set_selections(selections);
}

/// Moves the end of the primary selection (mouse dragging).
pub fn drag_to(doc: &mut Document, offset: usize) {
    let primary = doc.selections().primary();
    doc.set_selections(Selections::single(Selection::new(primary.anchor, offset)));
}

/// Dragging after a double / triple click: the selection covers the start unit (`origin`,
/// the word or line grabbed) and the unit under the cursor (`target`), without cutting them.
pub fn drag_extend(doc: &mut Document, origin: Range<usize>, target: Range<usize>) {
    let selection = if target.start < origin.start {
        Selection::new(origin.end, target.start)
    } else {
        Selection::new(origin.start, target.end.max(origin.end))
    };
    doc.set_selections(Selections::single(selection));
}

/// The word (or group of whitespace / punctuation) at `offset`. `word_chars` are
/// the characters that, besides letters, digits and `_`, are part of a word in the
/// current language (e.g. `$` in PHP, `-` in CSS).
pub fn word_range(doc: &Document, offset: usize, word_chars: &str) -> Range<usize> {
    let buffer = doc.buffer();
    let line = buffer.line_of(offset);
    let start = buffer.line_start(line);
    let text = buffer.line_text(line);
    let col = (offset - start).min(text.len());
    let class = |c: char| {
        if c.is_alphanumeric() || c == '_' || word_chars.contains(c) {
            0
        } else if c.is_whitespace() {
            1
        } else {
            2
        }
    };
    // A click right after a word (e.g. at its end) grabs that word.
    let after = text[col..].chars().next();
    let before = text[..col].chars().last();
    let target = match (before, after) {
        (Some(b), Some(a)) if class(a) != 0 && class(b) == 0 => b,
        (_, Some(a)) => a,
        (Some(b), None) => b,
        (None, None) => return offset..offset,
    };
    let cls = class(target);
    let from = text[..col]
        .char_indices()
        .rev()
        .take_while(|(_, c)| class(*c) == cls)
        .last()
        .map_or(col, |(i, _)| i);
    let to = text[col..]
        .char_indices()
        .take_while(|(_, c)| class(*c) == cls)
        .last()
        .map_or(col, |(i, c)| col + i + c.len_utf8());
    start + from..start + to
}

/// The line at `offset`, including `\n`.
pub fn line_range(doc: &Document, offset: usize) -> Range<usize> {
    let buffer = doc.buffer();
    let line = buffer.line_of(offset);
    let end = if line + 1 < buffer.line_count() {
        buffer.line_start(line + 1)
    } else {
        buffer.line_end(line)
    };
    buffer.line_start(line)..end
}

/// Double-click: selects the word at `offset` (see [`word_range`]).
pub fn select_word_at(doc: &mut Document, offset: usize, word_chars: &str) {
    let range = word_range(doc, offset, word_chars);
    doc.set_selections(Selections::single(Selection::new(range.start, range.end)));
}

/// Triple-click: selects the whole line, including `\n`.
pub fn select_line_at(doc: &mut Document, offset: usize) {
    let range = line_range(doc, offset);
    doc.set_selections(Selections::single(Selection::new(range.start, range.end)));
}

/// Moves the cursors vertically to the line given by `target` (e.g. skipping collapsed
/// regions), keeping the desired column. `None` = edge: the start / end of the document.
pub fn move_vertical(
    doc: &mut Document,
    (down, extend, target): (bool, bool, &dyn Fn(usize) -> Option<usize>),
) {
    let buffer = doc.buffer();
    let tab = doc.tab_width();
    let selections = doc.selections().transform(|s| {
        let goal = s.goal.unwrap_or_else(|| movement::visual_column(buffer, s.head, tab));
        let head = match target(buffer.line_of(s.head)) {
            Some(line) => movement::offset_at_column(buffer, (line, goal, tab)),
            None if down => buffer.len(),
            None => 0,
        };
        Selection { anchor: if extend { s.anchor } else { head }, head, goal: Some(goal) }
    });
    doc.set_selections(selections);
}

pub fn select_all(doc: &mut Document) {
    let len = doc.buffer().len();
    doc.set_selections(Selections::single(Selection::new(0, len)));
}

/// Keeps only the primary cursor (Escape).
pub fn collapse_to_primary(doc: &mut Document) -> bool {
    let s = doc.selections();
    if s.len() == 1 && s.primary().is_empty() {
        return false;
    }
    let head = s.primary().head;
    let next =
        if s.len() > 1 { s.only_primary() } else { Selections::single(Selection::cursor(head)) };
    doc.set_selections(next);
    true
}

/// Adds a cursor on the line above / below the primary cursor.
pub fn add_cursor_vertical(doc: &mut Document, down: bool) {
    let buffer = doc.buffer();
    let tab = doc.tab_width();
    let primary = doc.selections().primary();
    let motion = if down { Motion::Down } else { Motion::Up };
    let (head, goal) = movement::move_head(buffer, (primary.head, primary.goal), (motion, tab));
    if buffer.line_of(head) == buffer.line_of(primary.head) {
        return;
    }
    let next = doc.selections().add(Selection { anchor: head, head, goal });
    doc.set_selections(next);
}

/// Selects the next occurrence of the selected text (or of the word under the cursor).
pub fn select_next_occurrence(doc: &mut Document) {
    let buffer = doc.buffer();
    let primary = doc.selections().primary();
    if primary.is_empty() {
        let start = movement::word_left(
            buffer,
            movement::next_grapheme(buffer, primary.head).min(primary.head + 1),
        );
        let end = movement::word_right(buffer, start);
        if start < end {
            doc.set_selections(doc.selections().transform(|s| {
                if s.head == primary.head { Selection::new(start, end) } else { *s }
            }));
        }
        return;
    }
    let needle = buffer.slice(primary.range());
    let after = primary.range().end;
    // Searched over the text's chunks (a press doesn't copy a large file).
    let found = buffer
        .find(&needle, after)
        .or_else(|| buffer.find(&needle, 0))
        .filter(|&i| !doc.selections().iter().any(|s| s.range().start == i));
    if let Some(start) = found {
        let next = doc.selections().add(Selection::new(start, start + needle.len()));
        doc.set_selections(next);
    }
}

/// Selects all occurrences of the selected text (or of the word under the cursor), with
/// one cursor on each; the current one stays primary.
pub fn select_all_occurrences(doc: &mut Document) {
    if doc.selections().primary().is_empty() {
        select_next_occurrence(doc);
    }
    let primary = doc.selections().primary();
    if primary.is_empty() {
        return;
    }
    let buffer = doc.buffer();
    let needle = buffer.slice(primary.range());
    let items: Vec<Selection> =
        buffer.find_all(&needle).into_iter().map(|i| Selection::new(i, i + needle.len())).collect();
    if items.len() < 2 {
        return;
    }
    let current = items.iter().position(|s| s.range() == primary.range()).unwrap_or(0);
    doc.set_selections(Selections::new(items, current));
}

/// Drops the last added occurrence (the primary selection), if there are several.
pub fn unselect_occurrence(doc: &mut Document) {
    let selections = doc.selections();
    if selections.len() < 2 {
        return;
    }
    let primary = selections.primary_index();
    let items: Vec<Selection> =
        selections.iter().enumerate().filter(|(i, _)| *i != primary).map(|(_, s)| *s).collect();
    let next = primary.saturating_sub(1).min(items.len() - 1);
    doc.set_selections(Selections::new(items, next));
}

/// ⌥ + click: adds a cursor at `offset`, or removes it if one is already there (and it's not
/// the only one).
pub fn toggle_cursor(doc: &mut Document, offset: usize) {
    let selections = doc.selections();
    let existing = selections.iter().position(|s| s.is_empty() && s.head == offset);
    match existing {
        Some(i) if selections.len() > 1 => {
            let items: Vec<Selection> =
                selections.iter().enumerate().filter(|(j, _)| *j != i).map(|(_, s)| *s).collect();
            let primary = selections.primary_index().min(items.len() - 1);
            doc.set_selections(Selections::new(items, primary));
        }
        Some(_) => {}
        None => {
            let next = selections.add(Selection::cursor(offset));
            doc.set_selections(next);
        }
    }
}

/// Column selection (⌥ + drag): on each line between `anchor` and `head` (line,
/// column in characters), from one column to the other; shorter lines get only
/// the cursor at the end.
pub fn column_select(doc: &mut Document, anchor: (usize, usize), head: (usize, usize)) {
    let buffer = doc.buffer();
    let last = buffer.line_count().saturating_sub(1);
    let (l0, l1) = (anchor.0.min(head.0).min(last), anchor.0.max(head.0).min(last));
    let offset_of = |line: usize, col: usize| {
        let text = buffer.line_text(line);
        let byte = text.char_indices().nth(col).map_or(text.len(), |(b, _)| b);
        buffer.line_start(line) + byte
    };
    let mut items = Vec::new();
    for line in l0..=l1 {
        items.push(Selection::new(offset_of(line, anchor.1), offset_of(line, head.1)));
    }
    let primary = if head.0 >= anchor.0 { items.len() - 1 } else { 0 };
    doc.set_selections(Selections::new(items, primary));
}
