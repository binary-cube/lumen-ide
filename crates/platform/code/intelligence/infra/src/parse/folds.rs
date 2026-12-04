//! The folding ranges: computed from the tree, paired brackets, merged, and kept across edits.

use super::*;

/// [`shift_folds`] for all of a map's changes at once.
pub(super) fn map_folds(folds: &mut [FoldRange], map: &document::ChangeMap) {
    for fold in folds {
        let (start, before_start) = map.map(fold.start_byte);
        let (end, before_end) = map.map(fold.end_byte);
        fold.start_line = (i64::from(fold.start_line) + before_start).max(0) as u32;
        fold.end_line =
            (i64::from(fold.end_line) + before_end).max(i64::from(fold.start_line)) as u32;
        fold.start_byte = start;
        fold.end_byte = end.max(start);
    }
}

pub(super) fn shift_folds(folds: &mut [FoldRange], change: &TextChange) {
    let lines = change.new_end_point.line.0 as i64 - change.old_end_point.line.0 as i64;
    for fold in folds {
        if fold.start_byte >= change.old_end {
            fold.start_line = (fold.start_line as i64 + lines).max(0) as u32;
            fold.end_line = (fold.end_line as i64 + lines).max(0) as u32;
        } else if fold.end_byte >= change.old_end {
            fold.end_line = (fold.end_line as i64 + lines).max(fold.start_line as i64) as u32;
        }
        fold.start_byte = change.map(fold.start_byte);
        fold.end_byte = change.map(fold.end_byte).max(fold.start_byte);
    }
}

/// A layer's folding regions. Incremental: old regions outside the changed
/// zones are kept, and the changed zones are queried again.
pub(super) fn compute_folds(
    (layer, text): (&Layer, &TextSnapshot),
    scope: Option<&[Range<usize>]>,
    previous: Option<&[FoldRange]>,
) -> Vec<FoldRange> {
    let mut folds: Vec<FoldRange> = match (scope, previous) {
        // The changed zones are sorted and apart: the first one ending after a region's start
        // is the only one it may overlap.
        (Some(scope), Some(prev)) => prev
            .iter()
            .filter(|f| {
                let next = scope.partition_point(|c| c.end <= f.start_byte);
                !scope.get(next).is_some_and(|c| overlaps(&(f.start_byte..f.end_byte), c))
            })
            .cloned()
            .collect(),
        _ => Vec::new(),
    };
    let Some(query) = &layer.queries.folds else { return folds };
    let names = query.capture_names();
    let root = layer.tree.root_node();
    if names.contains(&"fold.pair") {
        paired_folds((query, root), text, &mut folds);
    }
    // The regions' starts, looked up for each match (thousands in a large file).
    let mut starts: std::collections::HashSet<usize> = folds.iter().map(|f| f.start_byte).collect();
    let whole = [root.byte_range()];
    let mut cursor = QueryCursor::new();
    for range in scope.unwrap_or(&whole) {
        cursor.set_byte_range(range.clone());
        let mut matches = cursor.matches(query, root, SnapshotText(text));
        while let Some(m) = matches.next() {
            let mut region = None;
            let mut count = None;
            for c in m.captures() {
                match names[c.index as usize] {
                    "fold" => region = Some((c.node, None)),
                    "fold.object" => region = Some((c.node, Some(true))),
                    "fold.array" => region = Some((c.node, Some(false))),
                    "count.object" => count = Some((c.node, true)),
                    "count.array" => count = Some((c.node, false)),
                    _ => {}
                }
            }
            let Some((node, own_count)) = region else { continue };
            let (start_byte, start_line) = trimmed_start(node, text);
            let end = node.end_position();
            let end_line =
                if end.column == 0 && end.row > 0 { end.row - 1 } else { end.row } as u32;
            if end_line <= start_line || !starts.insert(start_byte) {
                continue;
            }
            let label = |n: Node<'_>, object: bool| {
                let entries = entries(n);
                if object { FoldCount::Keys(entries) } else { FoldCount::Items(entries) }
            };
            let placeholder = count
                .map(|(n, object)| label(n, object))
                .or_else(|| own_count.map(|object| label(node, object)));
            folds.push(FoldRange {
                start_byte,
                end_byte: node.end_byte(),
                start_line,
                end_line,
                placeholder,
            });
        }
    }
    folds
}

