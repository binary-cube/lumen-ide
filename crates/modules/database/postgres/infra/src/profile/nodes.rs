//! PostgreSQL's plan nodes read: their operation and role, conditions, I/O, workers, children.

use super::*;

/// The group an unknown key goes to, by its prefix.
pub(super) fn group_of(key: &str) -> Option<&'static str> {
    if key.starts_with("Worker") {
        Some("Workers")
    } else if key.starts_with("JIT") {
        Some("JIT")
    } else if key.starts_with("Trigger") {
        Some("Triggers")
    } else {
        None
    }
}

pub(super) fn io_key(io: &mut Io, key: &str, v: &Json) -> bool {
    let slot: &mut Option<u64> = match key {
        "Shared Hit Blocks" => &mut io.shared_hit,
        "Shared Read Blocks" => &mut io.shared_read,
        "Shared Dirtied Blocks" => &mut io.shared_dirtied,
        "Shared Written Blocks" => &mut io.shared_written,
        "Local Hit Blocks" => &mut io.local_hit,
        "Local Read Blocks" => &mut io.local_read,
        "Local Dirtied Blocks" => &mut io.local_dirtied,
        "Local Written Blocks" => &mut io.local_written,
        "Temp Read Blocks" => &mut io.temp_read,
        "Temp Written Blocks" => &mut io.temp_written,
        _ => {
            let time: &mut Option<f64> = match key {
                "I/O Read Time" | "Shared I/O Read Time" => &mut io.read_ms,
                "I/O Write Time" | "Shared I/O Write Time" => &mut io.write_ms,
                "Local I/O Read Time" => &mut io.local_read_ms,
                "Local I/O Write Time" => &mut io.local_write_ms,
                "Temp I/O Read Time" => &mut io.temp_read_ms,
                "Temp I/O Write Time" => &mut io.temp_write_ms,
                _ => return false,
            };
            *time = number(v);
            return true;
        }
    };
    *slot = count(v);
    true
}

pub(super) fn op_of(name: &str, strategy: Option<&str>, operation: Option<&str>) -> OpKind {
    match name {
        "Seq Scan" | "Sample Scan" => OpKind::SeqScan,
        "Index Scan" => OpKind::IndexScan,
        "Index Only Scan" => OpKind::IndexOnlyScan,
        "Bitmap Heap Scan" => OpKind::BitmapHeapScan,
        "Bitmap Index Scan" => OpKind::BitmapIndexScan,
        "BitmapOr" => OpKind::MultiIndexOr,
        "Tid Scan" | "Tid Range Scan" => OpKind::TidScan,
        "Function Scan" | "Table Function Scan" => OpKind::FunctionScan,
        "Values Scan" => OpKind::ValuesScan,
        "CTE Scan" | "WorkTable Scan" => OpKind::CteScan,
        "Subquery Scan" => OpKind::SubqueryScan,
        "Nested Loop" => OpKind::NestedLoop,
        "Hash Join" => OpKind::HashJoin,
        "Merge Join" => OpKind::MergeJoin,
        "Hash" => OpKind::Hash,
        "Sort" => OpKind::Sort,
        "Incremental Sort" => OpKind::IncrementalSort,
        "Aggregate" => OpKind::Aggregate(match strategy {
            Some("Sorted") => AggStrategy::Sorted,
            Some("Hashed") => AggStrategy::Hashed,
            Some("Mixed") => AggStrategy::Mixed,
            _ => AggStrategy::Plain,
        }),
        "Group" => OpKind::Aggregate(AggStrategy::Sorted),
        "WindowAgg" => OpKind::WindowAgg,
        "Unique" => OpKind::Unique,
        "SetOp" => OpKind::SetOp,
        "Limit" => OpKind::Limit,
        "Materialize" => OpKind::Materialize,
        "Memoize" | "Result Cache" => OpKind::Memoize,
        "Gather" => OpKind::Gather,
        "Gather Merge" => OpKind::GatherMerge,
        "Append" => OpKind::Append,
        "Merge Append" => OpKind::MergeAppend,
        "Recursive Union" => OpKind::Compound,
        "Result" | "ProjectSet" => OpKind::Result,
        "LockRows" => OpKind::LockRows,
        "ModifyTable" => match operation {
            Some("Insert") => OpKind::ModifyTable(WriteKind::Insert),
            Some("Update") => OpKind::ModifyTable(WriteKind::Update),
            Some("Delete") => OpKind::ModifyTable(WriteKind::Delete),
            Some("Merge") => OpKind::ModifyTable(WriteKind::Merge),
            _ => OpKind::Other,
        },
        _ => OpKind::Other,
    }
}

