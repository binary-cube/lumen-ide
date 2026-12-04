//! Changes of a text's letters, words or form ([`TextTransform`]), described once and run
//! wherever text is edited: the code editor (on each selection, or the word at a caret) and
//! every one-line field (its selection, or the word at its caret). A new one is an entry of
//! [`ALL`] (and its command): nothing else to write in the editor or the fields.
//!
//! Each is made of the steps of [`crate::Text`] (the fluent text, written once).
//!
//! A transform gets every piece chosen at once (several selections), so it may decide for
//! all of them together (Toggle Case: upper unless all of them already are).

/// A change of the pieces of text chosen.
#[derive(Debug, Clone, Copy)]
pub struct TextTransform {
    /// Its id: the command a field and the editor run it by (`toggle_case`).
    pub id: &'static str,
    /// With nothing selected, it changes the word at the caret (else nothing).
    pub word_at_caret: bool,
    /// The pieces chosen, changed (as many, in the same order).
    pub apply: fn(&[&str]) -> Vec<String>,
}

/// Upper case, unless every piece already is: then lower case.
pub const TOGGLE_CASE: TextTransform =
    TextTransform { id: "toggle_case", word_at_caret: true, apply: toggle_case };

/// Upper case (Unicode's rules: `ß` → `SS`).
pub const UPPER_CASE: TextTransform =
    TextTransform { id: "upper_case", word_at_caret: true, apply: |pieces| cased(pieces, true) };

/// Lower case.
pub const LOWER_CASE: TextTransform =
    TextTransform { id: "lower_case", word_at_caret: true, apply: |pieces| cased(pieces, false) };

/// Every transform, by its id.
pub const ALL: &[TextTransform] = &[TOGGLE_CASE, UPPER_CASE, LOWER_CASE];

/// The transform named `id`.
pub fn named(id: &str) -> Option<&'static TextTransform> {
    ALL.iter().find(|t| t.id == id)
}

fn toggle_case(pieces: &[&str]) -> Vec<String> {
    let upper = pieces.iter().any(|p| p.chars().any(char::is_lowercase));
    cased(pieces, upper)
}

fn cased(pieces: &[&str], upper: bool) -> Vec<String> {
    let case = |p: &&str| {
        let text = crate::Text::of(*p);
        String::from(if upper { text.upper() } else { text.lower() })
    };
    pieces.iter().map(case).collect()
}

/// The word around byte `at` of `text` (letters, digits, `_`): its range, `None` when `at`
/// is in none (spaces, punctuation) or isn't on a character's boundary.
pub fn word_around(text: &str, at: usize) -> Option<std::ops::Range<usize>> {
    if !text.is_char_boundary(at.min(text.len())) {
        return None;
    }
    let at = at.min(text.len());
    let in_word = |c: char| c.is_alphanumeric() || c == '_';
    let start = text[..at].char_indices().rev().take_while(|(_, c)| in_word(*c)).last();
    let start = start.map_or(at, |(i, _)| i);
    let end =
        text[at..].char_indices().find(|(_, c)| !in_word(*c)).map_or(text.len(), |(i, _)| at + i);
    (start < end).then_some(start..end)
}

#[cfg(test)]
#[path = "../tests/unit/transforms.rs"]
mod tests;
