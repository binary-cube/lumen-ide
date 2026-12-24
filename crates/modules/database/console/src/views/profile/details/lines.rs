//! What a plan node's details say, as lines in sections: its values with their tips, I/O, extras, the statement.

use super::*;

/// A line of the details.
#[derive(Debug, Clone, PartialEq)]
pub enum Line {
    /// A label and its value (`code`: written as SQL), the raw form in its tooltip.
    Value { label: String, value: String, tip: Option<String>, code: bool },
    /// Three columns: what, estimated, real (the head of its table when `head`).
    Compare { label: String, estimated: String, actual: String, head: bool },
    /// A problem of the step: its severity and title.
    Problem { level: Level, title: String, finding: usize },
}

/// A section: its title and its lines.
#[derive(Debug, Clone, PartialEq)]
pub struct Section {
    pub title: String,
    pub lines: Vec<Line>,
}

pub(super) fn value(label: impl Into<String>, value: impl Into<String>) -> Line {
    Line::Value { label: label.into(), value: value.into(), tip: None, code: false }
}

pub(super) fn value_tip(label: impl Into<String>, shown: impl Into<String>, tip: String) -> Line {
    Line::Value { label: label.into(), value: shown.into(), tip: Some(tip), code: false }
}

pub(super) fn t(key: &str) -> String {
    i18n::t(&format!("profile.view.details.{key}"))
}

/// The sections of `node`'s details in `report` (none chosen: the statement's), `findings`
/// the ones shown (their index is a [`Line::Problem`]'s).
pub fn sections(
    report: &ProfileReport,
    node: Option<NodeId>,
    findings: &[&Finding],
) -> Vec<Section> {
    let mut out = Vec::new();
    let mut push = |title: String, lines: Vec<Line>| {
        if !lines.is_empty() {
            out.push(Section { title, lines });
        }
    };
    let Some(id) = node.filter(|id| report.profile.get(*id).is_some()) else {
        for (title, lines) in statement(report) {
            push(title, lines);
        }
        return out;
    };
    let p = &report.profile;
    let n = p.node(id);
    let d = report.derived(id);
    push(t("operation"), operation_lines(n));
    push(t("object"), object_lines(n));
    // The conditions.
    let lines = n
        .conditions
        .iter()
        .map(|c| Line::Value {
            label: c.kind.label().to_owned(),
            value: c.text.clone(),
            tip: Some(c.text.clone()),
            code: true,
        })
        .collect();
    push(t("conditions"), lines);
    push(t("estimated_actual"), compare_lines(n, d));
    // I/O.
    if let Some(io) = &n.io {
        push(t("io"), io_lines(io));
    }
    push(t("memory"), memory_lines(n));
    // Parallelism.
    if let Some(par) = &n.parallel {
        push(t("parallel"), parallel_lines(par));
    }
    if let Some(wal) = &n.wal {
        push(t("wal"), wal_lines(wal));
    }
    // Output.
    let lines = n
        .output
        .iter()
        .enumerate()
        .map(|(i, o)| Line::Value {
            label: format!("{}", i + 1),
            value: o.clone(),
            tip: None,
            code: true,
        })
        .collect();
    push(t("output"), lines);
    // The engine's own.
    let engine = engine_title(report);
    push(engine, extras(&n.extra));
    // The step's problems.
    let lines = findings
        .iter()
        .enumerate()
        .filter(|(_, f)| f.nodes.contains(&id))
        .map(|(i, f)| Line::Problem {
            level: level(f.severity),
            title: analysis::texts(f).title,
            finding: i,
        })
        .collect();
    push(t("problems"), lines);
    out
}

/// A step's operation: its kind and words, its join, role, subplan, direction, whether it
/// ran and whether it was disabled.
fn operation_lines(n: &database::profile::node::ProfileNode) -> Vec<Line> {
    let mut lines = vec![value(t("kind"), op_kind_text(n.op)), value(t("words"), n.name.clone())];
    if let Some(join) = n.join {
        lines.push(value(t("join"), join.words().to_owned()));
    }
    if let Some(role) = n.role {
        lines.push(value(t("role"), role.id().replace('_', " ")));
    }
    if let Some(name) = &n.subplan_name {
        lines.push(value(t("subplan"), name.clone()));
    }
    if let Some(dir) = n.scan_direction {
        lines.push(value(t("direction"), dir.id().to_owned()));
    }
    if n.actuals.never_executed {
        lines.push(value(t("executed"), i18n::t("profile.view.never_executed")));
    }
    if n.flags.disabled {
        lines.push(value(t("disabled"), i18n::t("profile.view.disabled")));
    }
    lines
}

