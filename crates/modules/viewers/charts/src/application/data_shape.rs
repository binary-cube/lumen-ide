//! Whether a text looks like data a chart can be made of (plan 108): "Open as Chart" is
//! offered on a selection only then, not on any code selected. A cheap look at its start
//! (what a menu opening can afford): JSON's opening bracket followed by what JSON puts there,
//! or a few lines split by the same number of one separator (CSV, TSV, `;`, `|`), none ending
//! as a line of code does.

/// How much of the text is looked at (bytes).
const LOOKED_AT: usize = 4096;

/// The lines compared for a separator (more are not needed to tell a table).
const LINES: usize = 5;

/// The separators a table's columns are split by.
const SEPARATORS: [char; 4] = [',', '\t', ';', '|'];

/// How a line of code ends (a statement, a block, a call): never a table's row.
const CODE_ENDS: [char; 5] = [';', '{', '}', '(', ')'];

/// Whether `text` looks like a table or JSON.
pub fn looks_like_data(text: &str) -> bool {
    let end = (0..=LOOKED_AT.min(text.len())).rev().find(|&i| text.is_char_boundary(i));
    let start = &text[..end.unwrap_or(0)];
    let trimmed = start.trim_start();
    if let Some(open) = trimmed.chars().next().filter(|c| matches!(c, '{' | '[')) {
        return json_follows(open, &trimmed[1..]);
    }
    // A table drawn with bars (Markdown's, a command line's): its rules aren't code.
    if data_tables::pipes::starts_with_table(trimmed) {
        return true;
    }
    let lines: Vec<&str> = trimmed.lines().filter(|l| !l.trim().is_empty()).take(LINES).collect();
    let code = |l: &&str| l.trim_end().ends_with(CODE_ENDS);
    if lines.len() < 2 || lines.iter().any(code) {
        return false;
    }
    SEPARATORS.iter().any(|&sep| {
        let count = |l: &&str| l.matches(sep).count();
        let first = count(&lines[0]);
        first > 0 && lines.iter().all(|l| count(l) == first)
    })
}

/// How much of a Markdown text is looked through for a table (bytes): a menu opening reads
/// no further.
const LOOKED_THROUGH: usize = 256 * 1024;

/// Whether a Markdown text holds a table drawn with bars in its first [`LOOKED_THROUGH`]
/// bytes (the charts' own rule: what it finds is what the chart reads): "Open As › Chart" is
/// offered on the whole file only then.
pub fn holds_a_table(text: &str) -> bool {
    let end = (0..=LOOKED_THROUGH.min(text.len())).rev().find(|&i| text.is_char_boundary(i));
    data_tables::pipes::holds_table(&text[..end.unwrap_or(0)])
}

/// Whether what follows an opening `open` is what JSON puts there: a key or the end in an
/// object; a value or the end in an array (never a variable, a word of code).
fn json_follows(open: char, rest: &str) -> bool {
    let Some(next) = rest.trim_start().chars().next() else { return false };
    match open {
        '{' => matches!(next, '"' | '}'),
        _ => matches!(next, '{' | '[' | '"' | ']' | '-' | '0'..='9' | 't' | 'f' | 'n'),
    }
}

#[cfg(test)]
#[path = "../../tests/unit/application/data_shape.rs"]
mod tests;
