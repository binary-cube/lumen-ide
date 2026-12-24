//! Links between a note's pages, other notes and attachments. Every path here is relative
//! to the notes' folder and `/`-separated (`<id>/pages/index.md`); a link written into a
//! page is relative to that page (`../../<id>/pages/index.md`, `../attachments/photo.png`),
//! so the project may be moved or opened elsewhere and every link still holds.
//!
//! A link read from a page is hostile: it's followed only if it stays inside the notes'
//! folder (no `..` past it, no absolute path, no scheme).

use std::ops::Range;

use crate::ids::NoteId;

/// Page `page` of note `id`.
pub fn page_path(id: NoteId, page: &str) -> String {
    format!("{id}/{}/{page}", crate::PAGES)
}

/// Attachment `name` of note `id`.
pub fn attachment_path(id: NoteId, name: &str) -> String {
    format!("{id}/{}/{name}", crate::ATTACHMENTS)
}

/// What a path inside the notes' folder is: a note's page or attachment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Part {
    Page(String),
    Attachment(String),
}

/// The note `path` belongs to, and what it is of it; `None`: not a note's page or
/// attachment (the notebook's file, a folder).
pub fn part_of(path: &str) -> Option<(NoteId, Part)> {
    let mut parts = path.split('/');
    let id = NoteId::parse(parts.next()?)?;
    let kind = parts.next()?;
    let name = parts.next()?;
    if parts.next().is_some() || name.is_empty() {
        return None;
    }
    match kind {
        k if k == crate::PAGES => Some((id, Part::Page(name.to_owned()))),
        k if k == crate::ATTACHMENTS => Some((id, Part::Attachment(name.to_owned()))),
        _ => None,
    }
}

/// The folder part of `path` (`a/b/c.md` → `a/b`).
fn dir_of(path: &str) -> &str {
    path.rfind('/').map_or("", |i| &path[..i])
}

/// `path` with `.` and `..` worked out; `None` if it goes above the notes' folder.
fn normalized(path: &str) -> Option<String> {
    let mut parts: Vec<&str> = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            p => parts.push(p),
        }
    }
    Some(parts.join("/"))
}

/// The link from the page at `from` to `to` (both relative to the notes' folder), encoded
/// as a Markdown link needs (spaces, parentheses).
pub fn relative(from: &str, to: &str) -> String {
    let from_dir: Vec<&str> = dir_of(from).split('/').filter(|p| !p.is_empty()).collect();
    let to_parts: Vec<&str> = to.split('/').filter(|p| !p.is_empty()).collect();
    let common = from_dir.iter().zip(&to_parts).take_while(|(a, b)| a == b).count();
    let ups = std::iter::repeat_n("..", from_dir.len() - common);
    let downs = to_parts[common..].iter().map(|p| encode(p));
    let joined: Vec<String> = ups.map(str::to_owned).chain(downs).collect();
    if joined.is_empty() { ".".to_owned() } else { joined.join("/") }
}

/// A path's part as a link writes it: what would end or break a Markdown link encoded.
fn encode(part: &str) -> String {
    let mut out = String::with_capacity(part.len());
    for c in part.chars() {
        match c {
            ' ' => out.push_str("%20"),
            '(' => out.push_str("%28"),
            ')' => out.push_str("%29"),
            '%' => out.push_str("%25"),
            '#' => out.push_str("%23"),
            '?' => out.push_str("%3F"),
            '<' => out.push_str("%3C"),
            '>' => out.push_str("%3E"),
            c => out.push(c),
        }
    }
    out
}

/// `%20` and the like decoded (bytes that aren't UTF-8 as they were).
fn decode(text: &str) -> String {
    if !text.contains('%') {
        return text.to_owned();
    }
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let hex = bytes.get(i + 1..i + 3).and_then(|h| std::str::from_utf8(h).ok());
        match (bytes[i], hex.and_then(|h| u8::from_str_radix(h, 16).ok())) {
            (b'%', Some(byte)) => {
                out.push(byte);
                i += 3;
            }
            (b, _) => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8(out).unwrap_or_else(|_| text.to_owned())
}

/// Where link `target`, written in the page at `from`, leads (relative to the notes'
/// folder); `None`: outside it, a web address, an anchor of the page itself.
pub fn resolve(from: &str, target: &str) -> Option<String> {
    let target = target.trim();
    let path = target.split(['#', '?']).next().unwrap_or_default();
    if path.is_empty() || path.starts_with('/') || path.starts_with('\\') || path.contains(':') {
        return None;
    }
    let decoded = decode(path).replace('\\', "/");
    normalized(&format!("{}/{decoded}", dir_of(from)))
}

/// A link found in a page: where its target is in the text, the target as written, and
/// whether it's an image's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub target: Range<usize>,
    pub text: String,
    pub image: bool,
}