pub(super) fn role_of(words: &str) -> Option<ChildRole> {
    Some(match words {
        "Outer" => ChildRole::Outer,
        "Inner" => ChildRole::Inner,
        "InitPlan" => ChildRole::InitPlan,
        "SubPlan" => ChildRole::SubPlan,
        "Member" => ChildRole::Member,
        "Subquery" => ChildRole::Subquery,
        _ => return None,
    })
}

/// A condition's text: a string, or a list (`Sort Key`) joined.
pub(super) fn condition_text(v: &Json) -> Option<String> {
    match v {
        Json::String(s) => Some(s.clone()),
        Json::Array(items) => {
            Some(items.iter().filter_map(Json::as_str).collect::<Vec<_>>().join(", "))
        }
        _ => None,
    }
}

/// A worker's figures (`Workers: [{"Worker Number": 0, …}]`).
pub(super) fn worker(map: &Map<String, Json>, block_size: u32) -> WorkerStats {
    let mut w = WorkerStats::default();
    let mut io = Io { block_size: Some(block_size), ..Io::default() };
    let mut has_io = false;
    for (key, v) in map {
        match key.as_str() {
            "Worker Number" => w.number = count(v).unwrap_or(0) as u32,
            "Actual Startup Time" => w.startup_ms = number(v),
            "Actual Total Time" => w.total_ms = number(v),
            "Actual Rows" => w.rows = number(v),
            "Actual Loops" => w.loops = number(v),
            k if io_key(&mut io, k, v) => has_io = true,
            k => w.extra.push(Extra::new(k, extra_value(v))),
        }
    }
    if has_io {
        w.io = Some(io);
    }
    w
}