/// What a step works on: its schema, its object (by kind) and alias, its index.
fn object_lines(n: &database::profile::node::ProfileNode) -> Vec<Line> {
    let mut lines = Vec::new();
    if let Some(o) = &n.object {
        if let Some(schema) = &o.schema {
            lines.push(value(t("schema"), schema.clone()));
        }
        let key = match o.kind {
            ObjectKind::Table => "table",
            ObjectKind::Index => "index",
            ObjectKind::Cte => "cte",
            ObjectKind::Function => "function",
            ObjectKind::Subquery => "subquery",
            ObjectKind::Other => "object",
        };
        lines.push(value(t(key), o.name.clone()));
        if let Some(alias) = &o.alias {
            lines.push(value(t("alias"), alias.clone()));
        }
    }
    if let Some(index) = &n.index {
        lines.push(value(t("index"), index.clone()));
    }
    lines
}

/// A step's estimates against what really happened: rows, loops, times, cost, width, the
/// rows removed and blocks read.
/// The estimates against the real figures, side by side (rows, loops, times, cost, width),
/// when there are rows to compare.
fn estimated_rows(
    n: &database::profile::node::ProfileNode,
    d: &database::profile::derive::Derived,
) -> Vec<Line> {
    let mut lines = Vec::new();
    let e = &n.estimates;
    let a = &n.actuals;
    let dash = "—".to_owned();
    let opt = |v: Option<String>| v.unwrap_or_else(|| dash.clone());
    if e.rows.is_some() || a.rows.is_some() {
        lines.push(Line::Compare {
            label: String::new(),
            estimated: t("estimated"),
            actual: t("actual"),
            head: true,
        });
        lines.push(Line::Compare {
            label: t("rows_per_loop"),
            estimated: opt(e.rows.map(figures::count)),
            actual: opt(a.rows.map(figures::number)),
            head: false,
        });
        if a.loops.is_some() {
            let loops = a.loops.unwrap_or(1.0).max(1.0);
            lines.push(Line::Compare {
                label: t("rows_all"),
                estimated: opt(e.rows.map(|r| figures::count(r * loops))),
                actual: opt(d.total_rows.map(figures::count)),
                head: false,
            });
            lines.push(Line::Compare {
                label: t("loops"),
                estimated: dash.clone(),
                actual: figures::count(loops),
                head: false,
            });
        }
        if a.total_ms.is_some() {
            lines.push(Line::Compare {
                label: t("time_per_loop"),
                estimated: dash.clone(),
                actual: format!(
                    "{} … {}",
                    opt(a.startup_ms.map(figures::ms_exact)),
                    opt(a.total_ms.map(figures::ms_exact))
                ),
                head: false,
            });
            lines.push(Line::Compare {
                label: t("time_all"),
                estimated: dash.clone(),
                actual: opt(d.inclusive_ms.map(figures::ms_exact)),
                head: false,
            });
            lines.push(Line::Compare {
                label: t("time_own"),
                estimated: dash.clone(),
                actual: opt(d.self_ms.map(figures::ms_exact)),
                head: false,
            });
        }
        if e.total_cost.is_some() {
            lines.push(Line::Compare {
                label: t("cost"),
                estimated: format!(
                    "{} … {}",
                    opt(e.startup_cost.map(figures::number)),
                    opt(e.total_cost.map(figures::number))
                ),
                actual: dash.clone(),
                head: false,
            });
        }
        if let Some(w) = e.width {
            lines.push(Line::Compare {
                label: t("width"),
                estimated: format!("{} B", figures::count(w)),
                actual: dash.clone(),
                head: false,
            });
        }
    }
    lines
}

fn compare_lines(
    n: &database::profile::node::ProfileNode,
    d: &database::profile::derive::Derived,
) -> Vec<Line> {
    let a = &n.actuals;
    let mut lines = estimated_rows(n, d);
    for (key, v) in [
        ("removed_filter", a.rows_removed_by_filter),
        ("removed_join", a.rows_removed_by_join_filter),
        ("removed_recheck", a.rows_removed_by_recheck),
        ("heap_fetches", a.heap_fetches),
        ("index_searches", a.index_searches),
        ("exact_blocks", a.exact_blocks),
        ("lossy_blocks", a.lossy_blocks),
    ] {
        if let Some(v) = v {
            lines.push(value(t(key), figures::count(v)));
        }
    }
    if d.approx {
        lines.push(value(t("approx"), i18n::t("profile.view.approx")));
    }
    lines
}

