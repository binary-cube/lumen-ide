//! A note's first words, as its row shows them under its title: its main page's text
//! without the Markdown marks (headings, emphasis, lists, quotes, links' targets, images'
//! paths, HTML tags, code fences), on one line, cut.

/// How many characters an excerpt keeps.
pub const EXCERPT: usize = 160;
/// How much of a page is looked at for it (bytes): its start is enough.
pub const LOOKED_AT: usize = 4096;

/// `markdown`'s first words, plain, at most `max` characters.
pub fn excerpt(markdown: &str, max: usize) -> String {
    let head = head(markdown, LOOKED_AT);
    let mut out = String::new();
    let mut in_fence = false;
    for line in head.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            in_fence = !in_fence;
            continue;
        }
        if in_fence || trimmed.is_empty() || is_rule(trimmed) || is_table_rule(trimmed) {
            continue;
        }
        let plain = inline(strip_block(trimmed));
        let plain = plain.trim();
        if plain.is_empty() {
            continue;
        }
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(plain);
        if out.chars().count() >= max {
            break;
        }
    }
    kernel::Text::of(out).one_line().limit(max).trim().into_string()
}

/// The first `n` bytes of `text`, cut at a character's edge.
fn head(text: &str, n: usize) -> &str {
    let mut end = n.min(text.len());
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    &text[..end]
}

/// `---`, `***`, `___`: a rule.
fn is_rule(line: &str) -> bool {
    let line: String = line.chars().filter(|c| !c.is_whitespace()).collect();
    line.len() >= 3 && ["-", "*", "_"].iter().any(|m| line.chars().all(|c| c.to_string() == *m))
}

/// `| --- | :-: |`: a table's rule.
fn is_table_rule(line: &str) -> bool {
    line.contains('-') && line.chars().all(|c| matches!(c, '|' | '-' | ':' | ' '))
}

/// A line without its block's marks: `# `, `> `, `- `, `* `, `+ `, `1. `, `- [x] `.
fn strip_block(mut line: &str) -> &str {
    loop {
        let before = line;
        line = line.trim_start_matches('#').trim_start_matches('>').trim_start();
        for marker in ["- [ ] ", "- [x] ", "- [X] ", "* [ ] ", "* [x] ", "- ", "* ", "+ "] {
            if let Some(rest) = line.strip_prefix(marker) {
                line = rest;
            }
        }
        let digits = line.chars().take_while(char::is_ascii_digit).count();
        if digits > 0 && line[digits..].starts_with(". ") {
            line = &line[digits + 2..];
        }
        if line == before {
            return line.trim_start_matches('|');
        }
    }
}

/// A line's inline marks taken away: links and images keep their text, tags and emphasis
/// go, table cells are parted by spaces.
fn inline(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '!' if chars.peek() == Some(&'[') => {}
            '[' | ']' | '*' | '_' | '~' | '`' => {
                // A link's target after `](`: skipped.
                if c == ']' && chars.peek() == Some(&'(') {
                    let mut depth = 0;
                    for t in chars.by_ref() {
                        match t {
                            '(' => depth += 1,
                            ')' if depth <= 1 => break,
                            ')' => depth -= 1,
                            _ => {}
                        }
                    }
                }
            }
            '<' => {
                // A tag: skipped whole (an autolink keeps its text).
                let rest: String = chars.clone().take_while(|t| *t != '>').collect();
                if rest.contains("://") {
                    continue;
                }
                for t in chars.by_ref() {
                    if t == '>' {
                        break;
                    }
                }
            }
            '>' => {}
            '|' => out.push(' '),
            c => out.push(c),
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
#[path = "../tests/unit/excerpt.rs"]
mod tests;