pub(super) fn node(
    (profile, parent): (&mut Profile, Option<NodeId>),
    (map, block_size): (&Map<String, Json>, u32),
) {
    let get = |key: &str| map.get(key);
    let name = get("Node Type").and_then(text).unwrap_or_default();
    let strategy = get("Strategy").and_then(Json::as_str);
    let operation = get("Operation").and_then(Json::as_str);
    let mut n = ProfileNode::new(op_of(&name, strategy, operation), name.clone());
    let mut io = Io { block_size: Some(block_size), ..Io::default() };
    let mut has_io = false;
    let mut memory = Memory::default();
    let mut hash = HashStats::default();
    let mut cache = CacheStats::default();
    let mut wal = Wal::default();
    let mut parallel = Parallel::default();
    let mut has_parallel = false;
    let mut conditions: Vec<(usize, Condition)> = Vec::new();
    let mut sort_space: Option<u64> = None;
    let mut sort_type: Option<Storage> = None;
    let mut disk_kb: Option<u64> = None;
    let mut hashagg_batches: Option<u64> = None;
    let mut max_storage_kb: Option<u64> = None;
    for (key, v) in map {
        let k = key.as_str();
        if let Some(at) = CONDITIONS.iter().position(|(c, _)| *c == k) {
            if let Some(t) = condition_text(v) {
                conditions.push((at, Condition::new((CONDITIONS[at].1)(), t)));
            }
            continue;
        }
        if io_key(&mut io, k, v) {
            has_io = true;
            continue;
        }
        match k {
            "Node Type" | "Plans" | "Operation" => {}
            "Strategy" if matches!(n.op, OpKind::Aggregate(_)) => {}
            "Parent Relationship" => n.role = v.as_str().and_then(role_of),
            "Subplan Name" => n.subplan_name = text(v),
            "Parallel Aware" => {
                parallel.aware = v.as_bool().unwrap_or(false);
                has_parallel |= parallel.aware;
            }
            "Async Capable" => n.flags.async_capable = v.as_bool().unwrap_or(false),
            "Join Type" => n.join = v.as_str().and_then(JoinKind::from_words),
            "Relation Name" => {}
            "Schema" | "Alias" => {}
            "Index Name" => {}
            "CTE Name" | "Function Name" | "Table Function Name" => {}
            "Scan Direction" => {
                n.scan_direction = match v.as_str() {
                    Some("Forward") => Some(ScanDirection::Forward),
                    Some("Backward") => Some(ScanDirection::Backward),
                    Some("NoMovement") => Some(ScanDirection::NoMovement),
                    _ => None,
                }
            }
            "Startup Cost" => n.estimates.startup_cost = number(v),
            "Total Cost" => n.estimates.total_cost = number(v),
            "Plan Rows" => n.estimates.rows = number(v),
            "Plan Width" => n.estimates.width = number(v),
            "Actual Startup Time" => n.actuals.startup_ms = number(v),
            "Actual Total Time" => n.actuals.total_ms = number(v),
            "Actual Rows" => n.actuals.rows = number(v),
            "Actual Loops" => n.actuals.loops = number(v),
            "Disabled" => n.flags.disabled = v.as_bool().unwrap_or(false),
            "Output" => {
                n.output = match v {
                    Json::Array(items) => items.iter().filter_map(text).collect(),
                    other => text(other).into_iter().collect(),
                }
            }
            "Rows Removed by Filter" => n.actuals.rows_removed_by_filter = number(v),
            "Rows Removed by Join Filter" => n.actuals.rows_removed_by_join_filter = number(v),
            "Rows Removed by Index Recheck" => n.actuals.rows_removed_by_recheck = number(v),
            "Heap Fetches" => n.actuals.heap_fetches = number(v),
            "Index Searches" => n.actuals.index_searches = number(v),
            "Exact Heap Blocks" => n.actuals.exact_blocks = number(v),
            "Lossy Heap Blocks" => n.actuals.lossy_blocks = number(v),
            "WAL Records" => wal.records = count(v),
            "WAL FPI" => wal.full_page_images = count(v),
            "WAL Bytes" => wal.bytes = count(v),
            "WAL Buffers Full" => wal.buffers_full = count(v),
            "Sort Method" => memory.sort_method = text(v),
            "Sort Space Used" => sort_space = count(v),
            "Sort Space Type" => sort_type = v.as_str().and_then(Storage::from_id),
            "Peak Memory Usage" => memory.peak_bytes = count(v).map(|kb| kb * 1024),
            "Hash Buckets" => hash.buckets = count(v),
            "Original Hash Buckets" => hash.original_buckets = count(v),
            "Hash Batches" => hash.batches = count(v),
            "Original Hash Batches" => hash.original_batches = count(v),
            "HashAgg Batches" => hashagg_batches = count(v),
            "Disk Usage" => disk_kb = count(v),
            "Cache Hits" => cache.hits = count(v),
            "Cache Misses" => cache.misses = count(v),
            "Cache Evictions" => cache.evictions = count(v),
            "Cache Overflows" => cache.overflows = count(v),
            "Storage" => memory.storage = v.as_str().and_then(Storage::from_id),
            "Maximum Storage" => max_storage_kb = count(v),
            "Workers Planned" => {
                parallel.planned = count(v).map(|c| c as u32);
                has_parallel = true;
            }
            "Workers Launched" => {
                parallel.launched = count(v).map(|c| c as u32);
                has_parallel = true;
            }
            "Workers" => {
                if let Json::Array(items) = v {
                    parallel.per_worker = items
                        .iter()
                        .filter_map(Json::as_object)
                        .map(|w| worker(w, block_size))
                        .collect();
                    has_parallel = true;
                }
            }
            other => {
                let mut e = Extra::new(other, extra_value(v));
                e.group = group_of(other).map(str::to_owned);
                n.extra.push(e);
            }
        }
    }
    // A partial aggregate (its finalizing above it); the mode is kept as an extra too (as a
    // non-aggregate's `Strategy`, SetOp's `Hashed`).
    if let Some("Partial") = get("Partial Mode").and_then(Json::as_str) {
        n.flags.partial = true;
    }
    conditions.sort_by_key(|(at, _)| *at);
    n.conditions = conditions.into_iter().map(|(_, c)| c).collect();
    // What it works on.
    let relation = get("Relation Name").and_then(text);
    let alias = get("Alias").and_then(text);
    let schema = get("Schema").and_then(text);
    let index = get("Index Name").and_then(text);
    if let Some(relation) = relation {
        n.object = Some(ObjectRef { kind: ObjectKind::Table, schema, name: relation, alias });
        n.index = index;
    } else if let Some(index) = index {
        n.object = Some(ObjectRef::new(ObjectKind::Index, index));
    } else if let Some(cte) = get("CTE Name").and_then(text) {
        n.object = Some(ObjectRef { alias, ..ObjectRef::new(ObjectKind::Cte, cte) });
    } else if let Some(function) =
        get("Function Name").and_then(text).or_else(|| get("Table Function Name").and_then(text))
    {
        n.object =
            Some(ObjectRef { schema, alias, ..ObjectRef::new(ObjectKind::Function, function) });
    } else if let Some(alias) = alias {
        let kind =
            if n.op == OpKind::SubqueryScan { ObjectKind::Subquery } else { ObjectKind::Other };
        n.object = Some(ObjectRef::new(kind, alias));
    }
    if n.actuals.loops == Some(0.0) {
        n.actuals.never_executed = true;
    }
    if has_io {
        n.io = Some(io);
    }
    if hash != HashStats::default() {
        memory.hash = Some(hash);
    }
    if cache != CacheStats::default() {
        memory.cache = Some(cache);
    }
    if let Some(space) = sort_space {
        memory.sort_space = Some((space * 1024, sort_type.unwrap_or(Storage::Memory)));
    }
    if max_storage_kb.is_some() && memory.peak_bytes.is_none() {
        memory.peak_bytes = max_storage_kb.map(|kb| kb * 1024);
    }
    // What spilled to disk.
    n.spill = if sort_type == Some(Storage::Disk)
        || memory.sort_method.as_deref().is_some_and(|m| m.starts_with("external"))
    {
        Some(Spill {
            kind: SpillKind::Sort,
            disk_bytes: sort_space.map(|kb| kb * 1024),
            batches: None,
        })
    } else if hashagg_batches.is_some_and(|b| b > 1) || disk_kb.is_some_and(|d| d > 0) {
        Some(Spill {
            kind: SpillKind::HashAgg,
            disk_bytes: disk_kb.map(|kb| kb * 1024),
            batches: hashagg_batches,
        })
    } else if hash.batches.is_some_and(|b| b > 1) {
        Some(Spill { kind: SpillKind::Hash, disk_bytes: None, batches: hash.batches })
    } else if memory.storage == Some(Storage::Disk) {
        let kind = match n.op {
            OpKind::WindowAgg => SpillKind::Window,
            OpKind::CteScan | OpKind::Compound => SpillKind::Cte,
            _ => SpillKind::Material,
        };
        Some(Spill { kind, disk_bytes: max_storage_kb.map(|kb| kb * 1024), batches: None })
    } else {
        None
    };
    if hashagg_batches.is_some() && !matches!(n.spill, Some(Spill { kind: SpillKind::HashAgg, .. }))
    {
        n.extra.push(Extra::new(
            "HashAgg Batches",
            ExtraValue::Int(hashagg_batches.unwrap_or(0) as i64),
        ));
    }
    if disk_kb.is_some() && n.spill.is_none() {
        n.extra.push(Extra::new(
            "Disk Usage",
            ExtraValue::Quantity(Quantity::new(disk_kb.unwrap_or(0) as f64 * 1024.0, Unit::Bytes)),
        ));
    }
    if memory != Memory::default() {
        n.memory = Some(memory);
    }
    if wal != Wal::default() {
        n.wal = Some(wal);
    }
    if has_parallel {
        n.parallel = Some(parallel);
    }
    let id = profile.push(parent, n);
    if let Some(Json::Array(children)) = get("Plans") {
        for child in children.iter().filter_map(Json::as_object) {
            node((profile, Some(id)), (child, block_size));
        }
    }
}

/// Before 18, a disabled step shows only as its cost jumping past `disable_cost`.
pub(super) fn mark_disabled(profile: &mut Profile) {
    for i in 0..profile.nodes.len() {
        let n = &profile.nodes[i];
        if n.flags.disabled {
            continue;
        }
        let own = n.estimates.total_cost.unwrap_or(0.0);
        let children_below = n
            .children
            .iter()
            .all(|c| profile.nodes[c.index()].estimates.total_cost.unwrap_or(0.0) < DISABLE_COST);
        if own >= DISABLE_COST && children_below {
            profile.nodes[i].flags.disabled = true;
        }
    }
}

pub(super) fn add(a: Option<f64>, b: Option<f64>) -> Option<f64> {
    match (a, b) {
        (None, None) => None,
        (a, b) => Some(a.unwrap_or(0.0) + b.unwrap_or(0.0)),
    }
}
