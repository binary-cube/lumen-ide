//! PostgreSQL's profiles, pure (tested without a server): what `EXPLAIN` is asked on each
//! version ([`options`], 9.2 to 18), what a version's profiles can hold ([`caps`]), and its
//! JSON answer read into the normalized [`Profile`] ([`parse`]). Every key the model knows
//! has its place ([`KEYS`]); any other one — of a node, a worker, the statement, a newer
//! version — becomes an [`Extra`] with its type, grouped by what it belongs to: nothing is
//! dropped.
//!
//! | What | Since | Used |
//! |---|---|---|
//! | `FORMAT JSON`, `ANALYZE`, `VERBOSE`, `COSTS`, `BUFFERS` | 9.0 | always (`BUFFERS` only with `ANALYZE` before 13) |
//! | `TIMING`, `Rows Removed by Filter`, `Heap Fetches`, `I/O Read/Write Time` | 9.2 | `TIMING OFF` when asked |
//! | `Planning Time` / `Execution Time` (before: `Total runtime`) | 9.4 | both read |
//! | `Workers Planned` / `Launched`, `Gather`, `Parallel Aware` | 9.6 | |
//! | `SUMMARY` | 10 | on an estimated plan (its planning measured) |
//! | `JIT` | 11 | |
//! | `SETTINGS` | 12 | yes |
//! | `WAL`, planning `BUFFERS`, `Incremental Sort`, `HashAgg` on disk | 13 | `WAL` for writes |
//! | `Query Identifier` (`VERBOSE`, `compute_query_id`), `Memoize` | 14 | |
//! | `Temp I/O` times | 15 | |
//! | `MEMORY`, `SERIALIZE`, `Shared/Local I/O … Time` | 17 | `MEMORY` yes; `SERIALIZE TEXT` when asked |
//! | `BUFFERS` by default with `ANALYZE`, `Index Searches`, `Disabled`, fractional rows, `Material` / `WindowAgg` / CTE storage | 18 | `BUFFERS OFF` when not asked |

mod nodes;
use database::DbError;
use database::capabilities::ProfileCaps;
use database::profile::{
    AggStrategy, CacheStats, ChildRole, CondKind, Condition, Engine, Extra, ExtraValue, HashStats,
    Io, Jit, JoinKind, Memory, NodeId, ObjectKind, ObjectRef, OpKind, Parallel, PlanningMemory,
    Profile, ProfileDepth, ProfileNode, ProfileOptions, Quantity, ScanDirection, Serialize,
    Setting, Spill, SpillKind, Storage, TriggerTime, Unit, Wal, WorkerStats, WriteKind,
};
use nodes::*;
use serde_json::{Map, Value as Json};

/// The savepoint a profile run inside the user's transaction is undone to.
pub const SAVEPOINT: &str = "console_profile";

/// PostgreSQL's page size when the server didn't say (`SHOW block_size`).
pub const BLOCK_SIZE: u32 = 8192;

/// What a version's profiles can hold.
pub const fn caps(version: u32) -> ProfileCaps {
    ProfileCaps {
        estimated: true,
        actual: true,
        node_timing: true,
        buffers: true,
        io_timing: true,
        wal: version >= 130_000,
        memory: true,
        spill: true,
        parallel: version >= 90_600,
        settings: version >= 120_000,
        verbose_output: true,
        jit: version >= 110_000,
        triggers: true,
        engine_counters: false,
        node_actuals_by_scan: false,
        // By the server's `Query Identifier` (14+), when `pg_stat_statements` is installed.
        statement_history: version >= 140_000,
        table_stats: true,
        undo_writes: true,
    }
}

