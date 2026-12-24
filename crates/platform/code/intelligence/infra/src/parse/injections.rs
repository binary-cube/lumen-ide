//! The languages inside others (a script in HTML, SQL in a string) found and their ranges narrowed to what holds them.

use super::*;

/// The injections in a layer (only in `scope`, if given), from all sources, without
/// overlaps (the highest-priority source wins).
/// The conditions evaluated here, beyond those the query engine does itself.
pub(crate) const EVALUATED: &[&str] = &["has-ancestor?", "offset!"];

/// Whether `found` meets its `#has-ancestor? @capture "kind" …` (the query engine leaves
/// such predicates to whoever asks: unchecked, the pattern would match anywhere).
pub(super) fn has_its_ancestors(
    query: &tree_sitter::Query,
    found: &tree_sitter::QueryMatch<'_, '_>,
) -> bool {
    use tree_sitter::QueryPredicateArg::{Capture, String as Text};
    query.general_predicates(found.pattern_index).iter().all(|predicate| {
        if &*predicate.operator != "has-ancestor?" {
            return true;
        }
        let Some(Capture(index)) = predicate.args.first() else { return true };
        let kinds: Vec<&str> = predicate.args[1..]
            .iter()
            .filter_map(|arg| if let Text(kind) = arg { Some(&**kind) } else { None })
            .collect();
        found.captures().iter().filter(|c| c.index == *index).all(|c| {
            std::iter::successors(c.node.parent(), tree_sitter::Node::parent)
                .any(|node| kinds.contains(&node.kind()))
        })
    })
}

/// `range` of capture `index` after its `#offset! @capture _ start _ end` (columns, on the
/// capture's own lines: a template literal without its backticks).
pub(super) fn narrowed(
    query: &Query,
    (pattern, index): (usize, u32),
    range: Range<usize>,
) -> Range<usize> {
    use tree_sitter::QueryPredicateArg::{Capture, String as Text};
    let column = |arg: Option<&tree_sitter::QueryPredicateArg>| match arg {
        Some(Text(number)) => number.parse::<isize>().unwrap_or(0),
        _ => 0,
    };
    let offset = query.general_predicates(pattern).iter().find(|p| {
        &*p.operator == "offset!" && matches!(p.args.first(), Some(Capture(c)) if *c == index)
    });
    let Some(offset) = offset else { return range };
    let start = range.start.saturating_add_signed(column(offset.args.get(2)));
    let end = range.end.saturating_add_signed(column(offset.args.get(4)));
    if start <= end { start..end } else { range }
}

pub(super) fn find_injections(
    (config, host): (&SyntaxConfig, &GrammarEntry),
    (layer, text): (&Layer, &TextSnapshot),
    scope: Option<&[Range<usize>]>,
) -> Vec<Injection> {
    let mut found = Vec::new();
    let root = layer.tree.root_node();
    let whole = [root.byte_range()];
    let ranges = scope.unwrap_or(&whole);

    // 1. Declarative: injections.scm.
    if let Some(query) = &layer.queries.injections {
        declared((config, query), (root, text, ranges), &mut found);
    }

    // 2. Rules from modules.
    let ctx = InjectionContext {
        host: &layer.language,
        language: &host.grammar.ts,
        root,
        text,
        changed: scope,
    };
    for provider in &config.providers {
        if provider.hosts().is_empty() || provider.hosts().contains(&layer.language) {
            provider.detect(&ctx, &mut found);
        }
    }

    // 3. Markers in comments and 4. content sniffers, in a single pass.
    scan_strings((config, host), (root, text, scope), &mut found);

    // No overlaps and no duplicates; languages without a grammar are ignored.
    found.retain(|i| config.grammars.contains(&i.language) && i.language != layer.language);
    without_overlaps(found)
}

