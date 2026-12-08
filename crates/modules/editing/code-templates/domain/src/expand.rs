//! What's before the cursor expanded: the abbreviation at its end looked up in the catalogs
//! (nearest first), its body written out at the line's indentation.

use code_intelligence::{CompletionItem, CompletionKind, ExpandAt, Expansion, Places, SourceItem};
use snippet_syntax::{Indent, render};

use crate::catalog::{Catalog, Lookup};
use crate::template::Template;

/// The abbreviation `line_before` ends with: the run of abbreviation characters before the
/// cursor, starting the line or after a space or a tag's `>` (not in the middle of a word,
/// nor a member's name after `->` or a value after `=>`).
pub fn abbreviation_before(line_before: &str) -> Option<&str> {
    let start = line_before
        .char_indices()
        .rev()
        .take_while(|(_, c)| abbreviation_char(*c))
        .last()
        .map(|(i, _)| i)?;
    let mut before = line_before[..start].chars().rev();
    let (last, ahead) = (before.next(), before.next());
    let arrow = last == Some('>') && matches!(ahead, Some('-' | '='));
    let alone =
        !arrow && last.is_none_or(|c| c.is_whitespace() || matches!(c, '>' | '(' | '{' | ';'));
    alone.then_some(&line_before[start..])
}

fn abbreviation_char(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '-' | '_' | '.' | ':' | '!' | '@' | '#')
}

/// Where templates are looked up: the cursor (`at`, its place asked of it when a template
/// needs it), the languages the one at the cursor takes templates from (nearest first) and
/// the places it names.
#[derive(Debug, Clone, Copy)]
pub struct Where<'a> {
    pub at: &'a ExpandAt<'a>,
    pub parents: &'a [&'a str],
    pub places: &'a [&'a str],
}

impl<'a> Where<'a> {
    /// At `at`, its language taking no other's templates and naming no places.
    pub fn at(at: &'a ExpandAt<'a>) -> Self {
        Self { at, parents: &[], places: &[] }
    }

    /// The templates' lookup there, the cursor's place asked through `context`.
    fn lookup(
        &self,
        languages: &'a [&'a str],
        context: &'a dyn Fn() -> Option<&'static str>,
    ) -> Lookup<'a> {
        Lookup { languages, places: self.places, context }
    }
}

/// The expansion of the abbreviation before the cursor, by the first of `catalogs` (nearest
/// first) that knows it where the cursor is.
pub fn expand(
    catalogs: &[&Catalog],
    (place, values): (Where<'_>, &dyn snippet_syntax::Variables),
) -> Option<Expansion> {
    let at = place.at;
    let abbreviation = abbreviation_before(at.line_before)?;
    let languages = languages(at, place.parents);
    let context = || at.context();
    let lookup = place.lookup(&languages, &context);
    let template = catalogs.iter().find_map(|c| c.resolve(&lookup, abbreviation))?;
    let rendered = render(&template.body, values, Indent { line: at.indent, unit: at.unit });
    // Too long to write out whole: nothing put rather than a part.
    (!rendered.cut).then(|| Expansion::snippet(abbreviation.len(), rendered))
}

/// The most templates offered in the completion list at once.
pub const MAX_SUGGESTIONS: usize = 20;

/// The variable a template surrounds the chosen text with.
pub const SELECTION: &str = "SELECTION";

/// The templates whose abbreviation starts with what's before the cursor, for the completion
/// list (nearest place first: an abbreviation a nearer one has hides the farther ones), each
/// written out as it would be put, with its places. With a text chosen (`at.selection`), the
/// templates that surround it (their body names `$SELECTION`), whatever is typed.
pub fn suggestions(
    catalogs: &[&Catalog],
    (place, values): (Where<'_>, &dyn snippet_syntax::Variables),
) -> Vec<SourceItem> {
    let at = place.at;
    let prefix = match at.selection {
        Some(_) => "",
        None => {
            let Some(typed) = abbreviation_before(at.line_before) else { return Vec::new() };
            typed
        }
    };
    let languages = languages(at, place.parents);
    let context = || at.context();
    let lookup = place.lookup(&languages, &context);
    let mut offered: Vec<SourceItem> = Vec::new();
    for catalog in catalogs {
        for (abbreviation, template) in catalog.starting(&lookup, prefix) {
            if offered.len() >= MAX_SUGGESTIONS {
                return offered;
            }
            let surrounds = || template.body.variables().contains(&SELECTION);
            if (at.selection.is_some() && !surrounds())
                || offered.iter().any(|o| o.item.label == abbreviation)
            {
                continue;
            }
            // Too long to write out whole (a huge selection surrounded): not offered.
            let Some(item) = listed(abbreviation, template, (at, values)) else { continue };
            offered.push(SourceItem { item, replace: prefix.len() });
        }
    }
    offered
}

/// The language at the cursor, then `parents`.
fn languages<'a>(at: &'a ExpandAt<'a>, parents: &'a [&'a str]) -> Vec<&'a str> {
    std::iter::once(at.language).chain(parents.iter().copied()).collect()
}

/// `template` as a completion item, written out where `at` is; none when it's too long to
/// write out whole.
fn listed(
    abbreviation: &str,
    template: &Template,
    (at, values): (&ExpandAt<'_>, &dyn snippet_syntax::Variables),
) -> Option<CompletionItem> {
    let indent = Indent { line: at.indent, unit: at.unit };
    let rendered = render(&template.body, values, indent);
    if rendered.cut {
        return None;
    }
    let cursor = rendered.first_cursor();
    let places = Places::of(&rendered);
    let detail = Some(template.data.description.clone()).filter(|d| !d.is_empty());
    Some(CompletionItem {
        label: abbreviation.to_owned(),
        kind: CompletionKind::Snippet,
        detail,
        cursor_back: rendered.text.get(cursor..).map_or(0, |after| after.chars().count()),
        insert: rendered.text,
        places,
        ..CompletionItem::default()
    })
}
