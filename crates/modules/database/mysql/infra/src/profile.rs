//! MySQL's and MariaDB's profiles, pure (tested without a server): what a version's
//! profiles can hold ([`caps`]), the plan read into the normalized [`Profile`] from either
//! of their answers, and the session's counters around a run ([`counters`]).
//!
//! | Engine | Plan | As it ran |
//! |---|---|---|
//! | MySQL 5.7 | `EXPLAIN FORMAT=JSON` | — |
//! | MySQL 8.0.18+ | `EXPLAIN FORMAT=JSON` | `EXPLAIN ANALYZE` (a tree of text: [`parse_tree`]) |
//! | MariaDB 10.1+ | `EXPLAIN FORMAT=JSON` | `ANALYZE FORMAT=JSON` (the plan with its `r_*` figures) |
//!
//! [`parse_json`] reads both engines' JSON: a table's `access_type` is its kind (`ALL` a
//! scan, `index` a full index scan, `range` / `ref` / `eq_ref` / `const` an index's
//! lookups, covering with `using_index`), `key` its index, `rows_examined_per_scan` (MySQL)
//! or `rows` (MariaDB) its estimate, `attached_condition` its filter, `cost_info` its costs;
//! `nested_loop` a join, `ordering_operation` / `filesort` a sort, `grouping_operation` an
//! aggregate, `duplicates_removal` a distinct, `windowing` a window, `union_result` a
//! union, `temporary_table` a materialization, and every kind of subquery a sub-plan.
//! MariaDB's `r_loops`, `r_rows`, `r_filtered`, `r_table_time_ms` + `r_other_time_ms` (the
//! time of all loops) are what it really did. Any key not known becomes an [`Extra`] of its
//! node (`used_columns`, `possible_keys`, `r_engine_stats`…, a newer version's): nothing is
//! dropped. MySQL's single-table writes have no tree as they ran (`<not executable by
//! iterator executor>`): their profile is the plan with the statement's own time and
//! counters.

mod json;
pub(crate) use json::*;
mod tree;
use database::DbError;
use database::capabilities::ProfileCaps;
use database::mysql::ServerVersion;
use database::profile::{
    AggStrategy, ChildRole, CondKind, Condition, EngineCounters, Extra, ExtraValue, JoinKind,
    NodeId, ObjectKind, ObjectRef, OpKind, Profile, ProfileDepth, ProfileNode, Quantity,
    ScanDirection, Unit, WriteKind,
};
use serde_json::{Map, Value as Json};
pub(crate) use tree::*;

/// The savepoint a profile run inside the user's transaction is undone to.
pub const SAVEPOINT: &str = "console_profile";

/// What MySQL's `EXPLAIN ANALYZE` says of a statement it can't run as a tree (a
/// single-table write before 8.0.?).
pub const NOT_A_TREE: &str = "<not executable by iterator executor>";

/// Whether `version` can show a plan as it ran: MySQL 8.0.18's `EXPLAIN ANALYZE`, MariaDB
/// 10.1's `ANALYZE FORMAT=JSON`.
pub const fn runs(version: ServerVersion) -> bool {
    if version.mariadb { version.number >= 100100 } else { version.number >= 80018 }
}

/// What a version's profiles can hold.
pub const fn caps(version: ServerVersion) -> ProfileCaps {
    let actual = runs(version);
    ProfileCaps {
        estimated: true,
        actual,
        node_timing: actual,
        engine_counters: actual,
        table_stats: true,
        undo_writes: actual,
        ..ProfileCaps::NONE
    }
}

/// The session's counters read before and after a run (`SHOW SESSION STATUS`): the
/// handler's reads, the scans and joins without an index, sorts' passes, temporary tables.
pub const COUNTERS: &[&str] = &[
    "Created_tmp_disk_tables",
    "Created_tmp_tables",
    "Handler_read_first",
    "Handler_read_key",
    "Handler_read_last",
    "Handler_read_next",
    "Handler_read_prev",
    "Handler_read_rnd",
    "Handler_read_rnd_next",
    "Select_full_join",
    "Select_full_range_join",
    "Select_range",
    "Select_range_check",
    "Select_scan",
    "Sort_merge_passes",
    "Sort_range",
    "Sort_rows",
    "Sort_scan",
];

