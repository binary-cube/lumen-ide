//! MySQL's plan as a tree (`EXPLAIN ANALYZE`) read line by line into nodes, its joins and filters.

use super::*;

/// What a line of MySQL's tree (`-> Table scan on c  (cost=205 rows=2000) (actual
/// time=0.239..1.07 rows=2000 loops=1)`) says: its words and its figures.
#[derive(Debug, Default, PartialEq)]
pub(super) struct TreeLine {
    pub(super) words: String,
    pub(super) startup_cost: Option<f64>,
    pub(super) total_cost: Option<f64>,
    pub(super) rows: Option<f64>,
    pub(super) actual: Option<(f64, f64, f64, f64)>,
    pub(super) never: bool,
}

/// The figures after a line's words.
pub(super) fn tree_line(text: &str) -> TreeLine {
    let mut line = TreeLine::default();
    let markers = ["(cost=", "(actual time=", "(never executed)", "(rows="];
    let start = markers
        .iter()
        .filter_map(|m| {
            let mut from = 0;
            // The figures' own parenthesis follows a space (a condition's doesn't name them).
            while let Some(at) = text[from..].find(m) {
                let at = from + at;
                if at > 0 && text.as_bytes()[at - 1] == b' ' {
                    return Some(at);
                }
                from = at + 1;
            }
            None
        })
        .min();
    let (words, figures) = match start {
        Some(at) => (&text[..at], &text[at..]),
        None => (text, ""),
    };
    line.words = words.trim().to_owned();
    for group in figures.split('(').skip(1) {
        let group = group.trim().trim_end_matches(')').trim();
        if group.starts_with("never executed") {
            line.never = true;
            continue;
        }
        let actual = group.strip_prefix("actual ");
        let mut time = None;
        let mut rows = None;
        let mut loops = None;
        let mut cost = None;
        for part in actual.unwrap_or(group).split_whitespace() {
            let Some((name, value)) = part.split_once('=') else { continue };
            let pair = |v: &str| -> Option<(Option<f64>, f64)> {
                match v.split_once("..") {
                    Some((a, b)) => Some((a.parse().ok(), b.parse().ok()?)),
                    None => Some((None, v.parse().ok()?)),
                }
            };
            match name {
                "time" => time = pair(value),
                "cost" => cost = pair(value),
                "rows" => rows = value.parse::<f64>().ok(),
                "loops" => loops = value.parse::<f64>().ok(),
                _ => {}
            }
        }
        if actual.is_some() {
            let (first, all) = time.unwrap_or((None, 0.0));
            line.actual =
                Some((first.unwrap_or(0.0), all, rows.unwrap_or(0.0), loops.unwrap_or(1.0)));
        } else {
            if let Some((startup, total)) = cost {
                line.startup_cost = startup;
                line.total_cost = Some(total);
            }
            line.rows = rows.or(line.rows);
        }
    }
    line
}

/// The text after `prefix` up to ` using `, and what follows `using` (its index).
pub(super) fn on_using(words: &str, prefix: &str) -> Option<(String, Option<String>, String)> {
    let rest = words.strip_prefix(prefix)?;
    let (object, after) = match rest.split_once(" using ") {
        Some((object, after)) => (object.trim(), after),
        None => {
            let (object, after) = rest.split_once(' ').unwrap_or((rest, ""));
            return Some((object.to_owned(), None, after.trim().to_owned()));
        }
    };
    let (index, after) = after.split_once(' ').unwrap_or((after, ""));
    Some((object.to_owned(), Some(index.to_owned()), after.trim().to_owned()))
}

