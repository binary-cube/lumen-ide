//! The templates in force, by (language, abbreviation): a template of a nearer place hides one
//! of a farther with the same abbreviation (the project's over the global ones over the
//! built-in ones); in one place, the one naming the language at the cursor over one of a
//! language it takes templates from (TypeScript: JavaScript's), over one for every language;
//! then one limited to the cursor's place in its language (`class-body`) over one for
//! anywhere, then the first written. A template limited to a place is offered only there.

use std::cell::OnceCell;
use std::collections::HashMap;
use std::sync::Arc;

use crate::template::Template;

/// The most templates a catalog holds (the rest are let go: a project's files come from anyone).
pub const MAX_TEMPLATES: usize = 2_000;

/// The key of the templates for every language.
const ANY: &str = "*";

/// Where a template is looked for: the language at the cursor, then those it takes templates
/// from (nearest first); the places the cursor's language names (a template limited to
/// another is for anywhere here: a language naming no places takes them all), and the
/// cursor's place, found only if a template is limited to one.
#[derive(Clone, Copy)]
pub struct Lookup<'a> {
    pub languages: &'a [&'a str],
    pub places: &'a [&'a str],
    pub context: &'a dyn Fn() -> Option<&'static str>,
}

impl<'a> Lookup<'a> {
    /// In `languages`, naming no places.
    pub fn of(languages: &'a [&'a str]) -> Self {
        Self { languages, places: &[], context: &nowhere }
    }
}

fn nowhere() -> Option<&'static str> {
    None
}

impl std::fmt::Debug for Lookup<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Lookup").field("languages", &self.languages).finish_non_exhaustive()
    }
}

/// The templates in force, looked up in memory.
#[derive(Debug, Clone, Default)]
pub struct Catalog {
    /// Every template of a (language, abbreviation), in the order written.
    by_key: HashMap<(String, String), Vec<Arc<Template>>>,
    count: usize,
}

impl Catalog {
    /// The catalog of `templates` (any order; at most [`MAX_TEMPLATES`]).
    pub fn new(templates: impl IntoIterator<Item = Template>) -> Self {
        let mut catalog = Self::default();
        for template in templates.into_iter().take(MAX_TEMPLATES) {
            catalog.add(Arc::new(template));
        }
        catalog
    }

    fn add(&mut self, template: Arc<Template>) {
        self.count += 1;
        let languages: Vec<String> = if template.data.languages.is_empty() {
            vec![ANY.to_owned()]
        } else {
            template.data.languages.clone()
        };
        for language in languages {
            for abbreviation in &template.data.abbreviations {
                let key = (language.clone(), abbreviation.clone());
                self.by_key.entry(key).or_default().push(Arc::clone(&template));
            }
        }
    }

    /// The template `abbreviation` names where `lookup` is, if one does.
    pub fn resolve(&self, lookup: &Lookup<'_>, abbreviation: &str) -> Option<&Arc<Template>> {
        let mut found: Vec<(usize, &Arc<Template>)> = Vec::new();
        let languages = lookup.languages.iter().copied().chain([ANY]);
        for (rank, language) in languages.enumerate() {
            let key = (language.to_owned(), abbreviation.to_owned());
            found.extend(self.by_key.get(&key).into_iter().flatten().map(|t| (rank, t)));
        }
        // Nearer place, nearer language, limited to a place: a stable sort keeps the order
        // written among the rest.
        let limited =
            |t: &Template| t.data.context.as_deref().is_some_and(|c| lookup.places.contains(&c));
        found.sort_by_key(|(rank, t)| (std::cmp::Reverse(t.scope), *rank, !limited(t)));
        let here = OnceCell::new();
        found.into_iter().map(|(_, t)| t).find(|t| match t.data.context.as_deref() {
            Some(limited) if lookup.places.contains(&limited) => {
                *here.get_or_init(|| (lookup.context)()) == Some(limited)
            }
            _ => true,
        })
    }

    /// The abbreviations in force where `lookup` is starting with `prefix`, each with its
    /// template (as [`Self::resolve`] would answer).
    pub fn starting(&self, lookup: &Lookup<'_>, prefix: &str) -> Vec<(&str, &Arc<Template>)> {
        let wanted = |l: &str| l == ANY || lookup.languages.contains(&l);
        let mut names: Vec<&str> = self
            .by_key
            .keys()
            .filter(|(l, a)| wanted(l) && a.starts_with(prefix))
            .map(|(_, a)| a.as_str())
            .collect();
        names.sort_unstable();
        names.dedup();
        names.into_iter().filter_map(|a| Some((a, self.resolve(lookup, a)?))).collect()
    }

    /// How many templates it was made of.
    pub fn len(&self) -> usize {
        self.count
    }

    pub fn is_empty(&self) -> bool {
        self.count == 0
    }
}
