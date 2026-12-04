//! Tables drawn with bars: Markdown's (`| a | b |` under a `| --- | :--: |` rule) and those a
//! database's command line prints (`+----+------+` around them, or `----+-----` under the
//! header). The rules are left out, the outer bars taken off, `\|` kept as a bar in a cell.
//! A text holding several (a Markdown file, its prose between them) gives each as a table.

use crate::{Cell, DataTable, Limits};

/// The most bytes a cell keeps (a cell shows far less; a hostile one can't grow).
const MOST_CELL: usize = 64 * 1024;

/// Every table drawn with bars in `text`, within `limits`.
pub fn tables(text: &str, limits: Limits) -> Vec<DataTable> {
    let mut found = Vec::new();
    let mut block: Vec<&str> = Vec::new();
    let lines = text.trim_start_matches('\u{feff}').lines();
    for line in lines.chain(std::iter::once("")) {
        if found.len() >= limits.tables {
            break;
        }
        if is_rule(line) || has_bar(line) {
            block.push(line);
            continue;
        }
        let n = found.len();
        found.extend(table(&block, (n, limits)));
        block.clear();
    }
    found
}

/// Whether `text` holds a table drawn with bars: a rule between two lines with bars (under
/// a header and over a row, or between a frame's lines). What tells it from a text merely
/// split by `|`, from YAML's `---`, from a heading's underline.
pub fn holds_table(text: &str) -> bool {
    let mut window: [&str; 3] = ["", "", ""];
    for line in text.lines() {
        window = [window[1], window[2], line];
        if ruled_between(&window) {
            return true;
        }
    }
    false
}

/// Whether the text's first lines are a table drawn with bars (it starts with one).
pub fn starts_with_table(text: &str) -> bool {
    let head: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).take(4).collect();
    head.windows(3).any(ruled_between)
}

/// The middle of `three` lines is a rule, a line with bars on each side.
fn ruled_between(three: &[&str]) -> bool {
    matches!(three, [above, rule, below] if is_rule(rule) && has_bar(above) && has_bar(below))
}

/// A rule between a table's lines: only `-` `=` `:` `+` `|` and blanks, a dash or an equal
/// sign among them.
pub fn is_rule(line: &str) -> bool {
    let t = line.trim();
    t.contains(['-', '=']) && t.chars().all(|c| matches!(c, '-' | '=' | ':' | '+' | '|' | ' '))
}

/// The line holds a bar that splits cells (not one written `\|`).
fn has_bar(line: &str) -> bool {
    !is_rule(line) && cells(line, 2).len() > 1
}

/// Block `lines` (a table's, rules among them) as table number `n` (`None`: not a table: no
/// rule between two rows); its header the first row when a rule follows it or opens the
/// block. Rows past the limit only counted, cells past it never split.
fn table(lines: &[&str], (n, limits): (usize, Limits)) -> Option<DataTable> {
    if !lines.windows(3).any(ruled_between) {
        return None;
    }
    let header = lines.iter().position(|l| is_rule(l)).is_some_and(|r| r <= 2);
    let data = lines.iter().filter(|l| !is_rule(l));
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut left_out = 0;
    // A header and the rows kept; past them, rows only counted (nothing kept).
    let keep = limits.rows.saturating_add(usize::from(header));
    for line in data {
        if rows.len() < keep {
            rows.push(cells(line, limits.columns));
        } else {
            left_out += 1;
        }
    }
    let width = rows.iter().map(Vec::len).max().unwrap_or(0);
    let names: Vec<String> = if header {
        let first = rows.remove(0);
        (0..width)
            .map(|i| first.get(i).cloned().unwrap_or_else(|| crate::column_named(i)))
            .collect()
    } else {
        (0..width).map(crate::column_named).collect()
    };
    let rows = rows.iter().map(|r| r.iter().map(|c| Cell::text(c)).collect()).collect();
    let mut table = DataTable::new(crate::table_named(n), names, rows);
    table.left_out = left_out;
    Some(table)
}

/// A line's cells, at most `most`: split at its bars (`\|` kept as one in the cell), the
/// outer ones taken off, each trimmed; past `most`, the rest isn't split.
fn cells(line: &str, most: usize) -> Vec<String> {
    let t = line.trim();
    let t = t.strip_prefix('|').unwrap_or(t);
    let t = match t.strip_suffix('|') {
        Some(inner) if !inner.ends_with('\\') => inner,
        _ => t,
    };
    let mut out = Vec::new();
    let mut cell = String::new();
    let mut chars = t.chars().peekable();
    while let Some(c) = chars.next() {
        if out.len() >= most {
            return out;
        }
        match c {
            '\\' if chars.peek() == Some(&'|') => {
                chars.next();
                cell.push('|');
            }
            '|' => out.push(std::mem::take(&mut cell).trim().to_owned()),
            c if cell.len() < MOST_CELL => cell.push(c),
            _ => {}
        }
    }
    if out.len() < most {
        out.push(cell.trim().to_owned());
    }
    out
}

#[cfg(test)]
#[path = "../tests/unit/pipes.rs"]
mod tests;
