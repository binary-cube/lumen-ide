//! A profile written out: as text, the way `EXPLAIN` writes a plan ([`to_text`]: what
//! "Copy" gives, the drivers' golden files), and as our own versioned JSON ([`to_json`]:
//! written by hand — the domain has no serde —, its fields in a stable order, the same names
//! the drivers' protocol uses for `profile`).

mod json;
pub use json::*;
use std::fmt::Write as _;

use crate::profile::extra::{Extra, ExtraValue};
use crate::profile::node::{
    Actuals, CacheStats, ChildRole, Condition, Estimates, HashStats, Io, Memory, NodeId,
    ObjectKind, Parallel, ProfileNode, Wal, WorkerStats,
};
use crate::profile::statement::{EngineCounters, Jit, StatementProfile, StatementStats};
use crate::profile::{Profile, ProfileDepth};

/// A number as the exports write it: whole numbers without decimals, others with at most
/// three (`0.04`, `12.345`), never `NaN`.
pub fn number(value: f64) -> String {
    if !value.is_finite() {
        return "0".to_owned();
    }
    if value.fract() == 0.0 && value.abs() < 1e15 {
        return format!("{}", value as i64);
    }
    let text = format!("{value:.3}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    if text == "-0" { "0".to_owned() } else { text.to_owned() }
}

/// Fixed decimals, as `EXPLAIN` writes costs and times.
fn fixed(value: f64, decimals: usize) -> String {
    format!("{value:.decimals$}")
}

// ─── Text ───

/// `profile` as text: a header line, its tree as `EXPLAIN` writes one (each node's words,
/// object, estimates and what it did, then its conditions, I/O, memory, workers and extras
/// under it), then the statement's figures and the notes.
pub fn to_text(profile: &Profile) -> String {
    let mut out = String::new();
    let depth = match profile.depth {
        ProfileDepth::Estimated => "estimated",
        ProfileDepth::Actual { timing: true } => "actual",
        ProfileDepth::Actual { timing: false } => "actual, no timing",
    };
    let mut engine = profile.engine.name.clone();
    if let Some(version) = &profile.engine.version {
        engine.push(' ');
        engine.push_str(version);
    }
    let engine = engine.trim();
    if engine.is_empty() {
        let _ = writeln!(out, "-- {depth} · format {}", profile.format);
    } else {
        let _ = writeln!(out, "-- {engine} · {depth} · format {}", profile.format);
    }
    for (id, level) in profile.walk() {
        node_text(&mut out, (profile, id), level);
    }
    statement_text(&mut out, &profile.statement);
    for note in &profile.notes {
        match note.argument() {
            Some(n) => {
                let _ = writeln!(out, "Note: {} ({n})", note.id());
            }
            None => {
                let _ = writeln!(out, "Note: {}", note.id());
            }
        }
    }
    out
}

/// A node's head line's text: its words, `using index`, `on object` (what its words don't
/// say already).
pub fn head(node: &ProfileNode) -> String {
    let mut text = node.name.clone();
    if let Some(join) = node.join
        && join != crate::profile::node::JoinKind::Inner
        && !text.contains(join.words())
    {
        text = format!("{} {text}", join.words());
    }
    let table = node.object.as_ref().filter(|o| o.kind != ObjectKind::Index);
    if let Some(index) = &node.index
        && !has_word(&text, index)
    {
        text.push_str(&format!(" using {index}"));
    }
    if let Some(object) = table {
        let label = object.label();
        if !has_word(&text, &object.name) {
            text.push_str(&format!(" on {label}"));
        }
    } else if let Some(object) = &node.object
        && node.index.is_none()
        && !has_word(&text, &object.name)
    {
        text.push_str(&format!(" on {}", object.label()));
    }
    text
}

/// `word` is one of `text`'s words (not a part of one: `accounts` isn't in `accounts_pkey`).
pub fn has_word(text: &str, word: &str) -> bool {
    !word.is_empty()
        && text
            .split(|c: char| !(c.is_alphanumeric() || c == '_' || c == '.' || c == '$'))
            .any(|w| w == word || w.rsplit('.').next() == Some(word))
}

fn node_text(out: &mut String, (profile, id): (&Profile, NodeId), level: usize) {
    let node = profile.node(id);
    let pad = if level == 0 { String::new() } else { " ".repeat(level * 6 - 4) };
    let inner = if level == 0 { "  ".to_owned() } else { " ".repeat(level * 6 + 2) };
    if let Some(name) = &node.subplan_name {
        let _ = writeln!(
            out,
            "{}{name}",
            if level == 0 { String::new() } else { " ".repeat(level * 6 - 4) }
        );
    }
    let arrow = if level == 0 { "" } else { "->  " };
    let mut line = format!("{pad}{arrow}{}", head(node));
    line.push_str(&estimates_text(&node.estimates));
    let a = &node.actuals;
    line.push_str(&actuals_text(a));
    let _ = writeln!(out, "{line}");
    let mut sub = |text: String| {
        let _ = writeln!(out, "{inner}{text}");
    };
    // Outer and inner say nothing the tree doesn't.
    if let Some(role) = node.role.filter(|r| !matches!(r, ChildRole::Outer | ChildRole::Inner)) {
        sub(format!("Role: {}", role.id()));
    }
    if !node.output.is_empty() {
        sub(format!("Output: {}", node.output.join(", ")));
    }
    for Condition { kind, text } in &node.conditions {
        let label = kind.label();
        if label.is_empty() { sub(text.clone()) } else { sub(format!("{label}: {text}")) }
    }
    node_details(&mut sub, node);
    for extra in &node.extra {
        extra_text(&mut sub, extra);
    }
}

/// A step's estimates on its line (`  (cost=… rows=… width=…)`); none: nothing.
fn estimates_text(e: &Estimates) -> String {
    let mut parts = Vec::new();
    match (e.startup_cost, e.total_cost) {
        (Some(a), Some(b)) => parts.push(format!("cost={}..{}", fixed(a, 2), fixed(b, 2))),
        (None, Some(b)) => parts.push(format!("cost={}", fixed(b, 2))),
        _ => {}
    }
    if let Some(rows) = e.rows {
        parts.push(format!("rows={}", number(rows)));
    }
    if let Some(width) = e.width {
        parts.push(format!("width={}", number(width)));
    }
    if parts.is_empty() { String::new() } else { format!("  ({})", parts.join(" ")) }
}

/// What a step did on its line (` (actual time=… rows=… loops=…)`, ` (never executed)`);
/// nothing known: nothing.
fn actuals_text(a: &Actuals) -> String {
    if a.never_executed {
        return " (never executed)".to_owned();
    }
    if a.rows.is_none() && a.total_ms.is_none() && a.loops.is_none() {
        return String::new();
    }
    let mut parts = Vec::new();
    match (a.startup_ms, a.total_ms) {
        (Some(s), Some(t)) => parts.push(format!("time={}..{}", fixed(s, 3), fixed(t, 3))),
        (None, Some(t)) => parts.push(format!("time={}", fixed(t, 3))),
        _ => {}
    }
    if let Some(rows) = a.rows {
        parts.push(format!("rows={}", number(rows)));
    }
    if let Some(loops) = a.loops {
        parts.push(format!("loops={}", number(loops)));
    }
    format!(" (actual {})", parts.join(" "))
}

/// A step's details under its line: the rows its filters removed, its workers, its memory,
/// what spilled, its I/O, its WAL, its flags.
fn node_details(sub: &mut dyn FnMut(String), node: &ProfileNode) {
    let a = &node.actuals;
    let removed = [
        ("Rows Removed by Filter", a.rows_removed_by_filter),
        ("Rows Removed by Join Filter", a.rows_removed_by_join_filter),
        ("Rows Removed by Index Recheck", a.rows_removed_by_recheck),
        ("Heap Fetches", a.heap_fetches),
        ("Index Searches", a.index_searches),
        ("Exact Heap Blocks", a.exact_blocks),
        ("Lossy Heap Blocks", a.lossy_blocks),
    ];
    for (label, value) in removed {
        if let Some(v) = value {
            sub(format!("{label}: {}", number(v)));
        }
    }
    if let Some(p) = &node.parallel {
        parallel_text(sub, p);
    }
    if let Some(m) = &node.memory {
        memory_text(sub, m);
    }
    if let Some(s) = &node.spill {
        let mut parts = vec![s.kind.id().to_owned()];
        if let Some(b) = s.disk_bytes {
            parts.push(format!("disk={b} bytes"));
        }
        if let Some(b) = s.batches {
            parts.push(format!("batches={b}"));
        }
        sub(format!("Spill: {}", parts.join(" ")));
    }
    if let Some(io) = &node.io {
        io_text(sub, "", io);
    }
    if let Some(w) = &node.wal {
        sub(format!("WAL: {}", wal_text(w)));
    }
    let f = node.flags;
    if f.disabled {
        sub("Disabled: true".to_owned());
    }
    if f.async_capable {
        sub("Async Capable: true".to_owned());
    }
    if f.partial {
        sub("Partial: true".to_owned());
    }
}

/// How the result was serialized: its time, its bytes, its format.
fn serialize_text(ser: &crate::profile::statement::Serialize) -> String {
    let mut parts = Vec::new();
    if let Some(ms) = ser.ms {
        parts.push(format!("time={} ms", fixed(ms, 3)));
    }
    if let Some(b) = ser.bytes {
        parts.push(format!("output={b} bytes"));
    }
    if let Some(f) = &ser.format {
        parts.push(format!("format={f}"));
    }
    parts.join(" ")
}

/// What the JIT did: its functions, each phase's time.
fn jit_text(jit: Jit) -> String {
    let Jit {
        functions,
        generation_ms,
        inlining_ms,
        optimization_ms,
        emission_ms,
        deform_ms,
        total_ms,
    } = jit;
    let mut parts = Vec::new();
    if let Some(f) = functions {
        parts.push(format!("functions={f}"));
    }
    for (k, v) in [
        ("generation", generation_ms),
        ("deform", deform_ms),
        ("inlining", inlining_ms),
        ("optimization", optimization_ms),
        ("emission", emission_ms),
        ("total", total_ms),
    ] {
        if let Some(v) = v {
            parts.push(format!("{k}={}", fixed(v, 3)));
        }
    }
    parts.join(" ")
}

/// A trigger's line: its name, its table, its time, its calls.
fn trigger_text(t: &crate::profile::statement::TriggerTime) -> String {
    let mut text = format!("Trigger {}", t.name);
    if let Some(r) = &t.relation {
        text.push_str(&format!(" on {r}"));
    }
    if let Some(ms) = t.ms {
        text.push_str(&format!(": time={}", fixed(ms, 3)));
    }
    if let Some(c) = t.calls {
        text.push_str(&format!(" calls={c}"));
    }
    text
}

/// A wait's line: its event, its time, its count.
fn wait_text(w: &crate::profile::statement::Wait) -> String {
    let mut text = format!("Wait {}", w.event);
    if let Some(ms) = w.ms {
        text.push_str(&format!(" time={}", fixed(ms, 3)));
    }
    if let Some(c) = w.count {
        text.push_str(&format!(" count={c}"));
    }
    text
}

fn parallel_text(sub: &mut dyn FnMut(String), p: &Parallel) {
    if let Some(n) = p.planned {
        sub(format!("Workers Planned: {n}"));
    }
    if let Some(n) = p.launched {
        sub(format!("Workers Launched: {n}"));
    }
    if p.aware {
        sub("Parallel Aware: true".to_owned());
    }
    for WorkerStats { number: n, rows, loops, startup_ms, total_ms, io, extra } in &p.per_worker {
        let mut parts = Vec::new();
        match (startup_ms, total_ms) {
            (Some(s), Some(t)) => parts.push(format!("time={}..{}", fixed(*s, 3), fixed(*t, 3))),
            (None, Some(t)) => parts.push(format!("time={}", fixed(*t, 3))),
            _ => {}
        }
        if let Some(r) = rows {
            parts.push(format!("rows={}", number(*r)));
        }
        if let Some(l) = loops {
            parts.push(format!("loops={}", number(*l)));
        }
        sub(format!("Worker {n}: {}", parts.join(" ")));
        if let Some(io) = io {
            io_text(sub, &format!("Worker {n} "), io);
        }
        for e in extra {
            sub(format!("Worker {n} {}: {}", e.key, e.value.text()));
        }
    }
}

fn memory_text(sub: &mut dyn FnMut(String), m: &Memory) {
    if let Some(method) = &m.sort_method {
        let mut text = format!("Sort Method: {method}");
        if let Some((bytes, place)) = m.sort_space {
            text.push_str(&format!("  {}: {bytes} bytes", place.id()));
        }
        sub(text);
    } else if let Some((bytes, place)) = m.sort_space {
        sub(format!("Sort Space: {bytes} bytes ({})", place.id()));
    }
    if let Some(HashStats { buckets, original_buckets, batches, original_batches }) = m.hash {
        let mut parts = Vec::new();
        if let Some(b) = buckets {
            parts.push(match original_buckets {
                Some(o) if o != b => format!("Buckets: {b} (originally {o})"),
                _ => format!("Buckets: {b}"),
            });
        }
        if let Some(b) = batches {
            parts.push(match original_batches {
                Some(o) if o != b => format!("Batches: {b} (originally {o})"),
                _ => format!("Batches: {b}"),
            });
        }
        if !parts.is_empty() {
            sub(parts.join("  "));
        }
    }
    if let Some(CacheStats { hits, misses, evictions, overflows }) = m.cache {
        let parts: Vec<String> = [
            ("Hits", hits),
            ("Misses", misses),
            ("Evictions", evictions),
            ("Overflows", overflows),
        ]
        .into_iter()
        .filter_map(|(k, v)| v.map(|v| format!("{k}: {v}")))
        .collect();
        sub(parts.join("  "));
    }
    if let Some(storage) = m.storage {
        sub(format!("Storage: {}", storage.id()));
    }
    if let Some(peak) = m.peak_bytes {
        sub(format!("Peak Memory: {peak} bytes"));
    }
}

fn io_text(sub: &mut dyn FnMut(String), prefix: &str, io: &Io) {
    let group = |name: &str, list: [(&str, Option<u64>); 4]| -> Option<String> {
        let parts: Vec<String> =
            list.iter().filter_map(|(k, v)| v.map(|v| format!("{k}={v}"))).collect();
        (!parts.is_empty()).then(|| format!("{name} {}", parts.join(" ")))
    };
    let blocks: Vec<String> = [
        group(
            "shared",
            [
                ("hit", io.shared_hit),
                ("read", io.shared_read),
                ("dirtied", io.shared_dirtied),
                ("written", io.shared_written),
            ],
        ),
        group(
            "local",
            [
                ("hit", io.local_hit),
                ("read", io.local_read),
                ("dirtied", io.local_dirtied),
                ("written", io.local_written),
            ],
        ),
        group(
            "temp",
            [("read", io.temp_read), ("written", io.temp_written), ("", None), ("", None)],
        ),
    ]
    .into_iter()
    .flatten()
    .collect();
    if !blocks.is_empty() {
        sub(format!("{prefix}Buffers: {}", blocks.join(", ")));
    }
    let times: Vec<String> = [
        ("shared read", io.read_ms),
        ("shared write", io.write_ms),
        ("local read", io.local_read_ms),
        ("local write", io.local_write_ms),
        ("temp read", io.temp_read_ms),
        ("temp write", io.temp_write_ms),
    ]
    .into_iter()
    .filter_map(|(k, v)| v.map(|v| format!("{k}={}", fixed(v, 3))))
    .collect();
    if !times.is_empty() {
        sub(format!("{prefix}I/O Timings: {}", times.join(" ")));
    }
}

fn wal_text(w: &Wal) -> String {
    [
        ("records", w.records),
        ("fpi", w.full_page_images),
        ("bytes", w.bytes),
        ("buffers full", w.buffers_full),
    ]
    .into_iter()
    .filter_map(|(k, v)| v.map(|v| format!("{k}={v}")))
    .collect::<Vec<_>>()
    .join(" ")
}

fn extra_text(sub: &mut dyn FnMut(String), extra: &Extra) {
    let key = match &extra.group {
        Some(group) => format!("{group} › {}", extra.key),
        None => extra.key.clone(),
    };
    sub(format!("{key}: {}", extra.value.text()));
}

fn statement_text(out: &mut String, s: &StatementProfile) {
    let mut line = |text: String| {
        let _ = writeln!(out, "{text}");
    };
    if let Some(io) = &s.planning_io {
        io_text(&mut line, "Planning ", io);
    }
    if let Some(m) = &s.planning_memory {
        let parts: Vec<String> = [("used", m.used_bytes), ("allocated", m.allocated_bytes)]
            .into_iter()
            .filter_map(|(k, v)| v.map(|v| format!("{k}={v} bytes")))
            .collect();
        line(format!("Planning Memory: {}", parts.join(" ")));
    }
    let times = [
        ("Planning Time", s.planning_ms),
        ("Execution Time", s.execution_ms),
        ("Wall Time", s.wall_ms),
        ("First Row", s.first_row_ms),
        ("Fetch Time", s.fetch_ms),
    ];
    for (label, value) in times {
        if let Some(v) = value {
            line(format!("{label}: {} ms", fixed(v, 3)));
        }
    }
    if let Some(r) = s.rows_returned {
        line(format!("Rows Returned: {r}"));
    }
    if let Some(r) = s.rows_affected {
        line(format!("Rows Affected: {r}"));
    }
    if let Some(ser) = &s.serialize {
        line(format!("Serialization: {}", serialize_text(ser)));
    }
    if let Some(jit) = s.jit {
        line(format!("JIT: {}", jit_text(jit)));
    }
    for t in &s.triggers {
        line(trigger_text(t));
    }
    if !s.settings.is_empty() {
        let parts: Vec<String> =
            s.settings.iter().map(|x| format!("{} = '{}'", x.name, x.value)).collect();
        line(format!("Settings: {}", parts.join(", ")));
    }
    if let Some(q) = s.query_id {
        line(format!("Query Identifier: {q}"));
    }
    if let Some(c) = &s.counters {
        line(format!("Counters: {}", counters_text(c)));
    }
    if let Some(h) = &s.history {
        line(format!("History: {}", history_text(h)));
    }
    for w in &s.waits {
        line(wait_text(w));
    }
    for extra in &s.extra {
        extra_text(&mut line, extra);
    }
}

/// The engine's counters on a line (`fullscan_steps=49999 sorts=1`).
pub fn counters_text(c: &EngineCounters) -> String {
    counters(c)
        .into_iter()
        .filter_map(|(k, v)| v.map(|v| format!("{k}={v}")))
        .collect::<Vec<_>>()
        .join(" ")
}

fn counters(c: &EngineCounters) -> [(&'static str, Option<u64>); 13] {
    [
        ("fullscan_steps", c.fullscan_steps),
        ("sorts", c.sorts),
        ("autoindex", c.autoindex),
        ("vm_steps", c.vm_steps),
        ("reprepare", c.reprepare),
        ("runs", c.runs),
        ("filter_hits", c.filter_hits),
        ("filter_misses", c.filter_misses),
        ("mem_used", c.mem_used),
        ("rows_examined", c.rows_examined),
        ("select_scan", c.select_scan),
        ("sort_merge_passes", c.sort_merge_passes),
        ("tmp_disk_tables", c.tmp_disk_tables),
    ]
}

fn history_text(h: &StatementStats) -> String {
    let mut parts = Vec::new();
    if let Some(c) = h.calls {
        parts.push(format!("calls={c}"));
    }
    for (k, v) in [
        ("mean", h.mean_ms),
        ("stddev", h.stddev_ms),
        ("min", h.min_ms),
        ("max", h.max_ms),
        ("hit_ratio", h.hit_ratio),
    ] {
        if let Some(v) = v {
            parts.push(format!("{k}={}", number(v)));
        }
    }
    for (k, v) in [("rows", h.rows), ("temp_blocks", h.temp_blocks), ("wal_bytes", h.wal_bytes)] {
        if let Some(v) = v {
            parts.push(format!("{k}={v}"));
        }
    }
    parts.join(" ")
}

// ─── JSON ───

#[cfg(test)]
#[path = "../../tests/unit/profile/export.rs"]
mod tests;
