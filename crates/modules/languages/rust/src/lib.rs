//! The Rust module: the language (`.rs`), its grammar (tree-sitter's Rust), highlighting,
//! folding, indentation, and rust-analyzer as its language server, described as data
//! (`data/language-servers.toml`).
//!
//! The built-in engine is syntax only (no completion or declarations of its own): the
//! server answers the rest.

use extensions::{Module, ModuleContext, ModuleError, ModuleId, ModuleManifest};
use languages::{LanguageDescriptor, LanguageId};
use syntax_ts::Grammar;

pub const LANGUAGE: LanguageId = LanguageId::new_static("rust");

static MANIFEST: ModuleManifest = ModuleManifest {
    id: ModuleId::new_static("lang.rust"),
    name: "Rust",
    description: "Rust: colors, folding, indentation, rust-analyzer as its language server",
    depends_on: &[],
    info: extensions::ModuleInfo { icon: "gear", ..extensions::ModuleInfo::BUILT_IN },
};

#[derive(Debug, Default)]
pub struct RustModule;

impl Module for RustModule {
    fn manifest(&self) -> &ModuleManifest {
        &MANIFEST
    }

    /// Its folders no longer said what a project's generated files are.
    fn deactivate(&self) {
        kernel::paths::forget(MANIFEST.id.as_str());
    }

    fn activate(&self, ctx: &mut ModuleContext<'_>) -> Result<(), ModuleError> {
        // Cargo's build output (very many files): listed, never searched as text.
        kernel::paths::register_by(
            MANIFEST.id.as_str(),
            kernel::ProjectDirs {
                dependencies: &[],
                unlisted: &[],
                generated: &["target"],
                ..Default::default()
            },
        );
        ctx.contribute(descriptor());
        ctx.contribute(grammar());
        // Its language server, as data (started, if chosen, by the language servers' module).
        ctx.contribute(code_intelligence::servers::ServerData {
            module: "lang.rust",
            toml: include_str!("../data/language-servers.toml"),
        });
        Ok(())
    }
}

pub fn descriptor() -> LanguageDescriptor {
    LanguageDescriptor::new("rust", "Rust")
        .extensions(&["rs"])
        .line_comment("//")
        .block_comment("/*", "*/")
        .icon("gear")
}

pub fn grammar() -> Grammar {
    Grammar {
        language: LANGUAGE,
        ts: tree_sitter_rust::LANGUAGE.into(),
        highlights: include_str!("../queries/highlights.scm").into(),
        injections: "".into(),
        folds: include_str!("../queries/folds.scm").into(),
        indents: include_str!("../queries/indents.scm").into(),
        string_content_nodes: &[],
        embedded_errors: true,
        injected_errors: true,
        own_errors: true,
    }
}

#[cfg(test)]
#[path = "../tests/unit/lib.rs"]
mod tests;
