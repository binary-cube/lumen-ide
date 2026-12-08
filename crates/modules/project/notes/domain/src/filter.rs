//! What the search and the filters keep, as specifications combined (each says whether a
//! note holds it; a filter holds when all of its do): the words typed (all of them, any
//! case, in the title, the start of the text, the labels' names — or the note found in its
//! pages' text by the content's search), the labels chosen (any of them), the colors chosen
//! (any of them), only the pinned notes.
//!
//! The field takes a short syntax too: `#bug` a label, `color:red` a color, `is:pinned`.

use std::collections::HashSet;

use crate::ids::{LabelId, NoteId};
use crate::note::Note;
use crate::notebook::Notebook;

/// What was typed in the search field, read.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Query {
    /// The words searched for, lowercase.
    pub words: Vec<String>,
    /// Labels named with `#`, lowercase.
    pub labels: Vec<String>,
    /// Colors named with `color:`, lowercase.
    pub colors: Vec<String>,
    /// `is:pinned`.
    pub pinned: bool,
}

/// `text` as a query.
pub fn parse(text: &str) -> Query {
    let mut query = Query::default();
    for word in text.split_whitespace() {
        let lower = word.to_lowercase();
        if let Some(label) = lower.strip_prefix('#').filter(|l| !l.is_empty()) {
            query.labels.push(label.to_owned());
        } else if let Some(color) = lower.strip_prefix("color:").filter(|c| !c.is_empty()) {
            query.colors.push(color.to_owned());
        } else if lower == "is:pinned" {
            query.pinned = true;
        } else {
            query.words.push(lower);
        }
    }
    query
}

/// One thing a note is asked to hold (a specification).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Spec {
    /// Every word, in its title, excerpt or labels' names — or found in its text.
    Words(Vec<String>),
    /// One of these labels.
    AnyLabel(Vec<LabelId>),
    /// One of these colors.
    AnyColor(Vec<String>),
    Pinned,
}

/// A filter: specifications that must all hold, and the notes the content's search found
/// for its words.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Filter {
    pub specs: Vec<Spec>,
    pub found_in_text: HashSet<NoteId>,
}

impl Filter {
    /// The filter for `query` and the choices made beside it (`labels`, `colors`,
    /// `pinned`), labels named in the query found in `notebook`'s catalog.
    pub fn of(
        query: &Query,
        (labels, colors, pinned): (&[LabelId], &[String], bool),
        notebook: &Notebook,
    ) -> Self {
        let mut specs = Vec::new();
        if !query.words.is_empty() {
            specs.push(Spec::Words(query.words.clone()));
        }
        let mut any_label: Vec<LabelId> = labels.to_vec();
        for name in &query.labels {
            let named =
                notebook.labels.iter().filter(|l| query_name(&l.name).starts_with(name.as_str()));
            let ids: Vec<LabelId> = named.map(|l| l.id).collect();
            // A label nobody has: nothing holds it.
            if ids.is_empty() {
                specs.push(Spec::AnyLabel(Vec::new()));
            }
            any_label.extend(ids);
        }
        if !any_label.is_empty() {
            specs.push(Spec::AnyLabel(any_label));
        }
        let any_color: Vec<String> =
            colors.iter().cloned().chain(query.colors.iter().cloned()).collect();
        if !any_color.is_empty() {
            specs.push(Spec::AnyColor(any_color));
        }
        if pinned || query.pinned {
            specs.push(Spec::Pinned);
        }
        Self { specs, found_in_text: HashSet::new() }
    }

    /// Nothing asked: every note holds it.
    pub fn is_empty(&self) -> bool {
        self.specs.is_empty()
    }

    /// The words it searches for (none: it asks no words).
    pub fn words(&self) -> &[String] {
        self.specs
            .iter()
            .find_map(|s| match s {
                Spec::Words(words) => Some(words.as_slice()),
                _ => None,
            })
            .unwrap_or_default()
    }

    /// `note` holds every specification.
    pub fn holds(&self, note: &Note, notebook: &Notebook) -> bool {
        self.specs.iter().all(|spec| match spec {
            Spec::Words(words) => {
                self.found_in_text.contains(&note.id) || words_hold(words, note, notebook)
            }
            Spec::AnyLabel(labels) => note.meta.labels.iter().any(|l| labels.contains(l)),
            Spec::AnyColor(colors) => note.meta.color.as_ref().is_some_and(|c| colors.contains(c)),
            Spec::Pinned => notebook.is_pinned(note.id),
        })
    }
}

/// A label's name as the short syntax writes it after `#`: lowercase, its spaces dashes.
pub fn query_name(name: &str) -> String {
    name.to_lowercase().split_whitespace().collect::<Vec<_>>().join("-")
}

/// Every word is in `note`'s title, excerpt or labels' names.
fn words_hold(words: &[String], note: &Note, notebook: &Notebook) -> bool {
    let labels: Vec<&str> = note
        .meta
        .labels
        .iter()
        .filter_map(|l| notebook.label(*l))
        .map(|l| l.name.as_str())
        .collect();
    let haystack =
        format!("{} {} {}", note.meta.title, note.excerpt, labels.join(" ")).to_lowercase();
    words.iter().all(|w| haystack.contains(w.as_str()))
}

/// `name` holds every word (a folder's name).
pub fn name_holds(words: &[String], name: &str) -> bool {
    !words.is_empty() && {
        let name = name.to_lowercase();
        words.iter().all(|w| name.contains(w.as_str()))
    }
}

/// Where `words` are in `label` (any case): the byte where each character found starts, in
/// order, for its row to light them.
pub fn found_in(label: &str, words: &[String]) -> Vec<usize> {
    let chars: Vec<(usize, char)> = label.char_indices().collect();
    let mut lit = Vec::new();
    for word in words {
        let wanted: Vec<char> = word.chars().collect();
        if wanted.is_empty() || wanted.len() > chars.len() {
            continue;
        }
        let same = |a: char, b: char| a == b || a.to_lowercase().eq(b.to_lowercase());
        let mut i = 0;
        while i + wanted.len() <= chars.len() {
            if wanted.iter().enumerate().all(|(k, w)| same(chars[i + k].1, *w)) {
                lit.extend(chars[i..i + wanted.len()].iter().map(|(at, _)| *at));
                i += wanted.len();
            } else {
                i += 1;
            }
        }
    }
    lit.sort_unstable();
    lit.dedup();
    lit
}

#[cfg(test)]
#[path = "../tests/unit/filter.rs"]
mod tests;