/// A step's memory and disk: its peak, its sort, its hash's buckets and batches, its cache,
/// what it spilled.
fn memory_lines(n: &database::profile::node::ProfileNode) -> Vec<Line> {
    let mut lines = Vec::new();
    if let Some(m) = &n.memory {
        if let Some(b) = m.peak_bytes {
            lines.push(bytes_line(t("peak"), b));
        }
        if let Some(method) = &m.sort_method {
            lines.push(value(t("sort_method"), method.clone()));
        }
        if let Some((b, place)) = m.sort_space {
            let place = match place {
                Storage::Memory => t("in_memory"),
                Storage::Disk => t("on_disk"),
            };
            lines.push(value_tip(
                t("sort_space"),
                format!("{} · {place}", figures::bytes(b)),
                format!("{b} B"),
            ));
        }
        if let Some(h) = &m.hash {
            if let Some(b) = h.buckets {
                lines.push(value(t("buckets"), figures::count(b as f64)));
            }
            if let Some(b) = h.batches {
                let original = h.original_batches.filter(|o| *o != b);
                let shown = match original {
                    Some(o) => format!("{} ({} {})", figures::count(b as f64), t("planned"), o),
                    None => figures::count(b as f64),
                };
                lines.push(value(t("batches"), shown));
            }
        }
        if let Some(c) = &m.cache {
            for (key, v) in [
                ("hits", c.hits),
                ("misses", c.misses),
                ("evictions", c.evictions),
                ("overflows", c.overflows),
            ] {
                if let Some(v) = v {
                    lines.push(value(t(key), figures::count(v as f64)));
                }
            }
        }
    }
    if let Some(spill) = &n.spill {
        let mut shown = spill.kind.id().replace('_', " ");
        if let Some(b) = spill.disk_bytes {
            shown = format!("{} · {shown}", figures::bytes(b));
        }
        lines.push(value(t("spill"), shown));
        if let Some(b) = spill.batches {
            lines.push(value(t("batches"), figures::count(b as f64)));
        }
    }
    lines
}

/// A step's parallelism: its workers planned and launched, each worker's rows and time.
fn parallel_lines(par: &database::profile::node::Parallel) -> Vec<Line> {
    let mut lines = Vec::new();
    if let Some(planned) = par.planned {
        lines.push(value(t("planned_workers"), planned.to_string()));
    }
    if let Some(launched) = par.launched {
        lines.push(value(t("launched_workers"), launched.to_string()));
    }
    if par.aware {
        lines.push(value(t("parallel_aware"), t("yes")));
    }
    for w in &par.per_worker {
        let mut parts = Vec::new();
        if let Some(r) = w.rows {
            parts.push(i18n::tr!(
                "profile.view.details.worker_rows",
                rows = figures::count(r).as_str()
            ));
        }
        if let Some(ms) = w.total_ms {
            parts.push(figures::ms(ms));
        }
        lines.push(value(
            i18n::tr!("profile.view.details.worker", number = i64::from(w.number)),
            parts.join(" · "),
        ));
    }
    lines
}

/// The write-ahead log a step wrote: its records, full pages, bytes.
fn wal_lines(wal: &database::profile::node::Wal) -> Vec<Line> {
    let mut lines = Vec::new();
    if let Some(r) = wal.records {
        lines.push(value(t("wal_records"), figures::count(r as f64)));
    }
    if let Some(r) = wal.full_page_images {
        lines.push(value(t("wal_fpi"), figures::count(r as f64)));
    }
    if let Some(b) = wal.bytes {
        lines.push(bytes_line(t("wal_bytes"), b));
    }
    lines
}

/// "Specific to PostgreSQL" (the engine's name, else the driver's).
pub(super) fn engine_title(report: &ProfileReport) -> String {
    let e = &report.profile.engine;
    let name = if e.name.is_empty() { e.driver.clone() } else { e.name.clone() };
    i18n::tr!("profile.view.details.specific", engine = name.as_str())
}

