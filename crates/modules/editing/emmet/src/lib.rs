//! Emmet module: HTML abbreviations expand on Tab.
//!
//! `div.card#main` → `<div class="card" id="main"></div>`, `ul>li.item$*3>a`,
//! `form>input:email[required]+btn:s{Send}`, `!` (HTML5 skeleton), `lorem10`. Missing
//! tags are inferred from the parent (`ul>.x` → `li`), void tags have no closing tag, and
//! the cursor lands on the first empty attribute or the first empty content.

// The abbreviation's parser, the module's domain.
use emmet_domain::parse;

use std::sync::Arc;

use code_intelligence::{Expander, Expansion};
use extensions::{Module, ModuleContext, ModuleError, ModuleId, ModuleManifest};

use crate::parse::Node;

static MANIFEST: ModuleManifest = ModuleManifest {
    id: ModuleId::new_static("emmet"),
    name: "Emmet",
    description: "HTML abbreviations expanded on Tab: div.card#main, ul>li*3, a[href], !, lorem",
    depends_on: &[],
    info: extensions::ModuleInfo { icon: "zap", ..extensions::ModuleInfo::BUILT_IN },
};

#[derive(Debug, Default)]
pub struct EmmetModule;

impl Module for EmmetModule {
    fn manifest(&self) -> &ModuleManifest {
        &MANIFEST
    }

    fn activate(&self, ctx: &mut ModuleContext<'_>) -> Result<(), ModuleError> {
        ctx.contribute::<Arc<dyn Expander>>(Arc::new(Emmet));
        Ok(())
    }
}

#[derive(Debug)]
pub struct Emmet;

impl Expander for Emmet {
    fn languages(&self) -> &[&'static str] {
        &["html", "twig", "blade", "xml", "svg", "vue"]
    }

    fn expand(&self, line_before: &str, indent: &str, unit: &str) -> Option<Expansion> {
        let abbreviation = extract(line_before)?;
        let text = expand(abbreviation, indent, unit)?;
        // Cursor: the first empty attribute (`=""`), otherwise the first empty content (`><`).
        let cursor = text
            .find("=\"\"")
            .map(|i| i + 2)
            .or_else(|| text.find("></").map(|i| i + 1))
            .unwrap_or(text.len());
        Some(Expansion { replace: abbreviation.len(), text, cursor })
    }
}

mod expand;
#[cfg(test)]
#[path = "../tests/unit/lib.rs"]
mod tests;
pub use expand::*;