/// A tree line's words read into a node: its kind, object, index and conditions.
pub(super) fn tree_node(words: &str) -> ProfileNode {
    let mut node = ProfileNode::new(OpKind::guess(words), words);
    // The server's own (`<temporary>`, `<subquery2>`): named in the words, no table.
    let object =
        |name: &str| (!name.starts_with('<')).then(|| ObjectRef::new(ObjectKind::Table, name));
    let lower = words.to_ascii_lowercase();
    if let Some(scanned) = scan_node(words, &object) {
        return scanned;
    }
    let after = |prefix: &str| words.strip_prefix(prefix).map(str::trim);
    if let Some(cond) = after("Filter:") {
        node.op = OpKind::Other;
        node.name = "Filter".to_owned();
        node.conditions.push(Condition::new(CondKind::Filter, cond));
    } else if let Some(keys) = after("Sort:")
        .or_else(|| after("Sort row IDs:"))
        .or_else(|| after("Sort with duplicate removal:"))
    {
        node.op = OpKind::Sort;
        node.conditions.push(Condition::new(CondKind::SortKey, keys));
    } else if lower.starts_with("group aggregate") {
        node.op = OpKind::Aggregate(AggStrategy::Sorted);
    } else if lower.starts_with("aggregate using temporary table") {
        node.op = OpKind::Aggregate(AggStrategy::Hashed);
    } else if lower.starts_with("aggregate") {
        node.op = OpKind::Aggregate(AggStrategy::Plain);
    } else if lower.starts_with("nested loop") {
        node.op = OpKind::NestedLoop;
        node.join = Some(join_of(&lower));
    } else if lower.contains("hash join")
        || lower.starts_with("hash semijoin")
        || lower.starts_with("hash antijoin")
    {
        node.op = OpKind::HashJoin;
        node.join = Some(join_of(&lower));
        if let Some(open) = words.find('(') {
            let cond = words[open..].trim();
            node.conditions.push(Condition::new(CondKind::HashCond, cond));
        }
    } else if lower == "hash" {
        node.op = OpKind::Hash;
    } else if lower.starts_with("limit") {
        node.op = OpKind::Limit;
    } else if lower.starts_with("materialize") || lower.starts_with("temporary table") {
        node.op = OpKind::Materialize;
        if lower.starts_with("materialize cte") || lower.starts_with("materialize recursive cte") {
            node.role = Some(ChildRole::Cte);
        }
    } else if lower.starts_with("window") {
        node.op = OpKind::WindowAgg;
    } else if lower.starts_with("remove duplicate") {
        node.op = OpKind::Unique;
    } else if lower.starts_with("union")
        || lower.starts_with("append")
        || lower.starts_with("intersect")
        || lower.starts_with("except")
    {
        node.op = OpKind::Append;
    } else if lower.starts_with("select #") {
        node.op = OpKind::Other;
        node.role = Some(ChildRole::SubPlan);
    } else if lower.starts_with("rows fetched before execution")
        || lower.starts_with("zero rows")
        || lower.starts_with("constant row")
    {
        node.op = OpKind::Result;
    } else if let Some(table) = after("Update ") {
        node.op = OpKind::ModifyTable(WriteKind::Update);
        node.object = object(table.split_whitespace().next().unwrap_or(table));
    } else if let Some(table) = after("Delete from ") {
        node.op = OpKind::ModifyTable(WriteKind::Delete);
        node.object = object(table.split_whitespace().next().unwrap_or(table));
    } else if let Some(table) = after("Insert into ") {
        node.op = OpKind::ModifyTable(WriteKind::Insert);
        node.object = object(table.split_whitespace().next().unwrap_or(table));
    } else if lower.starts_with("stream results") {
        node.op = OpKind::Other;
    }
    node
}

/// A scan's or a lookup's line (`Index range scan on t using i over …`): its kind, its table
/// (`object`: none for the server's own), its index, its direction, its condition. `None`:
/// not one.
fn scan_node(words: &str, object: &dyn Fn(&str) -> Option<ObjectRef>) -> Option<ProfileNode> {
    let scans: [(&str, OpKind); 12] = [
        ("Table scan on ", OpKind::SeqScan),
        ("Covering index skip scan on ", OpKind::IndexOnlyScan),
        ("Index skip scan on ", OpKind::IndexScan),
        ("Covering index range scan on ", OpKind::IndexOnlyScan),
        ("Index range scan on ", OpKind::IndexScan),
        ("Covering index scan on ", OpKind::IndexOnlyScan),
        ("Index scan on ", OpKind::IndexScan),
        ("Single-row covering index lookup on ", OpKind::IndexOnlyScan),
        ("Single-row index lookup on ", OpKind::IndexScan),
        ("Covering index lookup on ", OpKind::IndexOnlyScan),
        ("Index lookup on ", OpKind::IndexScan),
        ("Full-text index search on ", OpKind::IndexScan),
    ];
    for (prefix, op) in scans {
        if let Some((name, index, rest)) = on_using(words, prefix) {
            let mut node = ProfileNode::new(op, words);
            node.object = object(&name);
            node.index = index;
            let rest = rest.trim();
            if rest.contains("(reverse)") {
                node.scan_direction = Some(ScanDirection::Backward);
            }
            let cond = rest.strip_prefix("over ").unwrap_or(rest).trim();
            let cond = cond.trim_end_matches("(reverse)").trim();
            if !cond.is_empty() {
                node.conditions.push(Condition::new(CondKind::IndexCond, cond));
            }
            return Some(node);
        }
    }
    None
}

