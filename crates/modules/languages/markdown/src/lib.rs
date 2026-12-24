//! The Markdown module: the language (`.md`, `.markdown`…, a `README` without an
//! extension), its grammars (tree-sitter-grammars' Markdown: the blocks — headings, lists,
//! quotes, code blocks, tables — and, injected into each block's text, the inline one —
//! emphasis, code spans, links), its colors in the theme's own names, folding by section
//! (a heading to the next of its level or higher), code blocks, quotes and HTML.
//!
//! A fenced code block is drawn in the language its info string names (` ```php `), the
//! front matter as YAML (or TOML), the HTML as HTML. The preview is the Markdown viewer's
//! (a module of its own): this one is the text's. Its headings are its structure (the
//! Structure panel, the breadcrumb).

mod intelligence;
pub mod outline;

use std::sync::Arc;

use extensions::{Module, ModuleContext, ModuleError, ModuleId, ModuleManifest};
use languages::{LanguageDescriptor, LanguageId};
use syntax_ts::Grammar;

pub const LANGUAGE: LanguageId = LanguageId::new_static("markdown");
/// The text inside the blocks (a language of its own, injected: no file is written in it).
pub const INLINE: LanguageId = LanguageId::new_static("markdown_inline");

static MANIFEST: ModuleManifest = ModuleManifest {
    id: ModuleId::new_static("lang.markdown"),
    name: "Markdown",
    description: "Markdown: colors, folding by section, code blocks in their own language, headings as its structure",
    depends_on: &[],
    info: extensions::ModuleInfo { icon: "markdown", ..extensions::ModuleInfo::BUILT_IN },
};

#[derive(Debug, Default)]
pub struct MarkdownModule;

impl Module for MarkdownModule {
    fn manifest(&self) -> &ModuleManifest {
        &MANIFEST
    }

    fn activate(&self, ctx: &mut ModuleContext<'_>) -> Result<(), ModuleError> {
        // Its place in the Languages page's chooser (the usual languages first).
        ctx.contribute(languages::LanguageRank { id: "markdown", rank: 130 });
        ctx.contribute(descriptor());
        ctx.contribute(grammar());
        ctx.contribute(inline_grammar());
        ctx.contribute::<Arc<dyn code_intelligence::LanguageIntelligence>>(Arc::new(
            intelligence::MarkdownIntelligence,
        ));
        // Its built-in code templates, as data (applied, if that module is on, by whoever
        // applies templates).
        ctx.contribute(TEMPLATES);
        for language in TEMPLATE_LANGUAGES {
            ctx.contribute(language);
        }
        Ok(())
    }
}

pub fn descriptor() -> LanguageDescriptor {
    LanguageDescriptor::new("markdown", "Markdown")
        .aliases(&["md"])
        .icon_sample(4, "README.md")
        .word_chars("-")
        .extensions(&["md", "markdown", "mdown", "mkd", "mdx"])
        .file_names(&["README", "CHANGELOG", "CONTRIBUTING"])
        .icon("file-text")
}

/// The blocks.
pub fn grammar() -> Grammar {
    Grammar {
        language: LANGUAGE,
        ts: tree_sitter_md::LANGUAGE.into(),
        highlights: include_str!("../queries/highlights.scm").into(),
        injections: include_str!("../queries/injections.scm").into(),
        folds: include_str!("../queries/folds.scm").into(),
        indents: "".into(),
        string_content_nodes: &[],
        // Markdown has no errors: whatever is written is text.
        embedded_errors: false,
        injected_errors: false,
        own_errors: false,
    }
}

/// The text inside the blocks.
pub fn inline_grammar() -> Grammar {
    Grammar {
        language: INLINE,
        ts: tree_sitter_md::INLINE_LANGUAGE.into(),
        highlights: include_str!("../queries/inline-highlights.scm").into(),
        injections: include_str!("../queries/inline-injections.scm").into(),
        folds: "".into(),
        indents: "".into(),
        string_content_nodes: &[],
        embedded_errors: false,
        injected_errors: false,
        own_errors: false,
    }
}

/// Its built-in code templates, the one way they reach whoever applies templates (as data,
/// contributed).
pub(crate) const TEMPLATES: code_intelligence::templates::TemplatePack =
    code_intelligence::templates::TemplatePack {
        module: "lang.markdown",
        toml: include_str!("../data/templates.toml"),
    };

/// Whose templates its languages take too (they name no places of their own).
pub(crate) const TEMPLATE_LANGUAGES: [code_intelligence::templates::TemplateLanguage; 2] = [
    code_intelligence::templates::TemplateLanguage {
        language: "markdown",
        sample: "notes.md",
        contexts: &[],
        parents: &[],
    },
    code_intelligence::templates::TemplateLanguage {
        language: "markdown_inline",
        sample: "notes.md",
        contexts: &[],
        parents: &["markdown"],
    },
];

#[cfg(test)]
#[path = "../tests/unit/lib.rs"]
mod tests;