pub(super) fn bytes_line(label: String, b: u64) -> Line {
    value_tip(label, figures::bytes(b), format!("{} B", figures::count(b as f64)))
}

pub(super) fn io_lines(io: &Io) -> Vec<Line> {
    let mut lines = Vec::new();
    let blocks = |label: String, v: Option<u64>, lines: &mut Vec<Line>| {
        if let Some(v) = v {
            let shown = format!("{} · {}", figures::count(v as f64), figures::bytes(io.bytes(v)));
            lines.push(value_tip(
                label,
                shown,
                i18n::tr!("profile.view.details.blocks_tip", blocks = v as i64),
            ));
        }
    };
    blocks(t("shared_hit"), io.shared_hit, &mut lines);
    blocks(t("shared_read"), io.shared_read, &mut lines);
    blocks(t("shared_dirtied"), io.shared_dirtied, &mut lines);
    blocks(t("shared_written"), io.shared_written, &mut lines);
    blocks(t("local_hit"), io.local_hit, &mut lines);
    blocks(t("local_read"), io.local_read, &mut lines);
    blocks(t("temp_read"), io.temp_read, &mut lines);
    blocks(t("temp_written"), io.temp_written, &mut lines);
    for (key, v) in [
        ("read_time", io.read_ms),
        ("write_time", io.write_ms),
        ("temp_read_time", io.temp_read_ms),
        ("temp_write_time", io.temp_write_ms),
    ] {
        if let Some(ms) = v {
            lines.push(value(t(key), figures::ms_exact(ms)));
        }
    }
    lines
}

/// An extra's value as shown (its unit's way), and its raw form.
pub fn extra_value(v: &ExtraValue) -> (String, String) {
    match v {
        ExtraValue::Quantity(q) => (quantity(*q), v.text()),
        ExtraValue::Bool(b) => (if *b { t("yes") } else { t("no") }, b.to_string()),
        ExtraValue::Int(n) => (figures::count(*n as f64), n.to_string()),
        ExtraValue::Float(f) => (figures::number(*f), f.to_string()),
        other => (other.text(), other.text()),
    }
}

pub(super) fn quantity(q: Quantity) -> String {
    match q.unit {
        Unit::Bytes => figures::bytes(q.value.max(0.0) as u64),
        Unit::Millis => figures::ms(q.value),
        Unit::Percent => analysis::quantity(q),
        Unit::Blocks => format!("{} {}", figures::count(q.value), t("blocks")),
        Unit::Pages => format!("{} {}", figures::count(q.value), t("pages")),
        Unit::Rows => format!("{} {}", figures::count(q.value), t("rows")),
        _ => figures::number(q.value),
    }
}

/// Extras as lines, by group (`JIT › Functions`), a group's members under its name.
pub(super) fn extras(list: &[Extra]) -> Vec<Line> {
    let mut lines = Vec::new();
    let mut groups: Vec<&str> = Vec::new();
    for e in list {
        let g = e.group.as_deref().unwrap_or("");
        if !groups.contains(&g) {
            groups.push(g);
        }
    }
    for g in groups {
        for e in list.iter().filter(|e| e.group.as_deref().unwrap_or("") == g) {
            let label = e.label.clone().unwrap_or_else(|| e.key.clone());
            let label = if g.is_empty() { label } else { format!("{g} › {label}") };
            match &e.value {
                ExtraValue::Group(items) => {
                    for item in items {
                        let (shown, raw) = extra_value(&item.value);
                        let name = item.label.clone().unwrap_or_else(|| item.key.clone());
                        lines.push(value_tip(format!("{label} › {name}"), shown, raw));
                    }
                }
                v => {
                    let (shown, raw) = extra_value(v);
                    lines.push(value_tip(label, shown, format!("{} = {raw}", e.key)));
                }
            }
        }
    }
    lines
}