/// The query reading [`COUNTERS`].
pub fn status_sql() -> String {
    let names: Vec<String> = COUNTERS.iter().map(|c| format!("'{c}'")).collect();
    format!("SHOW SESSION STATUS WHERE Variable_name IN ({})", names.join(", "))
}

/// The counters' rows (`name`, `value`) as numbers.
pub fn status_values(rows: &[Vec<Option<String>>]) -> Vec<(String, u64)> {
    rows.iter()
        .filter_map(|r| {
            let name = r.first().cloned().flatten()?;
            let value = r.get(1).cloned().flatten()?.trim().parse().ok()?;
            Some((name, value))
        })
        .collect()
}

/// What the run added to each counter: the engine's counters the model knows, every one
/// as an extra (`Session status`).
pub fn counters(before: &[(String, u64)], after: &[(String, u64)]) -> (EngineCounters, Vec<Extra>) {
    let delta = |name: &str| -> Option<u64> {
        let a = after.iter().find(|(n, _)| n.eq_ignore_ascii_case(name))?.1;
        let b = before.iter().find(|(n, _)| n.eq_ignore_ascii_case(name)).map_or(0, |(_, v)| *v);
        Some(a.saturating_sub(b))
    };
    let reads: Option<u64> = [
        "Handler_read_first",
        "Handler_read_key",
        "Handler_read_last",
        "Handler_read_next",
        "Handler_read_prev",
        "Handler_read_rnd",
        "Handler_read_rnd_next",
    ]
    .iter()
    .filter_map(|n| delta(n))
    .reduce(|a, b| a + b);
    let counters = EngineCounters {
        // The rows the storage engine handed over, every read counted.
        rows_examined: reads,
        select_scan: delta("Select_scan"),
        sort_merge_passes: delta("Sort_merge_passes"),
        tmp_disk_tables: delta("Created_tmp_disk_tables"),
        ..EngineCounters::default()
    };
    let extras = COUNTERS
        .iter()
        .filter_map(|n| {
            let value = delta(n)?;
            let quantity = Quantity::new(value as f64, Unit::Count);
            Some(Extra::new(*n, ExtraValue::Quantity(quantity)).in_group("Session status"))
        })
        .collect();
    (counters, extras)
}

/// `performance_schema`'s record of the session's last statement starting with `prefix`
/// (the profiled one; the user may not read it — then nothing is known): rows examined and
/// sent, whether no index (or no good one) was used, the time its locks took, its
/// temporary tables on disk, its sorts' passes, its full scans.
pub fn history_sql(prefix: &str) -> String {
    format!(
        "SELECT ROWS_EXAMINED, ROWS_SENT, NO_INDEX_USED, NO_GOOD_INDEX_USED, LOCK_TIME, \
         CREATED_TMP_DISK_TABLES, SORT_MERGE_PASSES, SELECT_SCAN \
         FROM performance_schema.events_statements_history \
         WHERE THREAD_ID = (SELECT THREAD_ID FROM performance_schema.threads \
         WHERE PROCESSLIST_ID = CONNECTION_ID()) AND SQL_TEXT LIKE '{prefix}%' \
         ORDER BY EVENT_ID DESC LIMIT 1"
    )
}

