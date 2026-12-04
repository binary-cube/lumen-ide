//! A jump's filter: the consoles by their names first, then by their texts (a little of each:
//! [`TEXT_MAX`]), matched fuzzily; for a text, the line that matched and what matched in it.

use kernel::FuzzyStyle;

/// The most bytes of a console's text looked at by the filter.
pub const TEXT_MAX: usize = 256 * 1024;

/// A console found by the filter: which (its index), the name's characters matched (byte
/// ranges), the line of its text that matched (trimmed) with what matched in it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub index: usize,
    pub name_lit: Vec<std::ops::Range<usize>>,
    pub line: Option<(String, Vec<std::ops::Range<usize>>)>,
    score: i32,
}

/// Names break into words at these (`orders_by_day`, `report-2`).
const NAMES: FuzzyStyle = FuzzyStyle {
    separators: &['_', '-', ' ', '.'],
    consecutive_bonus: 5,
    boundary_bonus: 8,
    gap_penalty: true,
    prefer_boundaries: true,
};

/// A text's words (SQL).
const TEXTS: FuzzyStyle = FuzzyStyle {
    separators: &[' ', '\t', '.', ',', '(', ')', '_', '"', '\'', '='],
    consecutive_bonus: 5,
    boundary_bonus: 6,
    gap_penalty: true,
    prefer_boundaries: true,
};

/// The positions `fuzzy_match` gives, as byte ranges of their characters.
fn ranges(text: &str, positions: &[usize]) -> Vec<std::ops::Range<usize>> {
    positions
        .iter()
        .map(|&at| at..at + text[at..].chars().next().map_or(1, char::len_utf8))
        .collect()
}

/// The first line of `text` that matches `query` (lowercase characters): one holding it
/// whole first (any case), else one holding its characters close together (within three
/// times its length). The line trimmed, what matched in it, the score.
fn line_match(text: &str, query: &[char]) -> Option<(String, Vec<std::ops::Range<usize>>, i32)> {
    let mut end = text.len().min(TEXT_MAX);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    let text = &text[..end];
    let needle: String = query.iter().collect();
    let trimmed = |line: &str| {
        let lead = line.len() - line.trim_start().len();
        (line.trim().to_owned(), lead)
    };
    for line in text.lines() {
        let lower = line.to_lowercase();
        if lower.len() == line.len()
            && let Some(at) = lower.find(&needle)
        {
            let (shown, lead) = trimmed(line);
            // The places lit in the line: here only the one found.
            #[allow(clippy::single_range_in_vec_init)]
            let lit = vec![at - lead..at - lead + needle.len()];
            return Some((shown, lit, 40));
        }
    }
    let span = query.len() * 3 + 2;
    for line in text.lines() {
        // From each of the first character's places (a few), the closest match.
        let lower = line.to_lowercase();
        if lower.len() != line.len() {
            continue;
        }
        let starts = lower.match_indices(query[0]).map(|(at, _)| at).take(32);
        let close = starts.filter_map(|start| {
            let (score, positions) = kernel::fuzzy_match(&line[start..], query, &TEXTS)?;
            let (first, last) = (positions[0], *positions.last().unwrap_or(&positions[0]));
            (last - first <= span)
                .then(|| (score, positions.into_iter().map(|p| p + start).collect::<Vec<_>>()))
        });
        let Some((score, positions)) = close.max_by_key(|(score, _)| *score) else { continue };
        let (shown, lead) = trimmed(line);
        let lit = ranges(line, &positions)
            .into_iter()
            .filter(|r| r.start >= lead)
            .map(|r| r.start - lead..r.end - lead)
            .collect();
        return Some((shown, lit, score));
    }
    None
}

/// The consoles `query` finds among `items` (their names, their texts when known), the best
/// first (a name's match before a text's, then by score, then in their order); an empty
/// query: all of them, in their order.
pub fn filter(query: &str, items: &[(&str, Option<&str>)]) -> Vec<Found> {
    let query: Vec<char> =
        query.trim().chars().flat_map(char::to_lowercase).filter(|c| !c.is_whitespace()).collect();
    if query.is_empty() {
        return (0..items.len())
            .map(|index| Found { index, name_lit: Vec::new(), line: None, score: 0 })
            .collect();
    }
    let mut found: Vec<Found> = items
        .iter()
        .enumerate()
        .filter_map(|(index, (name, text))| {
            let by_name = kernel::fuzzy_match(name, &query, &NAMES);
            let by_text = text.and_then(|t| line_match(t, &query));
            if by_name.is_none() && by_text.is_none() {
                return None;
            }
            let name_score = by_name.as_ref().map_or(0, |(s, _)| 1000 + s * 2);
            let text_score = by_text.as_ref().map_or(0, |(_, _, s)| *s);
            Some(Found {
                index,
                name_lit: by_name.map(|(_, p)| ranges(name, &p)).unwrap_or_default(),
                line: by_text.map(|(line, lit, _)| (line, lit)),
                score: name_score + text_score,
            })
        })
        .collect();
    found.sort_by(|a, b| b.score.cmp(&a.score).then(a.index.cmp(&b.index)));
    found
}

#[cfg(test)]
#[path = "../tests/unit/jump.rs"]
mod tests;