/// The statement's own lines: its engine, how deep it was profiled, its steps, its times,
/// its rows, its query's id.
fn statement_lines(p: &database::profile::Profile) -> Vec<Line> {
    let s = &p.statement;
    let mut lines = Vec::new();
    let e = &p.engine;
    let engine = match &e.version {
        Some(v) => format!("{} {v}", e.name),
        None => e.name.clone(),
    };
    if !engine.trim().is_empty() {
        lines.push(value(t("engine"), engine));
    }
    let depth = match p.depth {
        ProfileDepth::Estimated => t("depth_estimated"),
        ProfileDepth::Actual { timing: true } => t("depth_actual"),
        ProfileDepth::Actual { timing: false } => t("depth_actual_no_timing"),
    };
    lines.push(value(t("depth"), depth));
    lines.push(value(t("steps"), figures::count(p.nodes.len() as f64)));
    for (key, v) in [
        ("planning", s.planning_ms),
        ("execution", s.execution_ms),
        ("wall", s.wall_ms),
        ("first_row", s.first_row_ms),
        ("fetch", s.fetch_ms),
    ] {
        if let Some(ms) = v {
            lines.push(value_tip(t(key), figures::ms(ms), figures::ms_exact(ms)));
        }
    }
    if let Some(r) = s.rows_returned {
        lines.push(value(t("rows_returned"), figures::count(r as f64)));
    }
    if let Some(r) = s.rows_affected {
        lines.push(value(t("rows_affected"), figures::count(r as f64)));
    }
    if let Some(q) = s.query_id {
        lines.push(value(t("query_id"), q.to_string()));
    }
    lines
}

/// The JIT's lines: its functions and the time each phase took.
fn jit_lines(jit: &database::profile::Jit) -> Vec<Line> {
    let mut lines = Vec::new();
    if let Some(f) = jit.functions {
        lines.push(value(t("jit_functions"), f.to_string()));
    }
    for (key, v) in [
        ("jit_generation", jit.generation_ms),
        ("jit_inlining", jit.inlining_ms),
        ("jit_optimization", jit.optimization_ms),
        ("jit_emission", jit.emission_ms),
        ("jit_total", jit.total_ms),
    ] {
        if let Some(ms) = v {
            lines.push(value(t(key), figures::ms_exact(ms)));
        }
    }
    lines
}

/// The engine's counters (steps, scans, sorts…) and the memory it used.
fn counter_lines(c: &database::profile::EngineCounters) -> Vec<Line> {
    let mut lines = Vec::new();
    for (key, v) in [
        ("vm_steps", c.vm_steps),
        ("fullscan", c.fullscan_steps),
        ("sorts", c.sorts),
        ("autoindex", c.autoindex),
        ("reprepare", c.reprepare),
        ("runs", c.runs),
        ("filter_hits", c.filter_hits),
        ("filter_misses", c.filter_misses),
    ] {
        if let Some(v) = v {
            lines.push(value(
                i18n::t(&format!("profile.view.pill.{key}")),
                figures::count(v as f64),
            ));
        }
    }
    if let Some(b) = c.mem_used {
        lines.push(bytes_line(t("mem_used"), b));
    }
    lines
}

/// The statement's sections (nothing chosen).
pub(super) fn statement(report: &ProfileReport) -> Vec<(String, Vec<Line>)> {
    let p = &report.profile;
    let s = &p.statement;
    let mut out = Vec::new();
    let lines = statement_lines(p);
    out.push((t("statement"), lines));
    if let Some(io) = report.totals.io.or(s.io_total) {
        out.push((t("io"), io_lines(&io)));
    }
    if let Some(jit) = &s.jit {
        out.push(("JIT".to_owned(), jit_lines(jit)));
    }
    let lines = s
        .triggers
        .iter()
        .map(|tr| {
            let mut parts = Vec::new();
            if let Some(c) = tr.calls {
                parts.push(i18n::tr!("profile.view.details.calls", count = c as i64));
            }
            if let Some(ms) = tr.ms {
                parts.push(figures::ms(ms));
            }
            value(tr.name.clone(), parts.join(" · "))
        })
        .collect();
    out.push((t("triggers"), lines));
    let lines = s.settings.iter().map(|st| Line::Value {
        label: st.name.clone(),
        value: st.value.clone(),
        tip: None,
        code: true,
    });
    out.push((t("settings"), lines.collect()));
    if let Some(c) = &s.counters {
        out.push((t("counters"), counter_lines(c)));
    }
    out.push((engine_title(report), extras(&s.extra)));
    let lines = p
        .notes
        .iter()
        .map(|n| {
            let text = i18n::t(&format!("profile.view.note.{}", n.id()));
            match n.argument() {
                Some(a) => value(text, figures::count(a as f64)),
                None => value(text, String::new()),
            }
        })
        .collect();
    out.push((t("notes"), lines));
    out
}

// ─── Drawing ───