pub(super) fn join_of(lower: &str) -> JoinKind {
    if lower.contains("left") {
        JoinKind::Left
    } else if lower.contains("antijoin") {
        JoinKind::Anti
    } else if lower.contains("semijoin") {
        JoinKind::Semi
    } else if lower.contains("outer") {
        JoinKind::Full
    } else {
        JoinKind::Inner
    }
}

/// Reads MySQL's `EXPLAIN ANALYZE` (or `EXPLAIN FORMAT=TREE`): a node a line, its depth by
/// its indentation (four spaces a level), its figures per loop (the time of its first and
/// of all its rows, its rows, its loops). A filter over a single scan gives the scan its
/// condition and the rows it removed (as PostgreSQL's scans say them).
pub fn parse_tree(text: &str, depth: ProfileDepth) -> Result<Profile, DbError> {
    let mut profile = Profile::new(Default::default(), depth);
    let mut stack: Vec<(usize, NodeId)> = Vec::new();
    for raw in text.lines() {
        let trimmed = raw.trim_start();
        let Some(body) = trimmed.strip_prefix("->") else {
            // A line of its own words (a long condition broken): the node before's.
            if let Some((_, last)) = stack.last()
                && !trimmed.is_empty()
            {
                let node = &mut profile.nodes[last.index()];
                node.name.push(' ');
                node.name.push_str(trimmed.trim());
            }
            continue;
        };
        let indent = raw.len() - trimmed.len();
        let line = tree_line(body.trim());
        let mut node = tree_node(&line.words);
        node.estimates.startup_cost = line.startup_cost;
        node.estimates.total_cost = line.total_cost;
        node.estimates.rows = line.rows;
        if let Some((first, all, rows, loops)) = line.actual {
            node.actuals.startup_ms = Some(first);
            node.actuals.total_ms = Some(all);
            node.actuals.rows = Some(rows);
            node.actuals.loops = Some(loops);
        }
        if line.never {
            node.actuals.never_executed = true;
            node.actuals.loops = Some(0.0);
        }
        while stack.last().is_some_and(|(d, _)| *d >= indent) {
            stack.pop();
        }
        let parent = stack.last().map(|(_, id)| *id);
        let id = profile.push(parent, node);
        stack.push((indent, id));
    }
    if profile.nodes.is_empty() {
        return Err(invalid("no step"));
    }
    fold_filters(&mut profile);
    if let Some(root) = profile.roots.first().map(|r| profile.node(*r).clone())
        && let Some(ms) = root.actuals.total_ms
    {
        profile.statement.execution_ms = Some(ms * root.actuals.loops.unwrap_or(1.0).max(1.0));
    }
    profile.mark_size();
    Ok(profile)
}

/// A `Filter` whose only child is a scan: the scan gets its condition and the rows it
/// removed (its rows read less the filter's), as the analysis reads scans.
pub(super) fn fold_filters(profile: &mut Profile) {
    for i in 0..profile.nodes.len() {
        let filter = &profile.nodes[i];
        if filter.name != "Filter" || filter.children.len() != 1 {
            continue;
        }
        let child = filter.children[0];
        let Some(cond) = filter.condition(&CondKind::Filter).map(str::to_owned) else { continue };
        let kept = filter.total_rows();
        let scan = &mut profile.nodes[child.index()];
        if !scan.op.is_scan() {
            continue;
        }
        if scan.condition(&CondKind::Filter).is_none() {
            scan.conditions.push(Condition::new(CondKind::Filter, cond));
        }
        if let (Some(read), Some(kept)) = (scan.total_rows(), kept) {
            let loops = scan.actuals.loops.unwrap_or(1.0).max(1.0);
            scan.actuals.rows_removed_by_filter = Some(((read - kept) / loops).max(0.0));
        }
    }
}
