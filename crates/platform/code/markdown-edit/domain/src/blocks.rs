//! Blocks put in: a table to fill in, a link, a snippet on lines of its own (an image, a
//! file) — each placed so the Markdown around it stays as it was.

use std::ops::Range;

use crate::Edit;

/// A table's first cell's text.
const CELL: &str = "Column";
/// A link's label and address while nothing's given.
const LABEL: &str = "link";
const ADDRESS: &str = "https://";

/// What goes before and after a block at `range` so it stands on lines of its own, with an
/// empty line above it (Markdown parts blocks by them).
fn spacing(text: &str, range: &Range<usize>) -> (&'static str, &'static str) {
    let before = &text[..range.start];
    let lead = if before.is_empty() || before.ends_with("\n\n") {
        ""
    } else if before.ends_with('\n') {
        "\n"
    } else {
        "\n\n"
    };
    let after = &text[range.end..];
    let trail = if after.is_empty() || after.starts_with('\n') { "" } else { "\n" };
    (lead, trail)
}

/// A table of two columns and a row, its first header cell chosen.
pub(crate) fn table(text: &str, selection: Range<usize>) -> Edit {
    let body = format!("| {CELL} | {CELL} |\n| --- | --- |\n|  |  |");
    let (lead, trail) = spacing(text, &selection);
    let start = selection.start + lead.len() + 2;
    Edit {
        text: format!("{lead}{body}{trail}"),
        range: selection,
        select: start..start + CELL.len(),
    }
}

/// A link: the selection (or `given`'s label, or a placeholder) to `given`'s target (or a
/// placeholder address, chosen to be typed over).
pub(crate) fn link(text: &str, selection: Range<usize>, given: Option<(&str, &str)>) -> Edit {
    let selected = &text[selection.clone()];
    let label = match (selected.is_empty(), given) {
        (false, _) => selected.trim().to_owned(),
        (true, Some((label, _))) if !label.is_empty() => label.to_owned(),
        (true, _) => LABEL.to_owned(),
    };
    let label = label.replace('[', "\\[").replace(']', "\\]");
    let target = given.map_or(ADDRESS, |(_, t)| t);
    let written = format!("[{label}]({target})");
    let s = selection.start;
    let select = match given {
        // A target given: the label chosen (to be typed over when it was a placeholder).
        Some(_) => s + 1..s + 1 + label.len(),
        // None yet: the address chosen when there's a label, else the label.
        None if !selected.is_empty() => s + label.len() + 3..s + label.len() + 3 + target.len(),
        None => s + 1..s + 1 + label.len(),
    };
    Edit { range: selection, text: written, select }
}

/// `snippet` in place of the selection — on lines of its own when `block` — the cursor
/// after it.
pub(crate) fn insert(text: &str, selection: Range<usize>, (snippet, block): (&str, bool)) -> Edit {
    let (lead, trail) = if block {
        let before = &text[..selection.start];
        let lead = if before.is_empty() || before.ends_with('\n') { "" } else { "\n" };
        let after = &text[selection.end..];
        let trail = if after.is_empty() || after.starts_with('\n') { "" } else { "\n" };
        (lead, trail)
    } else {
        ("", "")
    };
    let written = format!("{lead}{snippet}{trail}");
    let at = selection.start + lead.len() + snippet.len();
    Edit { range: selection, text: written, select: at..at }
}