/// The `EXPLAIN (…) ` a profile of `options` sends on `version` (`writes`: the statement
/// writes — its WAL asked for).
pub fn options(version: u32, options: &ProfileOptions, writes: bool) -> String {
    let runs = options.depth.runs();
    let mut list: Vec<&str> = Vec::new();
    if runs {
        list.push("ANALYZE");
        if options.depth == (ProfileDepth::Actual { timing: false }) {
            list.push("TIMING OFF");
        }
    }
    if options.buffers && (runs || version >= 130_000) {
        list.push("BUFFERS");
    } else if runs && version >= 180_000 {
        // On by default with ANALYZE from 18: off as asked.
        list.push("BUFFERS OFF");
    }
    if options.verbose {
        list.push("VERBOSE");
    }
    if options.settings && version >= 120_000 {
        list.push("SETTINGS");
    }
    if options.wal && runs && writes && version >= 130_000 {
        list.push("WAL");
    }
    if !runs && version >= 100_000 {
        list.push("SUMMARY");
    }
    if version >= 170_000 {
        list.push("MEMORY");
    }
    if options.serialize && runs && version >= 170_000 {
        list.push("SERIALIZE TEXT");
    }
    list.push("FORMAT JSON");
    format!("EXPLAIN ({}) ", list.join(", "))
}

/// The keys of a node the model has a place for (any other one is kept as an extra).
pub const KEYS: &[&str] = &[
    "Node Type",
    "Plans",
    "Parent Relationship",
    "Subplan Name",
    "Parallel Aware",
    "Async Capable",
    "Join Type",
    "Strategy",
    "Operation",
    "Relation Name",
    "Schema",
    "Alias",
    "Index Name",
    "CTE Name",
    "Function Name",
    "Table Function Name",
    "Scan Direction",
    "Startup Cost",
    "Total Cost",
    "Plan Rows",
    "Plan Width",
    "Actual Startup Time",
    "Actual Total Time",
    "Actual Rows",
    "Actual Loops",
    "Disabled",
    "Output",
    "Index Cond",
    "Recheck Cond",
    "Hash Cond",
    "Merge Cond",
    "Join Filter",
    "Filter",
    "One-Time Filter",
    "Sort Key",
    "Group Key",
    "Presorted Key",
    "Cache Key",
    "Order By",
    "TID Cond",
    "Run Condition",
    "Rows Removed by Filter",
    "Rows Removed by Join Filter",
    "Rows Removed by Index Recheck",
    "Heap Fetches",
    "Index Searches",
    "Exact Heap Blocks",
    "Lossy Heap Blocks",
    "Shared Hit Blocks",
    "Shared Read Blocks",
    "Shared Dirtied Blocks",
    "Shared Written Blocks",
    "Local Hit Blocks",
    "Local Read Blocks",
    "Local Dirtied Blocks",
    "Local Written Blocks",
    "Temp Read Blocks",
    "Temp Written Blocks",
    "I/O Read Time",
    "I/O Write Time",
    "Shared I/O Read Time",
    "Shared I/O Write Time",
    "Local I/O Read Time",
    "Local I/O Write Time",
    "Temp I/O Read Time",
    "Temp I/O Write Time",
    "WAL Records",
    "WAL FPI",
    "WAL Bytes",
    "WAL Buffers Full",
    "Sort Method",
    "Sort Space Used",
    "Sort Space Type",
    "Peak Memory Usage",
    "Hash Buckets",
    "Original Hash Buckets",
    "Hash Batches",
    "Original Hash Batches",
    "HashAgg Batches",
    "Disk Usage",
    "Cache Hits",
    "Cache Misses",
    "Cache Evictions",
    "Cache Overflows",
    "Storage",
    "Maximum Storage",
    "Workers Planned",
    "Workers Launched",
    "Workers",
];

/// The keys of the statement the model has a place for.
pub const STATEMENT_KEYS: &[&str] = &[
    "Plan",
    "Planning Time",
    "Execution Time",
    "Total Runtime",
    "Planning",
    "Triggers",
    "JIT",
    "Settings",
    "Query Identifier",
    "Serialization",
];

/// A condition's kind, made when found.
type MakeKind = fn() -> CondKind;

