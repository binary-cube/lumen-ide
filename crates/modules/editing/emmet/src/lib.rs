//! Emmet module: HTML abbreviations expand on Tab.
//!
//! `div.card#main` → `<div class="card" id="main"></div>`, `ul>li.item$*3>a`,
//! `form>input:email[required]+btn:s{Send}`, `lorem10` (the HTML document is a template's:
//! `doc`, `!`, the HTML module's built-in pack). Missing
//! tags are inferred from the parent (`ul>.x` → `li`), void tags have no closing tag, and
//! the cursor lands on the first empty attribute or the first empty content.

// The abbreviation's parser, the module's domain.
use emmet_domain::parse;

use std::sync::Arc;

use code_intelligence::{ExpandAt, Expander, Expansion, ExpansionPlace, Places};
use extensions::{Module, ModuleContext, ModuleError, ModuleId, ModuleManifest};

use crate::parse::Node;

static MANIFEST: ModuleManifest = ModuleManifest {
    id: ModuleId::new_static("emmet"),
    name: "Emmet",
    description: "HTML abbreviations expanded on Tab: div.card#main, ul>li*3, a[href], lorem",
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

    fn expand(&self, at: &ExpandAt<'_>) -> Option<Expansion> {
        let abbreviation = extract(at.line_before)?;
        let text = expand(abbreviation, at.indent, at.unit)?;
        // The cursor in the first empty attribute (`=""`), otherwise the first empty content
        // (`><`); Tab then goes through the other empty ones, in the text's order.
        let cursor = text
            .find("=\"\"")
            .map(|i| i + 2)
            .or_else(|| text.find("></").map(|i| i + 1))
            .unwrap_or(text.len());
        let places = Places { places: empty_places(&text), end: None };
        Some(Expansion { replace: abbreviation.len(), text, cursor, places })
    }
}

/// The empty attributes' values and the empty contents, in the text's order, the first
/// empty attribute first (where the cursor is put).
fn empty_places(text: &str) -> Vec<ExpansionPlace> {
    let attributes = text.match_indices("=\"\"").map(|(i, _)| i + 2);
    let contents = text.match_indices("></").map(|(i, _)| i + 1);
    let mut at: Vec<usize> = attributes.chain(contents).collect();
    at.sort_unstable();
    if let Some(first) = text.find("=\"\"").map(|i| i + 2) {
        at.retain(|i| *i != first);
        at.insert(0, first);
    }
    if at.len() < 2 {
        return Vec::new();
    }
    at.into_iter()
        .map(|i| ExpansionPlace { ranges: std::iter::once(i..i).collect(), choices: Vec::new() })
        .collect()
}

mod expand;
#[cfg(test)]
#[path = "../tests/unit/lib.rs"]
mod tests;
pub use expand::*;