/// That record read: the rows it examined (the engine's own count, better than the
/// handler's reads), the rest as extras (`performance_schema`).
pub fn history_row(row: &[Option<String>]) -> (Option<u64>, Vec<Extra>) {
    let number =
        |i: usize| row.get(i).cloned().flatten().and_then(|t| t.trim().parse::<u64>().ok());
    let group = "performance_schema";
    let mut extras = Vec::new();
    let count = |key: &str, value: Option<u64>, unit: Unit| {
        value.map(|v| {
            Extra::new(key, ExtraValue::Quantity(Quantity::new(v as f64, unit))).in_group(group)
        })
    };
    extras.extend(count("ROWS_EXAMINED", number(0), Unit::Rows));
    extras.extend(count("ROWS_SENT", number(1), Unit::Rows));
    for (i, key) in [(2, "NO_INDEX_USED"), (3, "NO_GOOD_INDEX_USED")] {
        if let Some(flag) = number(i) {
            extras.push(Extra::new(key, ExtraValue::Bool(flag != 0)).in_group(group));
        }
    }
    // Picoseconds.
    if let Some(lock) = number(4) {
        let ms = lock as f64 / 1e9;
        extras.push(
            Extra::new("LOCK_TIME", ExtraValue::Quantity(Quantity::new(ms, Unit::Millis)))
                .in_group(group),
        );
    }
    extras.extend(count("CREATED_TMP_DISK_TABLES", number(5), Unit::Count));
    extras.extend(count("SORT_MERGE_PASSES", number(6), Unit::Count));
    extras.extend(count("SELECT_SCAN", number(7), Unit::Count));
    (number(0), extras)
}

fn invalid(why: impl std::fmt::Display) -> DbError {
    DbError::Query(format!("the server's plan can't be read: {why}"))
}

/// A number MySQL writes as a number or as text (`"10.00"`, `"476K"` stays text).
fn number(v: &Json) -> Option<f64> {
    match v {
        Json::Number(n) => n.as_f64(),
        Json::String(s) => s.trim().parse().ok(),
        Json::Bool(b) => Some(f64::from(u8::from(*b))),
        _ => None,
    }
}

fn truthy(v: &Json) -> bool {
    match v {
        Json::Bool(b) => *b,
        Json::Number(n) => n.as_f64().is_some_and(|n| n != 0.0),
        Json::String(s) => !s.is_empty() && s != "0" && !s.eq_ignore_ascii_case("false"),
        _ => false,
    }
}

/// An unknown value as an extra's (an object a group, a list a list: nothing thrown
/// away).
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
        Json::Object(map) => ExtraValue::Group(
            map.iter().map(|(k, v)| Extra::new(k.clone(), extra_value(v))).collect(),
        ),
    }
}

/// The kinds of subqueries a block or a table lists, each a sub-plan.
const SUBQUERIES: &[&str] = &[
    "attached_subqueries",
    "optimized_away_subqueries",
    "having_subqueries",
    "select_list_subqueries",
    "order_by_subqueries",
    "group_by_subqueries",
    "subqueries",
];

/// The operations that wrap what they work on (the same shape as a block's body inside).
fn operation(key: &str) -> Option<(OpKind, &'static str)> {
    Some(match key {
        "ordering_operation" => (OpKind::Sort, "Ordering"),
        "grouping_operation" => (OpKind::Aggregate(AggStrategy::Sorted), "Grouping"),
        "duplicates_removal" => (OpKind::Unique, "Duplicates removal"),
        "windowing" => (OpKind::WindowAgg, "Windowing"),
        "filesort" => (OpKind::Sort, "Filesort"),
        "temporary_table" => (OpKind::Materialize, "Temporary table"),
        "read_sorted_file" => (OpKind::Sort, "Read sorted file"),
        "union_result" => (OpKind::Append, "Union"),
        "block-nl-join" => (OpKind::NestedLoop, "Block nested loop"),
        _ => return None,
    })
}

/// Why `statement` (read as `kind`) isn't profiled as it runs on MySQL: what can't be
/// undone (a schema change commits by itself, a transaction's own statements).
pub fn refused(kind: database::sql::StatementKind, statement: &str) -> Option<String> {
    use database::sql::StatementKind as K;
    if let Some(words) = database::profile::actual_refused(statement, database::sql::Flavor::MySql)
    {
        return Some(words);
    }
    match kind {
        K::Ddl(_) => Some("a change of the schema (it commits by itself)".to_owned()),
        K::Transaction(_) => Some("a transaction's statement".to_owned()),
        K::Session => Some("a session's statement".to_owned()),
        _ => None,
    }
}

#[cfg(test)]
#[path = "../tests/unit/profile.rs"]
mod tests;
