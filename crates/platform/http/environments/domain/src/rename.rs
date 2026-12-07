//! A request renamed in its file: its `@name` when it has one (what it's shown and called
//! by), else its `###` title (a separator written before it when it has none), and every
//! `{{name.response…}}` of the file that used the name before written with the new one, so
//! no chain breaks. A request is called only from its own file, so nothing else changes.
//! The rest of the text stays as it is, its line ends too.

use std::ops::Range;

use crate::chain::ResponseRef;
use crate::draft::{block_of, one_line};

/// Why a request wasn't renamed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unrenamed {
    /// No such request (the file changed).
    Missing,
    /// No name given.
    Empty,
    /// Another request of the file is called so.
    Taken,
    /// Others use its response, and a name with spaces can't be called.
    Spaced,
}

/// Request `index` of `text` renamed `name` (made one line): the file's text after.
pub fn rename(text: &str, index: usize, name: &str) -> Result<String, Unrenamed> {
    let name = one_line(name);
    let name = name.trim();
    if name.is_empty() {
        return Err(Unrenamed::Empty);
    }
    let parsed = crate::parse(text);
    let request = parsed.requests.get(index).ok_or(Unrenamed::Missing)?;
    if parsed.index_of(name).is_some_and(|other| other != index) {
        return Err(Unrenamed::Taken);
    }
    let mut edits = callers(text, (request.name.as_deref(), name));
    if !edits.is_empty() && name.contains(char::is_whitespace) {
        return Err(Unrenamed::Spaced);
    }
    edits.push(where_named(text, request, name));
    // Applied from the end: the places before stay where they were.
    edits.sort_by_key(|(range, _)| std::cmp::Reverse(range.start));
    let mut out = text.to_owned();
    for (range, with) in edits {
        out.replace_range(range, &with);
    }
    Ok(out)
}

/// Where the file calls the request named `old` (each `{{old.response…}}`'s name), each
/// to be written `new`.
fn callers(text: &str, (old, new): (Option<&str>, &str)) -> Vec<(Range<usize>, String)> {
    let Some(old) = old else { return Vec::new() };
    crate::vars::references(text)
        .into_iter()
        .filter(|(_, called)| ResponseRef::parse(called).is_some_and(|r| r.request == old))
        .map(|(_, called)| {
            // The name's place: a piece of `text` itself.
            let start = called.as_ptr() as usize - text.as_ptr() as usize;
            (start..start + old.len(), new.to_owned())
        })
        .collect()
}

/// The edit naming the request `name`: its `@name`'s value, else its title, else a
/// separator line written before its block (ended as its request line is).
fn where_named(text: &str, request: &crate::model::Request, name: &str) -> (Range<usize>, String) {
    let span = block_of(text, request);
    // The lines before its request line: where its separator and its `@name` are.
    let head = span.start..request.line_range.start.clamp(span.start, span.end);
    let mut at = head.start;
    let mut title = None;
    // The last `@name` the parser takes (`@name` then blanks then a value), its value's place.
    let mut named = None;
    for line in text[head].split_inclusive('\n') {
        let bare = line.trim_end_matches(['\n', '\r']);
        let trimmed = bare.trim_start();
        let separator = trimmed.starts_with("###");
        if title.is_none() && separator {
            title = Some(at..at + bare.len());
        }
        let comment = trimmed.strip_prefix('#').or_else(|| trimmed.strip_prefix("//"));
        let value = comment
            .filter(|_| !separator)
            .and_then(|c| c.trim_start().strip_prefix("@name"))
            .filter(|after| after.starts_with(char::is_whitespace) && !after.trim().is_empty());
        if let Some(value) = value {
            // `# @name old` → `# @name new`: from the marker's end to the line's (its end kept).
            let from = at + bare.len() - value.len();
            named = Some(from..at + bare.len());
        }
        at += line.len();
    }
    if let Some(range) = named {
        return (range, format!(" {name}"));
    }
    match title {
        Some(line) => (line, format!("### {name}")),
        None => {
            let end = &text[request.line_range.end.min(text.len())..];
            let eol = if end.starts_with("\r\n") { "\r\n" } else { "\n" };
            (span.start..span.start, format!("### {name}{eol}"))
        }
    }
}

#[cfg(test)]
#[path = "../tests/unit/rename.rs"]
mod tests;
