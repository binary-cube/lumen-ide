//! Where an offset is among a brace language's brackets (PHP, JavaScript, CSS): the brackets
//! open around it, from the outermost, each told apart (a type's body, another block, a
//! parenthesis, a bracket). A scan of the text before the offset that skips comments and
//! strings, so a language tells the place a template applies in without parsing; `None`
//! inside a comment, a string, or outside the language's code (PHP's text between `?>` and
//! `<?php`).

/// How a language writes what the scan skips, and what makes a block a type's body.
#[derive(Debug, Clone, Copy, Default)]
pub struct Syntax {
    /// What starts a comment to the end of its line (`//`, `#`). A `#` followed by `[` is
    /// read as code (PHP's attributes).
    pub line_comments: &'static [&'static str],
    /// A comment's start and end (`/*`, `*/`).
    pub block_comment: Option<(&'static str, &'static str)>,
    /// The quotes a string is written between (`'"` and `` ` ``).
    pub quotes: &'static str,
    /// The words that make the next `{` a type's body (`class`, `interface`; a word may
    /// start with `@`: a style sheet's `@media`).
    pub type_words: &'static [&'static str],
    /// What starts the language's code in its file and what ends it (PHP's `<?php`, `<?=`
    /// and `?>`); none: the whole text is code.
    pub code_tags: Option<(&'static [&'static str], &'static str)>,
}

/// A bracket open around the offset.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Open {
    /// `{` after a type's header (`class A {`).
    TypeBody,
    /// Any other `{` (a function's body, a rule's).
    Block,
    /// `(`.
    Paren,
    /// `[`.
    Bracket,
}

/// The most brackets followed: deeper ones are counted as the deepest (a file is hostile).
const MAX_DEPTH: usize = 256;

/// The brackets open at `offset` in `text`, from the outermost; `None` in a comment, a string
/// or outside the code.
pub fn nesting(text: &str, offset: usize, syntax: &Syntax) -> Option<Vec<Open>> {
    let offset = text.floor_char_boundary(offset.min(text.len()));
    let bytes = text.as_bytes();
    let mut open: Vec<Open> = Vec::new();
    let mut header = 0;
    let mut i = 0;
    let mut in_code = syntax.code_tags.is_none();
    while i < offset {
        if !in_code {
            let (starts, _) = syntax.code_tags?;
            let next = starts.iter().filter_map(|s| find(text, i, s).map(|at| at + s.len())).min();
            match next {
                Some(at) if at <= offset => (i, in_code, header) = (at, true, at),
                _ => return None,
            }
            continue;
        }
        let rest = &text[i..];
        if let Some((_, end)) = syntax.code_tags
            && rest.starts_with(end)
        {
            (i, in_code) = (i + end.len(), false);
            continue;
        }
        if let Some(skipped) = skipped(text, i, syntax) {
            if skipped >= offset {
                return None;
            }
            i = skipped;
            continue;
        }
        match bytes[i] {
            b'{' => {
                let kind = if has_type_word(&text[header..i], syntax.type_words) {
                    Open::TypeBody
                } else {
                    Open::Block
                };
                push(&mut open, kind);
                header = i + 1;
            }
            b'(' => push(&mut open, Open::Paren),
            b'[' => push(&mut open, Open::Bracket),
            b'}' => {
                open.pop();
                header = i + 1;
            }
            b')' | b']' => {
                open.pop();
            }
            b';' => header = i + 1,
            _ => {}
        }
        // A whole character at a time: the text after it is sliced again.
        i += text[i..].chars().next().map_or(1, char::len_utf8);
    }
    in_code.then_some(open)
}

fn push(open: &mut Vec<Open>, kind: Open) {
    if open.len() < MAX_DEPTH {
        open.push(kind);
    }
}

/// Where a comment or a string starting at `i` ends (past it; the text's end when it's
/// never closed), if one starts there.
fn skipped(text: &str, i: usize, syntax: &Syntax) -> Option<usize> {
    let rest = &text[i..];
    for start in syntax.line_comments {
        if rest.starts_with(start) && !(*start == "#" && rest[1..].starts_with('[')) {
            return Some(find(text, i, "\n").unwrap_or(text.len()));
        }
    }
    if let Some((start, end)) = syntax.block_comment
        && rest.starts_with(start)
    {
        return Some(find(text, i + start.len(), end).map_or(text.len(), |at| at + end.len()));
    }
    let quote = rest.chars().next().filter(|c| syntax.quotes.contains(*c))?;
    let bytes = text.as_bytes();
    let mut j = i + 1;
    while j < bytes.len() {
        match bytes[j] {
            b'\\' => j += 2,
            b if b == quote as u8 => return Some(j + 1),
            _ => j += 1,
        }
    }
    Some(text.len())
}

/// Where `what` is in `text` from `from`.
fn find(text: &str, from: usize, what: &str) -> Option<usize> {
    text.get(from..)?.find(what).map(|at| from + at)
}

/// Whether `header` (what's written before a `{` since the last statement) names a type.
fn has_type_word(header: &str, words: &[&str]) -> bool {
    header
        .split(|c: char| !(c.is_alphanumeric() || matches!(c, '_' | '$' | '@')))
        .any(|word| words.contains(&word))
}
