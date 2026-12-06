//! Where a filter's text is found in a row's label, case aside and nothing allocated: what a
//! tree keeps when filtered, and what's drawn in the accent.

use std::ops::Range;

/// The most characters of a match drawn in the accent (a longer one: its first ones).
pub(crate) const MOST_MARKED: usize = 64;

/// The bytes of `label` where `query` (lowercase) is first found, case aside.
pub(crate) fn matched(label: &str, query: &str) -> Option<Range<usize>> {
    if query.is_empty() {
        return None;
    }
    label.char_indices().find_map(|(start, _)| {
        let mut folded = label[start..]
            .char_indices()
            .flat_map(|(at, c)| c.to_lowercase().map(move |low| (at + c.len_utf8(), low)));
        let mut end = start;
        for wanted in query.chars() {
            let (after, low) = folded.next()?;
            if low != wanted {
                return None;
            }
            end = start + after;
        }
        Some(start..end)
    })
}

/// The characters of `label` in `range`, by where each starts, written in `starts`; returns
/// how many.
pub(crate) fn char_starts(
    label: &str,
    range: Range<usize>,
    starts: &mut [usize; MOST_MARKED],
) -> usize {
    let Some(part) = label.get(range.clone()) else { return 0 };
    let mut n = 0;
    for (at, _) in part.char_indices().take(MOST_MARKED) {
        starts[n] = range.start + at;
        n += 1;
    }
    n
}