/// The conditions, in the order a plan shows them.
const CONDITIONS: &[(&str, MakeKind)] = &[
    ("Index Cond", || CondKind::IndexCond),
    ("Recheck Cond", || CondKind::Recheck),
    ("Hash Cond", || CondKind::HashCond),
    ("Merge Cond", || CondKind::MergeCond),
    ("Join Filter", || CondKind::JoinFilter),
    ("Filter", || CondKind::Filter),
    ("One-Time Filter", || CondKind::OneTimeFilter),
    ("Sort Key", || CondKind::SortKey),
    ("Group Key", || CondKind::GroupKey),
    ("Presorted Key", || CondKind::Presorted),
    ("Cache Key", || CondKind::CacheKey),
    ("Order By", || CondKind::Other("Order By".to_owned())),
    ("TID Cond", || CondKind::Other("TID Cond".to_owned())),
    ("Run Condition", || CondKind::Other("Run Condition".to_owned())),
];

/// PostgreSQL's cost of a disabled step before 18 (`disable_cost`).
const DISABLE_COST: f64 = 1.0e10;

fn invalid(why: impl std::fmt::Display) -> DbError {
    DbError::Query(format!("a plan that can't be read: {why}"))
}

/// `EXPLAIN (FORMAT JSON)`'s answer (`[{"Plan": {…}, "Planning Time": …}, …]`) as a profile
/// (its blocks of `block_size` bytes). Several items (a rule's statements): several roots,
/// their times added up.
pub fn parse(json: &str, block_size: u32) -> Result<Profile, DbError> {
    let root: Json = serde_json::from_str(json).map_err(invalid)?;
    let items = match &root {
        Json::Array(items) => items.as_slice(),
        other => std::slice::from_ref(other),
    };
    let mut profile = Profile::new(Engine::default(), ProfileDepth::Estimated);
    let mut any = false;
    for item in items {
        let Some(object) = item.as_object() else { continue };
        let Some(plan) = object.get("Plan").and_then(Json::as_object) else { continue };
        any = true;
        node((&mut profile, None), (plan, block_size));
        statement(&mut profile, object, block_size);
    }
    if !any {
        return Err(invalid("no `Plan` in it"));
    }
    mark_disabled(&mut profile);
    profile.sum_io();
    profile.mark_size();
    if profile.nodes.iter().any(ProfileNode::ran) {
        let timing = profile.nodes.iter().any(|n| n.actuals.total_ms.is_some());
        profile.depth = ProfileDepth::Actual { timing };
    }
    Ok(profile)
}

fn text(v: &Json) -> Option<String> {
    v.as_str().map(str::to_owned)
}

fn number(v: &Json) -> Option<f64> {
    v.as_f64()
}

fn count(v: &Json) -> Option<u64> {
    v.as_u64().or_else(|| v.as_f64().filter(|f| *f >= 0.0).map(|f| f.round() as u64))
}

/// A JSON value the model doesn't know, as an extra's value (objects as groups).
pub fn extra_value(v: &Json) -> ExtraValue {
    match v {
        Json::Null => ExtraValue::Text(String::new()),
        Json::Bool(b) => ExtraValue::Bool(*b),
        Json::Number(n) => match n.as_i64() {
            Some(i) => ExtraValue::Int(i),
            None => ExtraValue::Float(n.as_f64().unwrap_or_default()),
        },
        Json::String(s) => ExtraValue::Text(s.clone()),
        Json::Array(items) => ExtraValue::List(items.iter().map(extra_value).collect()),
        Json::Object(map) => ExtraValue::Group(extras(map, None)),
    }
}

fn extras(map: &Map<String, Json>, group: Option<&str>) -> Vec<Extra> {
    map.iter()
        .map(|(k, v)| {
            let mut e = Extra::new(k.clone(), extra_value(v));
            e.group = group.map(str::to_owned);
            e
        })
        .collect()
}