/// Regions from pairs of flat directives (siblings in the tree, not an enclosing node),
/// e.g. Twig: `{% if %}` … `{% endif %}`. In the query, `@fold.pair` is the directive and
/// `@fold.key` its keyword; `X` is closed by `endX` (the nearest opening
/// with the same name). Unpaired openings (`{% set x = 1 %}`) are ignored.
///
/// Always computed over the whole layer: a pair can span unchanged zones.
pub(super) fn paired_folds(
    (query, root): (&Query, Node<'_>),
    text: &TextSnapshot,
    folds: &mut Vec<FoldRange>,
) {
    let names = query.capture_names();
    let mut cursor = QueryCursor::new();
    let mut matches = cursor.matches(query, root, SnapshotText(text));
    let mut open: HashMap<String, Vec<Node<'_>>> = HashMap::new();
    let mut pairs = Vec::new();
    while let Some(m) = matches.next() {
        let (mut directive, mut key) = (None, None);
        for c in m.captures() {
            match names[c.index as usize] {
                "fold.pair" => directive = Some(c.node),
                "fold.key" => key = Some(c.node),
                _ => {}
            }
        }
        let (Some(directive), Some(key)) = (directive, key) else { continue };
        let key = text.slice(key.byte_range()).trim().to_ascii_lowercase();
        match key.strip_prefix("end") {
            Some(name) if !name.is_empty() => {
                if let Some(start) = open.get_mut(name).and_then(Vec::pop) {
                    pairs.push((start, directive));
                }
            }
            _ => open.entry(key).or_default().push(directive),
        }
    }
    for (start, end) in pairs {
        let (start_byte, start_line) = trimmed_start(start, text);
        let end_line = end.end_position().row as u32;
        if end_line <= start_line {
            continue;
        }
        folds.retain(|f| f.start_byte != start_byte);
        folds.push(FoldRange {
            start_byte,
            end_byte: end.end_byte(),
            start_line,
            end_line,
            placeholder: None,
        });
    }
}

/// The real start of a node (offset, line), without leading whitespace: some
/// grammars (e.g. Twig) include in the token the whitespace and blank lines before it.
pub(super) fn trimmed_start(node: Node<'_>, text: &TextSnapshot) -> (usize, u32) {
    let start = node.start_byte();
    let row = node.start_position().row as u32;
    let first_line_end = (start + 256).min(node.end_byte());
    let head = text.slice(start..first_line_end);
    let skipped = head.len() - head.trim_start().len();
    if skipped == 0 {
        return (start, row);
    }
    let newlines = head[..skipped].matches('\n').count() as u32;
    (start + skipped, row + newlines)
}

/// The regions of all layers; on the same line, the largest region remains.
pub(super) fn merge_folds<'a>(all: impl Iterator<Item = &'a FoldRange>) -> Vec<FoldRange> {
    let mut by_line: HashMap<u32, FoldRange> = HashMap::new();
    for fold in all {
        match by_line.get(&fold.start_line) {
            Some(existing) if existing.end_line >= fold.end_line => {}
            _ => {
                by_line.insert(fold.start_line, fold.clone());
            }
        }
    }
    let mut folds: Vec<FoldRange> = by_line.into_values().collect();
    folds.sort_by_key(|f| f.start_line);
    folds
}

/// "12 keys", "1 item": counts the named children (excluding comments).
/// The entries of an object or a list (its named children, comments left out).
pub(super) fn entries(node: Node<'_>) -> usize {
    let mut cursor = node.walk();
    node.named_children(&mut cursor).filter(|c| !c.kind().contains("comment")).count()
}
