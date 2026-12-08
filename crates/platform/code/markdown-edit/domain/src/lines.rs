//! Marks before lines (`# `, `- `, `1. `, `- [ ] `, `> `): put before every line the
//! selection touches, taken away when they all have it, a list's mark replacing another's.

use std::ops::Range;

use crate::Edit;

/// The deepest heading the button goes to before it goes back to text.
const DEEPEST: usize = 3;

/// A line's mark.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Marker {
    Bullet,
    Number,
    Task,
    Quote,
}

/// The whole lines `selection` touches (a selection ending at a line's start leaves that
/// line out).
pub(crate) fn line_range(text: &str, selection: Range<usize>) -> Range<usize> {
    let start = text[..selection.start].rfind('\n').map_or(0, |i| i + 1);
    let end_at = if selection.end > selection.start && text[..selection.end].ends_with('\n') {
        selection.end - 1
    } else {
        selection.end
    };
    let end = text[end_at..].find('\n').map_or(text.len(), |i| end_at + i);
    start..end.max(start)
}

/// A line's indentation and the list's mark after it (a bullet, a number, a task), as
/// written; the rest after them.
fn list_mark(line: &str) -> (&str, Option<(Marker, &str)>, &str) {
    let body = line.trim_start();
    let indent = &line[..line.len() - body.len()];
    for task in ["- [ ] ", "- [x] ", "- [X] ", "* [ ] ", "* [x] "] {
        if let Some(rest) = body.strip_prefix(task) {
            return (indent, Some((Marker::Task, &body[..task.len()])), rest);
        }
    }
    for bullet in ["- ", "* ", "+ "] {
        if let Some(rest) = body.strip_prefix(bullet) {
            return (indent, Some((Marker::Bullet, &body[..2])), rest);
        }
    }
    let digits = body.chars().take_while(char::is_ascii_digit).count();
    if digits > 0 && body[digits..].starts_with(". ") {
        return (indent, Some((Marker::Number, &body[..digits + 2])), &body[digits + 2..]);
    }
    (indent, None, body)
}

/// A line starts with `marker` (after its indentation).
fn has(line: &str, marker: Marker) -> bool {
    match marker {
        Marker::Quote => line.trim_start().starts_with('>'),
        list => list_mark(line).1.is_some_and(|(m, _)| m == list),
    }
}

/// Every line `selection` touches that holds something has `marker`.
pub(crate) fn marked(text: &str, selection: Range<usize>, marker: Marker) -> bool {
    let block = &text[line_range(text, selection)];
    let mut lines = block.split('\n').filter(|l| !l.trim().is_empty()).peekable();
    lines.peek().is_some() && lines.all(|l| has(l, marker))
}

/// `marker` toggled on the lines `selection` touches.
pub(crate) fn toggle(text: &str, selection: Range<usize>, marker: Marker) -> Option<Edit> {
    let lines = line_range(text, selection.clone());
    let block = &text[lines.clone()];
    let off = marked(text, selection.clone(), marker);
    let single = !block.contains('\n');
    let mut number = 0;
    let changed: Vec<String> = block
        .split('\n')
        .map(|line| {
            if line.trim().is_empty() && !single {
                return line.to_owned();
            }
            match (marker, off) {
                (Marker::Quote, true) => {
                    let body = line.trim_start();
                    let indent = &line[..line.len() - body.len()];
                    let rest =
                        body.strip_prefix("> ").or_else(|| body.strip_prefix('>')).unwrap_or(body);
                    format!("{indent}{rest}")
                }
                (Marker::Quote, false) => format!("> {line}"),
                (_, true) => {
                    let (indent, _, rest) = list_mark(line);
                    format!("{indent}{rest}")
                }
                (list, false) => {
                    let (indent, _, rest) = list_mark(line);
                    number += 1;
                    let mark = match list {
                        Marker::Bullet => "- ".to_owned(),
                        Marker::Number => format!("{number}. "),
                        Marker::Task => "- [ ] ".to_owned(),
                        Marker::Quote => String::new(),
                    };
                    format!("{indent}{mark}{rest}")
                }
            }
        })
        .collect();
    Some(replaced(text, (lines, changed.join("\n")), selection))
}

/// The lines in `lines` replaced by `new`: a cursor keeps its place in its line's text (it
/// moves with the marks), a selection takes the new lines whole.
fn replaced(text: &str, (lines, new): (Range<usize>, String), selection: Range<usize>) -> Edit {
    let len = new.len();
    let select = if selection.is_empty() {
        let first_old = text[lines.clone()].split('\n').next().unwrap_or_default();
        let first_new = new.split('\n').next().unwrap_or_default();
        let shift = first_new.len() as isize - first_old.len() as isize;
        let at = (selection.start as isize + shift)
            .clamp(lines.start as isize, (lines.start + first_new.len()) as isize);
        let mut at = at as usize;
        while !new.is_char_boundary(at - lines.start) {
            at -= 1;
        }
        at..at
    } else {
        lines.start..lines.start + len
    };
    Edit { range: lines, text: new, select }
}

/// The heading's level of the line at `at` (0: none).
pub(crate) fn heading_level(text: &str, at: usize) -> usize {
    let lines = line_range(text, at..at);
    level_of(&text[lines])
}

/// A line's heading level: its `#`s, if a space follows them.
fn level_of(line: &str) -> usize {
    let hashes = line.chars().take_while(|c| *c == '#').count();
    let spaced = line[hashes..].starts_with(' ') || line.len() == hashes;
    if hashes > 0 && hashes <= 6 && spaced { hashes } else { 0 }
}

/// The heading's level goes round on the lines `selection` touches (from the first's).
pub(crate) fn heading(text: &str, selection: Range<usize>) -> Option<Edit> {
    let lines = line_range(text, selection.clone());
    let block = &text[lines.clone()];
    let next = (level_of(block.split('\n').next().unwrap_or_default()) + 1) % (DEEPEST + 1);
    let changed: Vec<String> = block
        .split('\n')
        .map(|line| {
            let level = level_of(line);
            let rest = line[level..].trim_start_matches(' ');
            if line.trim().is_empty() && block.contains('\n') {
                return line.to_owned();
            }
            if next == 0 { rest.to_owned() } else { format!("{} {rest}", "#".repeat(next)) }
        })
        .collect();
    Some(replaced(text, (lines, changed.join("\n")), selection))
}
