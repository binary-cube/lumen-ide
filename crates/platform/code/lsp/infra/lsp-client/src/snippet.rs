//! LSP snippets (`foo(${1:a}, ${2:b})$0`) as the editor inserts them, read by the shared
//! syntax ([`snippet_syntax`]): the text with each place's own text (choices: the first;
//! variables: their default), and where the cursor goes — the first place (`$1`), else the
//! end (`$0`), else the text's end. One the syntax refuses is inserted as written.

use code_intelligence::Places;
use snippet_syntax::{Indent, parse, render};

/// The text `snippet` inserts, and the cursor's place in it (bytes).
pub fn expand(snippet: &str) -> (String, usize) {
    let (text, cursor, _) = expand_with_places(snippet);
    (text, cursor)
}

/// [`expand`], with the places Tab then goes through.
pub fn expand_with_places(snippet: &str) -> (String, usize, Places) {
    match parse(snippet) {
        Ok(body) => {
            let rendered = render(&body, &(), Indent::default());
            let cursor = rendered.first_cursor();
            let places = Places::of(&rendered);
            (rendered.text, cursor, places)
        }
        Err(_) => (snippet.to_owned(), snippet.len(), Places::default()),
    }
}

#[cfg(test)]
#[path = "../tests/unit/snippet.rs"]
mod tests;
