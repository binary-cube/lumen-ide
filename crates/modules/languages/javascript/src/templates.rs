//! What the JavaScript family tells of its templates: its built-in ones (functions, imports,
//! classes, loops), its places (the file's top, statements, a class's body, an expression),
//! where the cursor is among them, read from the code before it (comments and strings
//! skipped), and TypeScript taking JavaScript's templates (TSX TypeScript's, then
//! JavaScript's).

use code_intelligence::templates::{Syntax, TemplateLanguage, TemplatePack, nesting, places};

/// Its built-in templates, the one way they reach whoever applies templates (as data,
/// contributed).
pub(crate) const PACK: TemplatePack =
    TemplatePack { module: "lang.javascript", toml: include_str!("../data/templates.toml") };

/// The family's languages' places for their templates, and whose templates each takes.
pub(crate) const LANGUAGES: [TemplateLanguage; 3] = [
    TemplateLanguage {
        language: "javascript",
        sample: "app.js",
        contexts: places::CODE,
        parents: &[],
    },
    TemplateLanguage {
        language: "typescript",
        sample: "app.ts",
        contexts: places::CODE,
        parents: &["javascript"],
    },
    TemplateLanguage {
        language: "tsx",
        sample: "app.tsx",
        contexts: places::CODE,
        parents: &["typescript"],
    },
];

/// How the family writes what the scan skips.
const SYNTAX: Syntax = Syntax {
    line_comments: &["//"],
    block_comment: Some(("/*", "*/")),
    quotes: "'\"`",
    type_words: &["class", "interface"],
    code_tags: None,
};

/// The place `offset` is in, if it's in code.
pub(crate) fn context(text: &str, offset: usize) -> Option<&'static str> {
    nesting(text, offset, &SYNTAX).map(|open| places::of_code(&open))
}

#[cfg(test)]
#[path = "../tests/unit/templates.rs"]
mod tests;
