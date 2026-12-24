//! A profile written as JSON: its plan, each node with its I/O, memory, parallelism, WAL and extras, the statement it ran.

use super::*;

/// A JSON value, written in a stable order (what [`to_json`] builds).
#[derive(Debug, Clone, PartialEq)]
pub enum Json {
    Null,
    Bool(bool),
    Int(i64),
    Num(f64),
    Str(String),
    Arr(Vec<Json>),
    Obj(Vec<(&'static str, Json)>),
}

impl Json {
    fn write(&self, out: &mut String, indent: usize) {
        match self {
            Json::Null => out.push_str("null"),
            Json::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
            Json::Int(n) => {
                let _ = write!(out, "{n}");
            }
            Json::Num(n) => {
                if n.is_finite() {
                    if n.fract() == 0.0 && n.abs() < 1e15 {
                        let _ = write!(out, "{}", *n as i64);
                    } else {
                        let _ = write!(out, "{n}");
                    }
                } else {
                    out.push_str("null");
                }
            }
            Json::Str(s) => string(out, s),
            Json::Arr(items) if items.is_empty() => out.push_str("[]"),
            Json::Arr(items) => {
                // Short lists of plain values on one line.
                if items.len() <= 16
                    && items.iter().all(|i| matches!(i, Json::Int(_) | Json::Num(_)))
                {
                    out.push('[');
                    for (i, item) in items.iter().enumerate() {
                        if i > 0 {
                            out.push_str(", ");
                        }
                        item.write(out, indent);
                    }
                    out.push(']');
                    return;
                }
                out.push_str("[\n");
                for (i, item) in items.iter().enumerate() {
                    out.push_str(&"  ".repeat(indent + 1));
                    item.write(out, indent + 1);
                    if i + 1 < items.len() {
                        out.push(',');
                    }
                    out.push('\n');
                }
                out.push_str(&"  ".repeat(indent));
                out.push(']');
            }
            Json::Obj(fields) if fields.is_empty() => out.push_str("{}"),
            Json::Obj(fields) => {
                out.push_str("{\n");
                for (i, (key, value)) in fields.iter().enumerate() {
                    out.push_str(&"  ".repeat(indent + 1));
                    string(out, key);
                    out.push_str(": ");
                    value.write(out, indent + 1);
                    if i + 1 < fields.len() {
                        out.push(',');
                    }
                    out.push('\n');
                }
                out.push_str(&"  ".repeat(indent));
                out.push('}');
            }
        }
    }

    pub fn text(&self) -> String {
        let mut out = String::new();
        self.write(&mut out, 0);
        out
    }
}

pub(super) fn string(out: &mut String, s: &str) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

/// An object's fields, those without a value left out.
#[derive(Default)]
pub(super) struct Obj(Vec<(&'static str, Json)>);

impl Obj {
    fn put(mut self, key: &'static str, value: Json) -> Self {
        self.0.push((key, value));
        self
    }
    fn f(self, key: &'static str, value: Option<f64>) -> Self {
        match value {
            Some(v) => self.put(key, Json::Num(v)),
            None => self,
        }
    }
    fn u(self, key: &'static str, value: Option<u64>) -> Self {
        match value {
            Some(v) => self.put(key, Json::Int(v.min(i64::MAX as u64) as i64)),
            None => self,
        }
    }
    fn s(self, key: &'static str, value: Option<&str>) -> Self {
        match value {
            Some(v) => self.put(key, Json::Str(v.to_owned())),
            None => self,
        }
    }
    fn b(self, key: &'static str, value: bool) -> Self {
        if value { self.put(key, Json::Bool(true)) } else { self }
    }
    fn o(self, key: &'static str, value: Option<Json>) -> Self {
        match value {
            Some(Json::Obj(f)) if f.is_empty() => self,
            Some(v) => self.put(key, v),
            None => self,
        }
    }
    fn list(self, key: &'static str, items: Vec<Json>) -> Self {
        if items.is_empty() { self } else { self.put(key, Json::Arr(items)) }
    }
    fn done(self) -> Json {
        Json::Obj(self.0)
    }
}

/// The depth's id in the JSON: `estimated`, `actual`, `actual_no_timing`.
pub fn depth_id(depth: ProfileDepth) -> &'static str {
    match depth {
        ProfileDepth::Estimated => "estimated",
        ProfileDepth::Actual { timing: true } => "actual",
        ProfileDepth::Actual { timing: false } => "actual_no_timing",
    }
}

pub fn depth_from_id(id: &str) -> Option<ProfileDepth> {
    Some(match id {
        "estimated" => ProfileDepth::Estimated,
        "actual" => ProfileDepth::Actual { timing: true },
        "actual_no_timing" => ProfileDepth::Actual { timing: false },
        _ => return None,
    })
}

/// `profile` as our JSON (its format first).
pub fn to_json(profile: &Profile) -> String {
    let mut text = profile_json(profile).text();
    text.push('\n');
    text
}

pub fn profile_json(p: &Profile) -> Json {
    let engine = Obj::default()
        .put("driver", Json::Str(p.engine.driver.clone()))
        .put("name", Json::Str(p.engine.name.clone()))
        .s("version", p.engine.version.as_deref())
        .u("version_num", p.engine.version_num.map(u64::from))
        .done();
    let collected = Json::Obj(
        p.collected
            .fields()
            .into_iter()
            .filter(|(_, on)| *on)
            .map(|(k, _)| (k, Json::Bool(true)))
            .collect(),
    );
    let notes = p
        .notes
        .iter()
        .map(|n| {
            Obj::default()
                .put("id", Json::Str(n.id().to_owned()))
                .u("argument", n.argument())
                .done()
        })
        .collect();
    let raw = p.raw.as_ref().map(|r| {
        Obj::default()
            .put("format", Json::Str(r.format.id().to_owned()))
            .put("text", Json::Str(r.text.to_string()))
            .done()
    });
    Obj::default()
        .put("format", Json::Int(i64::from(p.format)))
        .put("id", Json::Str(p.id.to_string()))
        .put("engine", engine)
        .put("depth", Json::Str(depth_id(p.depth).to_owned()))
        .put("statement", statement_json(&p.statement))
        .put("nodes", Json::Arr(p.nodes.iter().map(node_json).collect()))
        .put("roots", Json::Arr(p.roots.iter().map(|r| Json::Int(i64::from(r.0))).collect()))
        .put("collected", collected)
        .list("notes", notes)
        .o("raw", raw)
        .done()
}

pub(super) fn node_json(n: &ProfileNode) -> Json {
    let object = n.object.as_ref().map(|o| {
        Obj::default()
            .put("kind", Json::Str(o.kind.id().to_owned()))
            .s("schema", o.schema.as_deref())
            .put("name", Json::Str(o.name.clone()))
            .s("alias", o.alias.as_deref())
            .done()
    });
    let conditions = conditions_json(n);
    let e = &n.estimates;
    let estimates = Obj::default()
        .f("startup_cost", e.startup_cost)
        .f("total_cost", e.total_cost)
        .f("rows", e.rows)
        .f("width", e.width)
        .done();
    let actuals = actuals_json(&n.actuals);
    let memory = n.memory.as_ref().map(memory_json);
    let spill = n.spill.map(|s| {
        Obj::default()
            .put("kind", Json::Str(s.kind.id().to_owned()))
            .u("disk_bytes", s.disk_bytes)
            .u("batches", s.batches)
            .done()
    });
    let flags = Obj::default()
        .b("disabled", n.flags.disabled)
        .b("async_capable", n.flags.async_capable)
        .b("partial", n.flags.partial)
        .done();
    Obj::default()
        .put("parent", n.parent.map_or(Json::Null, |p| Json::Int(i64::from(p.0))))
        .put("children", Json::Arr(n.children.iter().map(|c| Json::Int(i64::from(c.0))).collect()))
        .s("role", n.role.map(|r| r.id()))
        .s("subplan_name", n.subplan_name.as_deref())
        .put("op", Json::Str(n.op.id().to_owned()))
        .put("name", Json::Str(n.name.clone()))
        .s("join", n.join.map(|j| j.id()))
        .o("object", object)
        .s("index", n.index.as_deref())
        .s("scan_direction", n.scan_direction.map(|d| d.id()))
        .list("conditions", conditions)
        .list("output", n.output.iter().map(|o| Json::Str(o.clone())).collect())
        .o("estimates", Some(estimates))
        .o("actuals", Some(actuals))
        .o("io", n.io.as_ref().map(io_json))
        .o("memory", memory)
        .o("spill", spill)
        .o("parallel", n.parallel.as_ref().map(parallel_json))
        .o("wal", n.wal.map(|w| wal_json(&w)))
        .o("flags", Some(flags))
        .list("extra", n.extra.iter().map(extra_json).collect())
        .done()
}

/// A step's conditions: each its kind, its label (a kind of its own), its text.
fn conditions_json(n: &ProfileNode) -> Vec<Json> {
    n.conditions
        .iter()
        .map(|c| {
            let label = match &c.kind {
                crate::profile::node::CondKind::Other(l) if !l.is_empty() => Some(l.as_str()),
                _ => None,
            };
            Obj::default()
                .put("kind", Json::Str(c.kind.id().to_owned()))
                .s("label", label)
                .put("text", Json::Str(c.text.clone()))
                .done()
        })
        .collect()
}

/// What a step did: its rows, loops, times, what its filters removed, its heap's work.
fn actuals_json(a: &crate::profile::node::Actuals) -> Json {
    Obj::default()
        .f("rows", a.rows)
        .f("loops", a.loops)
        .f("startup_ms", a.startup_ms)
        .f("total_ms", a.total_ms)
        .b("never_executed", a.never_executed)
        .f("rows_removed_by_filter", a.rows_removed_by_filter)
        .f("rows_removed_by_join_filter", a.rows_removed_by_join_filter)
        .f("rows_removed_by_recheck", a.rows_removed_by_recheck)
        .f("heap_fetches", a.heap_fetches)
        .f("index_searches", a.index_searches)
        .f("exact_blocks", a.exact_blocks)
        .f("lossy_blocks", a.lossy_blocks)
        .done()
}

/// What the JIT did: its functions, each phase's time.
fn jit_json(j: crate::profile::statement::Jit) -> Json {
    Obj::default()
        .u("functions", j.functions)
        .f("generation_ms", j.generation_ms)
        .f("inlining_ms", j.inlining_ms)
        .f("optimization_ms", j.optimization_ms)
        .f("emission_ms", j.emission_ms)
        .f("deform_ms", j.deform_ms)
        .f("total_ms", j.total_ms)
        .done()
}

/// The statement's history (a server's statistics): its calls, times, rows, I/O.
fn history_json(h: crate::profile::statement::StatementStats) -> Json {
    Obj::default()
        .u("calls", h.calls)
        .f("mean_ms", h.mean_ms)
        .f("stddev_ms", h.stddev_ms)
        .f("min_ms", h.min_ms)
        .f("max_ms", h.max_ms)
        .u("rows", h.rows)
        .f("hit_ratio", h.hit_ratio)
        .u("temp_blocks", h.temp_blocks)
        .u("wal_bytes", h.wal_bytes)
        .done()
}

pub fn io_json(io: &Io) -> Json {
    Obj::default()
        .u("shared_hit", io.shared_hit)
        .u("shared_read", io.shared_read)
        .u("shared_dirtied", io.shared_dirtied)
        .u("shared_written", io.shared_written)
        .u("local_hit", io.local_hit)
        .u("local_read", io.local_read)
        .u("local_dirtied", io.local_dirtied)
        .u("local_written", io.local_written)
        .u("temp_read", io.temp_read)
        .u("temp_written", io.temp_written)
        .f("read_ms", io.read_ms)
        .f("write_ms", io.write_ms)
        .f("local_read_ms", io.local_read_ms)
        .f("local_write_ms", io.local_write_ms)
        .f("temp_read_ms", io.temp_read_ms)
        .f("temp_write_ms", io.temp_write_ms)
        .u("block_size", io.block_size.map(u64::from))
        .done()
}

pub(super) fn memory_json(m: &Memory) -> Json {
    let hash = m.hash.map(|h| {
        Obj::default()
            .u("buckets", h.buckets)
            .u("original_buckets", h.original_buckets)
            .u("batches", h.batches)
            .u("original_batches", h.original_batches)
            .done()
    });
    let cache = m.cache.map(|c| {
        Obj::default()
            .u("hits", c.hits)
            .u("misses", c.misses)
            .u("evictions", c.evictions)
            .u("overflows", c.overflows)
            .done()
    });
    let sort_space = m.sort_space.map(|(bytes, place)| {
        Obj::default()
            .u("bytes", Some(bytes))
            .put("storage", Json::Str(place.id().to_owned()))
            .done()
    });
    Obj::default()
        .u("peak_bytes", m.peak_bytes)
        .s("sort_method", m.sort_method.as_deref())
        .o("sort_space", sort_space)
        .o("hash", hash)
        .o("cache", cache)
        .s("storage", m.storage.map(|s| s.id()))
        .done()
}

pub(super) fn parallel_json(p: &Parallel) -> Json {
    let workers = p
        .per_worker
        .iter()
        .map(|w| {
            Obj::default()
                .put("number", Json::Int(i64::from(w.number)))
                .f("rows", w.rows)
                .f("loops", w.loops)
                .f("startup_ms", w.startup_ms)
                .f("total_ms", w.total_ms)
                .o("io", w.io.as_ref().map(io_json))
                .list("extra", w.extra.iter().map(extra_json).collect())
                .done()
        })
        .collect();
    Obj::default()
        .u("planned", p.planned.map(u64::from))
        .u("launched", p.launched.map(u64::from))
        .b("aware", p.aware)
        .list("per_worker", workers)
        .done()
}

pub(super) fn wal_json(w: &Wal) -> Json {
    Obj::default()
        .u("records", w.records)
        .u("full_page_images", w.full_page_images)
        .u("bytes", w.bytes)
        .u("buffers_full", w.buffers_full)
        .done()
}

pub fn extra_json(e: &Extra) -> Json {
    Obj::default()
        .put("key", Json::Str(e.key.clone()))
        .s("label", e.label.as_deref())
        .s("group", e.group.as_deref())
        .put("value", value_json(&e.value))
        .done()
}

pub(super) fn value_json(v: &ExtraValue) -> Json {
    let typed = |value: Json| {
        Obj::default().put("type", Json::Str(v.type_id().to_owned())).put("value", value)
    };
    match v {
        ExtraValue::Bool(b) => typed(Json::Bool(*b)).done(),
        ExtraValue::Int(n) => typed(Json::Int(*n)).done(),
        ExtraValue::Float(n) => typed(Json::Num(*n)).done(),
        ExtraValue::Text(t) => typed(Json::Str(t.clone())).done(),
        ExtraValue::Quantity(q) => {
            typed(Json::Num(q.value)).put("unit", Json::Str(q.unit.id().to_owned())).done()
        }
        ExtraValue::List(items) => typed(Json::Arr(items.iter().map(value_json).collect())).done(),
        ExtraValue::Group(items) => typed(Json::Arr(items.iter().map(extra_json).collect())).done(),
    }
}

pub(super) fn statement_json(s: &StatementProfile) -> Json {
    let jit = s.jit.map(jit_json);
    let triggers = s
        .triggers
        .iter()
        .map(|t| {
            Obj::default()
                .put("name", Json::Str(t.name.clone()))
                .s("relation", t.relation.as_deref())
                .u("calls", t.calls)
                .f("ms", t.ms)
                .done()
        })
        .collect();
    let settings = s
        .settings
        .iter()
        .map(|x| {
            Obj::default()
                .put("name", Json::Str(x.name.clone()))
                .put("value", Json::Str(x.value.clone()))
                .done()
        })
        .collect();
    let counters = s.counters.map(|c| {
        let mut o = Obj::default();
        for (k, v) in counters(&c) {
            o = o.u(k, v);
        }
        o.done()
    });
    let history = s.history.map(history_json);
    let waits = s
        .waits
        .iter()
        .map(|w| {
            Obj::default()
                .put("event", Json::Str(w.event.clone()))
                .f("ms", w.ms)
                .u("count", w.count)
                .done()
        })
        .collect();
    let planning_memory = s.planning_memory.map(|m| {
        Obj::default().u("used_bytes", m.used_bytes).u("allocated_bytes", m.allocated_bytes).done()
    });
    let serialize = s.serialize.as_ref().map(|x| {
        Obj::default().f("ms", x.ms).u("bytes", x.bytes).s("format", x.format.as_deref()).done()
    });
    Obj::default()
        .f("planning_ms", s.planning_ms)
        .f("execution_ms", s.execution_ms)
        .f("wall_ms", s.wall_ms)
        .f("first_row_ms", s.first_row_ms)
        .f("fetch_ms", s.fetch_ms)
        .u("rows_returned", s.rows_returned)
        .u("rows_affected", s.rows_affected)
        .o("planning_io", s.planning_io.as_ref().map(io_json))
        .o("io_total", s.io_total.as_ref().map(io_json))
        .o("planning_memory", planning_memory)
        .o("serialize", serialize)
        .o("jit", jit)
        .list("triggers", triggers)
        .list("settings", settings)
        .put_opt_i64("query_id", s.query_id)
        .o("counters", counters)
        .o("history", history)
        .list("waits", waits)
        .list("extra", s.extra.iter().map(extra_json).collect())
        .done()
}

impl Obj {
    fn put_opt_i64(self, key: &'static str, value: Option<i64>) -> Self {
        match value {
            Some(v) => self.put(key, Json::Int(v)),
            None => self,
        }
    }
}
