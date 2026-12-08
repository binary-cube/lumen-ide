//! What PHP tells of its templates: its built-in ones (a file's start, types, methods, loops),
//! its places (the file's top, statements, a class's body, an expression) and where the cursor
//! is among them, read from the code before it (comments, strings and the page's text around
//! `<?php … ?>` skipped).

use code_intelligence::templates::{Syntax, TemplateLanguage, TemplatePack, nesting, places};

/// Its built-in templates, the one way they reach whoever applies templates (as data,
/// contributed).
pub(crate) const PACK: TemplatePack =
    TemplatePack { module: "lang.php", toml: include_str!("../data/templates.toml") };

/// PHP's places for its templates.
pub(crate) const LANGUAGE: TemplateLanguage =
    TemplateLanguage { language: "php", sample: "index.php", contexts: places::CODE, parents: &[] };

/// How PHP writes what the scan skips.
const SYNTAX: Syntax = Syntax {
    line_comments: &["//", "#"],
    block_comment: Some(("/*", "*/")),
    quotes: "'\"`",
    type_words: &["class", "interface", "trait", "enum"],
    code_tags: Some((&["<?php", "<?="], "?>")),
};

/// The place `offset` is in, if it's in PHP's code.
pub(crate) fn context(text: &str, offset: usize) -> Option<&'static str> {
    nesting(text, offset, &SYNTAX).map(|open| places::of_code(&open))
}

#[cfg(test)]
#[path = "../tests/unit/templates.rs"]
mod tests;
