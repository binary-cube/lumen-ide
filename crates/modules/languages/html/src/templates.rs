//! What HTML tells of its templates: its places (a page's text, inside a tag), and where the
//! cursor is among them, read from the text before it.

use code_intelligence::templates::{TemplateLanguage, places};

/// HTML's places for its templates.
pub(crate) const LANGUAGE: TemplateLanguage = TemplateLanguage {
    language: "html",
    sample: "index.html",
    contexts: &[places::TEXT, places::TAG],
    parents: &[],
};

/// The place `offset` is in: inside a tag (after its `<name`), in the text, or none in a
/// comment.
pub(crate) fn context(text: &str, offset: usize) -> Option<&'static str> {
    let before = &text[..text.floor_char_boundary(offset.min(text.len()))];
    if let Some(comment) = before.rfind("<!--")
        && !before[comment..].contains("-->")
    {
        return None;
    }
    let opened = before.rfind('<');
    let closed = before.rfind('>');
    let in_tag = opened.is_some_and(|open| {
        closed.is_none_or(|close| close < open)
            && before[open + 1..].starts_with(|c: char| c.is_ascii_alphabetic() || c == '/')
    });
    Some(if in_tag { places::TAG.id } else { places::TEXT.id })
}