fn statement(profile: &mut Profile, map: &Map<String, Json>, block_size: u32) {
    let s = &mut profile.statement;
    for (key, v) in map {
        match key.as_str() {
            "Plan" => {}
            "Planning Time" => s.planning_ms = add(s.planning_ms, number(v)),
            "Execution Time" | "Total Runtime" => s.execution_ms = add(s.execution_ms, number(v)),
            "Planning" => {
                let Some(planning) = v.as_object() else { continue };
                let mut io = Io { block_size: Some(block_size), ..Io::default() };
                let mut has_io = false;
                let mut memory = PlanningMemory::default();
                for (k, x) in planning {
                    match k.as_str() {
                        k if io_key(&mut io, k, x) => has_io = true,
                        "Memory Used" => memory.used_bytes = count(x).map(|kb| kb * 1024),
                        "Memory Allocated" => memory.allocated_bytes = count(x).map(|kb| kb * 1024),
                        other => {
                            s.extra.push(Extra::new(other, extra_value(x)).in_group("Planning"))
                        }
                    }
                }
                if has_io {
                    s.planning_io = Some(io);
                }
                if memory != PlanningMemory::default() {
                    s.planning_memory = Some(memory);
                }
            }
            "Triggers" => {
                let Json::Array(items) = v else { continue };
                for t in items.iter().filter_map(Json::as_object) {
                    let mut time = TriggerTime::default();
                    for (k, x) in t {
                        match k.as_str() {
                            "Trigger Name" => time.name = text(x).unwrap_or_default(),
                            "Relation" => time.relation = text(x),
                            "Time" => time.ms = number(x),
                            "Calls" => time.calls = count(x),
                            other => {
                                s.extra.push(Extra::new(other, extra_value(x)).in_group("Triggers"))
                            }
                        }
                    }
                    s.triggers.push(time);
                }
            }
            "JIT" => {
                let Some(jit) = v.as_object() else { continue };
                let mut j = Jit::default();
                let inlining = jit
                    .get("Options")
                    .and_then(|o| o.get("Inlining"))
                    .and_then(Json::as_bool)
                    .unwrap_or(true);
                for (k, x) in jit {
                    match k.as_str() {
                        "Functions" => j.functions = count(x),
                        "Timing" => {
                            let Some(timing) = x.as_object() else { continue };
                            for (t, y) in timing {
                                match t.as_str() {
                                    "Generation" => match y {
                                        Json::Object(g) => {
                                            j.generation_ms = g.get("Total").and_then(number);
                                            j.deform_ms = g.get("Deform").and_then(number);
                                        }
                                        other => j.generation_ms = number(other),
                                    },
                                    "Inlining" => j.inlining_ms = number(y).filter(|_| inlining),
                                    "Optimization" => j.optimization_ms = number(y),
                                    "Emission" => j.emission_ms = number(y),
                                    "Total" => j.total_ms = number(y),
                                    other => s
                                        .extra
                                        .push(Extra::new(other, extra_value(y)).in_group("JIT")),
                                }
                            }
                        }
                        other => s.extra.push(Extra::new(other, extra_value(x)).in_group("JIT")),
                    }
                }
                s.jit = Some(j);
            }
            "Settings" => {
                if let Some(settings) = v.as_object() {
                    for (name, value) in settings {
                        let value = match value {
                            Json::String(t) => t.clone(),
                            other => other.to_string(),
                        };
                        s.settings.push(Setting { name: name.clone(), value });
                    }
                }
            }
            "Query Identifier" => s.query_id = v.as_i64(),
            "Serialization" => {
                let Some(ser) = v.as_object() else { continue };
                let mut x = Serialize::default();
                for (k, y) in ser {
                    match k.as_str() {
                        "Time" => x.ms = number(y),
                        "Output Volume" => x.bytes = count(y).map(|kb| kb * 1024),
                        "Format" => x.format = text(y),
                        other => s
                            .extra
                            .push(Extra::new(other, extra_value(y)).in_group("Serialization")),
                    }
                }
                s.serialize = Some(x);
            }
            other => {
                let mut e = Extra::new(other, extra_value(v));
                e.group = group_of(other).map(str::to_owned);
                s.extra.push(e);
            }
        }
    }
}

#[cfg(test)]
#[path = "../tests/unit/profile.rs"]
mod tests;