/// The links of `markdown` (`[label](target)`, `![alt](target)`, `<target>` forms), code
/// blocks and code spans skipped.
pub fn links_in(markdown: &str) -> Vec<Found> {
    let mut found = Vec::new();
    let mut fence: Option<&str> = None;
    let mut offset = 0;
    for line in markdown.split_inclusive('\n') {
        let start = offset;
        offset += line.len();
        let trimmed = line.trim_start();
        let marker = ["```", "~~~"].into_iter().find(|m| trimmed.starts_with(m));
        match (fence, marker) {
            (None, Some(m)) => {
                fence = Some(m);
                continue;
            }
            (Some(open), Some(m)) if m == open => {
                fence = None;
                continue;
            }
            (Some(_), _) => continue,
            (None, None) => {}
        }
        scan_line(line, start, &mut found);
    }
    found
}

/// The links of one line (code spans skipped).
fn scan_line(line: &str, start: usize, found: &mut Vec<Found>) {
    let bytes = line.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'`' => {
                // A code span: to its closing run of as many backticks.
                let run = bytes[i..].iter().take_while(|b| **b == b'`').count();
                let ticks = &line[i..i + run];
                i = line[i + run..].find(ticks).map_or(bytes.len(), |end| i + run + end + run);
            }
            b']' if bytes.get(i + 1) == Some(&b'(') => {
                let image = opening_bracket(line, i).is_some_and(|o| o > 0 && bytes[o - 1] == b'!');
                let open = i + 2;
                let Some(close) = closing_paren(line, open) else {
                    i += 1;
                    continue;
                };
                let inner = &line[open..close];
                let (target, at) = target_of(inner);
                if !target.is_empty() {
                    let from = start + open + at;
                    found.push(Found {
                        target: from..from + target.len(),
                        text: target.to_owned(),
                        image,
                    });
                }
                i = close + 1;
            }
            _ => i += 1,
        }
    }
}

/// The `[` opening the label that ends at `close`.
fn opening_bracket(line: &str, close: usize) -> Option<usize> {
    let mut depth = 0usize;
    for (i, b) in line.as_bytes()[..close].iter().enumerate().rev() {
        match b {
            b']' => depth += 1,
            b'[' if depth == 0 => return Some(i),
            b'[' => depth -= 1,
            _ => {}
        }
    }
    None
}

/// The `)` closing a target that starts at `open` (balanced parentheses inside).
fn closing_paren(line: &str, open: usize) -> Option<usize> {
    let mut depth = 0usize;
    for (i, b) in line.as_bytes().iter().enumerate().skip(open) {
        match b {
            b'(' => depth += 1,
            b')' if depth == 0 => return Some(i),
            b')' => depth -= 1,
            b'\n' => return None,
            _ => {}
        }
    }
    None
}

/// The target inside a link's parentheses (its title after a space left out; `<…>` as
/// written inside), and where it starts in them.
fn target_of(inner: &str) -> (&str, usize) {
    let lead = inner.len() - inner.trim_start().len();
    let rest = &inner[lead..];
    if let Some(angled) = rest.strip_prefix('<') {
        let end = angled.find('>').unwrap_or(angled.len());
        return (&angled[..end], lead + 1);
    }
    let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
    (&rest[..end], lead)
}

/// A Markdown link to `target` labeled `label` (an image's when `image`): the label's
/// brackets escaped.
pub fn markdown_link(label: &str, target: &str, image: bool) -> String {
    let label = label.replace('\\', "\\\\").replace('[', "\\[").replace(']', "\\]");
    let bang = if image { "!" } else { "" };
    format!("{bang}[{label}]({target})")
}

/// A page moved: where it was, where it is now.
#[derive(Debug, Clone, Copy)]
pub struct Moved<'a> {
    pub old: &'a str,
    pub new: &'a str,
}

/// `markdown` with every link that leads to `old` (from the page at `from`) leading to
/// `new` instead; `None`: none did.
pub fn retarget(markdown: &str, from: &str, Moved { old, new }: Moved<'_>) -> Option<String> {
    let mut out = String::with_capacity(markdown.len());
    let mut last = 0;
    for link in links_in(markdown) {
        if resolve(from, &link.text).as_deref() != Some(old) {
            continue;
        }
        let anchor = link.text.find('#').map(|i| &link.text[i..]).unwrap_or_default();
        out.push_str(&markdown[last..link.target.start]);
        out.push_str(&relative(from, new));
        out.push_str(anchor);
        last = link.target.end;
    }
    if last == 0 {
        return None;
    }
    out.push_str(&markdown[last..]);
    Some(out)
}

#[cfg(test)]
#[path = "../tests/unit/links.rs"]
mod tests;
