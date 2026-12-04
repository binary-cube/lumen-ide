//! A text transform (`kernel::transforms`: a case changed…) run on the document: on each
//! selection, or the word at a cursor with nothing selected (when the transform says so); all
//! of them in one step (one undo), the transform deciding for every piece together.

use super::*;
use kernel::transforms::TextTransform;

/// The ranges changed: each selection, or the word at a cursor when `words` (none for a cursor
/// in spaces or punctuation), in order, those that overlap made one (two cursors in one word
/// change it once).
fn chosen(doc: &Document, words: bool) -> Vec<Range<usize>> {
    let mut ranges: Vec<Range<usize>> = doc
        .selections()
        .iter()
        .filter_map(|s| {
            if !s.is_empty() {
                return Some(s.range());
            }
            if !words {
                return None;
            }
            let word = word_range(doc, s.head, "");
            let letters = doc.buffer().slice(word.clone());
            letters.chars().any(char::is_alphanumeric).then_some(word)
        })
        .collect();
    ranges.sort_by_key(|r| (r.start, r.end));
    let mut merged: Vec<Range<usize>> = Vec::with_capacity(ranges.len());
    for range in ranges {
        match merged.last_mut() {
            Some(last) if range.start < last.end || range == *last => {
                last.end = last.end.max(range.end);
            }
            _ => merged.push(range),
        }
    }
    merged
}

/// A range changed: where it was, where its new text starts, and that text's length.
struct Changed {
    old: Range<usize>,
    start: usize,
    len: usize,
}

/// Where `pos` (before the change) is after it: moved by the ranges changed before it; inside
/// one, at the same offset in its new text (its end at the new text's end).
fn moved(pos: usize, changed: &[Changed]) -> usize {
    let mut delta: isize = 0;
    for c in changed {
        if pos < c.old.start {
            break;
        }
        if pos == c.old.end {
            return c.start + c.len;
        }
        if pos < c.old.end {
            return c.start + (pos - c.old.start).min(c.len);
        }
        delta = (c.start + c.len) as isize - c.old.end as isize;
    }
    pos.saturating_add_signed(delta)
}

/// Every selection (a cursor's word, when the transform works on it) changed by `transform`,
/// in one step. What was selected stays selected over its new text, the same way round; a
/// cursor stays where it was in its word.
pub fn transform(doc: &mut Document, transform: &TextTransform) {
    let buffer = doc.buffer();
    let ranges = chosen(doc, transform.word_at_caret);
    let texts: Vec<String> = ranges.iter().map(|r| buffer.slice(r.clone())).collect();
    let pieces: Vec<&str> = texts.iter().map(String::as_str).collect();
    let changed_texts = (transform.apply)(&pieces);
    // A transform giving back another count of pieces changes nothing (never a text lost).
    if changed_texts.len() != texts.len() {
        return;
    }
    let mut edits = Vec::new();
    let mut changed = Vec::with_capacity(ranges.len());
    let mut delta: isize = 0;
    for ((range, text), new) in ranges.iter().zip(&texts).zip(changed_texts) {
        let start = range.start.saturating_add_signed(delta);
        changed.push(Changed { old: range.clone(), start, len: new.len() });
        delta += new.len() as isize - range.len() as isize;
        if new != *text {
            edits.push(Edit::new(range.clone(), new));
        }
    }
    if edits.is_empty() {
        return;
    }
    let kept = doc
        .selections()
        .iter()
        .map(|s| match s.is_empty() {
            true => Selection::cursor(moved(s.head, &changed)),
            false => Selection::new(moved(s.anchor, &changed), moved(s.head, &changed)),
        })
        .collect();
    let primary = doc.selections().primary_index();
    doc.apply(Transaction::new(edits), Some(Selections::new(kept, primary)), EditKind::Command);
}

#[cfg(test)]
#[path = "../../../tests/unit/application/commands/transform.rs"]
mod tests;
