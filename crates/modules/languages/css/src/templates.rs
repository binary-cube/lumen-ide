//! What CSS and SCSS tell of their templates: CSS's built-in ones (a media query, centering,
//! key frames), their places (the sheet's top, a rule's declarations), where the cursor is
//! among them, read from the text before it (comments and strings skipped; a group's block,
//! `@media { … }`, still holds rules), and SCSS taking CSS's templates.

use code_intelligence::templates::{
    Open, Syntax, TemplateContext, TemplateLanguage, TemplatePack, nesting, places,
};

/// CSS's built-in templates, the one way they reach whoever applies templates (as data,
/// contributed).
pub(crate) const PACK: TemplatePack =
    TemplatePack { module: "lang.css", toml: include_str!("../data/templates.toml") };

/// A style sheet's places.
const PLACES: &[TemplateContext] = &[places::TOP, places::DECLARATION];

/// CSS's and SCSS's places for their templates; SCSS takes CSS's.
pub(crate) const LANGUAGES: [TemplateLanguage; 2] = [
    TemplateLanguage { language: "css", sample: "style.css", contexts: PLACES, parents: &[] },
    TemplateLanguage {
        language: "scss",
        sample: "style.scss",
        contexts: PLACES,
        parents: &["css"],
    },
];

/// The at-rules whose block holds rules, not declarations.
const GROUPS: &[&str] = &["@media", "@supports", "@layer", "@container", "@document", "@scope"];

/// How a sheet writes what the scan skips (SCSS's `//` comments too).
fn syntax(scss: bool) -> Syntax {
    Syntax {
        line_comments: if scss { &["//"] } else { &[] },
        block_comment: Some(("/*", "*/")),
        quotes: "'\"",
        type_words: GROUPS,
        code_tags: None,
    }
}

/// The place `offset` is in: a rule's declarations or the top (a group's block too).
pub(crate) fn context(text: &str, offset: usize, scss: bool) -> Option<&'static str> {
    let open = nesting(text, offset, &syntax(scss))?;
    Some(match open.iter().rev().find(|o| matches!(o, Open::Block | Open::TypeBody)) {
        Some(Open::Block) => places::DECLARATION.id,
        _ => places::TOP.id,
    })
}

#[cfg(test)]
#[path = "../tests/unit/templates.rs"]
mod tests;