/// The injections `injections.scm` declares in `ranges` of the tree: a language named by the
/// pattern or by a capture, each content alone or combined with the others of its language.
fn declared(
    (config, query): (&SyntaxConfig, &Query),
    (root, text, ranges): (tree_sitter::Node<'_>, &TextSnapshot, &[Range<usize>]),
    found: &mut Vec<Injection>,
) {
    let names = query.capture_names();
    let content = names.iter().position(|n| *n == "injection.content");
    let language_capture = names.iter().position(|n| *n == "injection.language");
    let mut combined: HashMap<LanguageId, Vec<Range<usize>>> = HashMap::new();
    let mut cursor = QueryCursor::new();
    for range in ranges {
        cursor.set_byte_range(range.clone());
        let mut matches = cursor.matches(query, root, SnapshotText(text));
        while let Some(m) = matches.next() {
            if !has_its_ancestors(query, m) {
                continue;
            }
            let mut language = None;
            let mut is_combined = false;
            for prop in query.property_settings(m.pattern_index) {
                match (&*prop.key, prop.value.as_deref()) {
                    ("injection.language", Some(v)) => language = Some(config.grammars.named(v)),
                    ("injection.combined", _) => is_combined = true,
                    _ => {}
                }
            }
            if let Some(i) = language_capture
                && let Some(c) = m.captures().iter().find(|c| c.index as usize == i)
            {
                language = Some(config.grammars.named(&text.slice(c.node.byte_range())));
            }
            let (Some(language), Some(content)) = (language, content) else { continue };
            for c in m.captures().iter().filter(|c| c.index as usize == content) {
                let range = narrowed(query, (m.pattern_index, c.index), c.node.byte_range());
                if is_combined {
                    combined.entry(language.clone()).or_default().push(range);
                } else {
                    found.push(Injection {
                        ranges: vec![range],
                        language: language.clone(),
                        source: InjectionSource::Declarative,
                    });
                }
            }
        }
    }
    found.extend(combined.into_iter().map(|(language, mut ranges)| {
        ranges.sort_by_key(|r| r.start);
        ranges.dedup();
        Injection { ranges, language, source: InjectionSource::Declarative }
    }));
}

/// The injections kept: the strongest source first, none overlapping one kept before.
fn without_overlaps(mut found: Vec<Injection>) -> Vec<Injection> {
    found.sort_by_key(|i| std::cmp::Reverse(i.source));
    let mut accepted: Vec<Injection> = Vec::new();
    for injection in found {
        let clash = accepted.iter().any(|a| {
            a.ranges
                .iter()
                .any(|x| injection.ranges.iter().any(|y| x.start < y.end && y.start < x.end))
        });
        if !clash {
            accepted.push(injection);
        }
    }
    accepted
}

/// Walks the tree once: `language=...` markers in comments (applied to the next
/// string) and strings that look like another language. Subtrees outside `scope` are skipped.
pub(super) fn scan_strings(
    (config, host): (&SyntaxConfig, &GrammarEntry),
    (root, text, scope): (Node<'_>, &TextSnapshot, Option<&[Range<usize>]>),
    out: &mut Vec<Injection>,
) {
    let content_kinds = host.grammar.string_content_nodes;
    if content_kinds.is_empty() {
        return;
    }
    let sniffers: Vec<&Arc<dyn ContentSniffer>> =
        config.sniffers.iter().filter(|s| config.grammars.contains(&s.language())).collect();
    let in_scope = |r: &Range<usize>| scope.is_none_or(|s| s.iter().any(|c| overlaps(r, c)));
    let mut pending_marker: Option<(LanguageId, usize)> = None;
    let mut cursor = root.walk();
    'walk: loop {
        let node = cursor.node();
        let range = node.byte_range();
        let visible = in_scope(&range);
        if visible && node.kind().contains("comment") {
            if range.len() < 1024
                && let Some(name) = comment_marker(&text.slice(range.clone()))
            {
                pending_marker = Some((config.grammars.named(&name), node.end_position().row));
            }
        } else if visible && content_kinds.contains(&node.kind()) {
            // The marker applies to the first string on the same line or on the next one.
            match pending_marker.take() {
                Some((language, row)) if node.start_position().row <= row + 1 => {
                    out.push(Injection {
                        ranges: vec![range],
                        language,
                        source: InjectionSource::CommentMarker,
                    });
                }
                _ if !sniffers.is_empty() && range.len() >= 2 && range.len() <= SNIFF_MAX => {
                    // The quick filter on the first visible character avoids copying the text.
                    let first = text
                        .chunks_in(range.clone())
                        .flat_map(str::chars)
                        .find(|c| !c.is_whitespace());
                    if let Some(first) =
                        first.filter(|c| sniffers.iter().any(|s| s.may_start_with(*c)))
                    {
                        let content = text.slice(range.clone());
                        let best = sniffers
                            .iter()
                            .filter(|s| s.may_start_with(first))
                            .filter_map(|s| s.sniff(&content).map(|c| (c, s.language())))
                            .filter(|(c, _)| *c >= SNIFF_THRESHOLD)
                            .max_by_key(|(c, _)| *c);
                        if let Some((_, language)) = best {
                            out.push(Injection {
                                ranges: vec![range],
                                language,
                                source: InjectionSource::Sniffed,
                            });
                        }
                    }
                }
                _ => {}
            }
        }
        // Descend only if the subtree touches the zones of interest.
        if visible && cursor.goto_first_child() {
            continue;
        }
        loop {
            if cursor.goto_next_sibling() {
                continue 'walk;
            }
            if !cursor.goto_parent() {
                break 'walk;
            }
        }
    }
}
