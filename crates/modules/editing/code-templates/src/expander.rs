//! The templates as an expander (the abbreviation before the cursor looked up in the project's
//! templates, then the built-in ones, at a priority over the others: a template named as an
//! abbreviation wins; a link of the editor's chain of responsibility for Tab) and as a source
//! of the completion list (the abbreviations starting with what's typed).

use std::sync::Arc;

use code_intelligence::{CompletionSource, ExpandAt, Expander, Expansion, SourceItem};
use code_templates_domain::{Catalog, Where, expand, suggestions};

use crate::state::State;
use crate::variables::Resolver;

/// Asked before the expanders at the normal priority (an abbreviation's own).
const PRIORITY: i32 = 10;

#[derive(Debug)]
pub struct TemplatesExpander(pub Arc<State>);

impl Expander for TemplatesExpander {
    /// Its languages are its templates' (data): it's asked in every one.
    fn languages(&self) -> &[&'static str] {
        &[]
    }

    fn applies(&self, _language: &str) -> bool {
        true
    }

    fn priority(&self) -> i32 {
        PRIORITY
    }

    /// From memory only: a project's templates not read yet aren't waited for.
    fn expand(&self, at: &ExpandAt<'_>) -> Option<Expansion> {
        if !self.0.switches().on_tab {
            return None;
        }
        let catalogs = self.0.catalogs(at);
        let catalogs: Vec<&Catalog> = catalogs.iter().map(Arc::as_ref).collect();
        let contributed = self.0.variables();
        let values = Resolver { at, contributed: &contributed };
        let (parents, places) = self.0.lineage(at.language);
        expand(&catalogs, (Where { at, parents: &parents, places: &places }, &values))
    }
}

/// The templates in the completion list: those whose abbreviation starts with what's typed,
/// put with their places when chosen.
#[derive(Debug)]
pub struct TemplatesSource(pub Arc<State>);

impl CompletionSource for TemplatesSource {
    fn items(&self, at: &ExpandAt<'_>) -> Vec<SourceItem> {
        if !self.0.switches().in_completion {
            return Vec::new();
        }
        let catalogs = self.0.catalogs(at);
        let catalogs: Vec<&Catalog> = catalogs.iter().map(Arc::as_ref).collect();
        let contributed = self.0.variables();
        let values = Resolver { at, contributed: &contributed };
        let (parents, places) = self.0.lineage(at.language);
        suggestions(&catalogs, (Where { at, parents: &parents, places: &places }, &values))
    }
}
