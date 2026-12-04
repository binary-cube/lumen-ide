//! The census of threads and work in the sources (plan 104a): how threads are made, how work
//! is queued, how results come back, what is shared with workers. Counted in the code (not in
//! comments, not in tests) by layer, so each step of plan 104 writes its numbers before and
//! after. Read-only: it changes nothing and fails nothing.

use std::collections::{BTreeMap, BTreeSet};

use crate::app_sources::{Source, code_of};

/// What is counted: its name and how a line of code shows it.
pub struct Measure {
    pub name: &'static str,
    found: fn(&str) -> usize,
}

/// How often `needle` is in `line`.
fn count(line: &str, needle: &str) -> usize {
    line.matches(needle).count()
}

/// Everything counted, in the order it is printed.
pub const MEASURES: &[Measure] = &[
    Measure {
        name: "raw threads (Builder / spawn / scope)",
        found: |l| {
            count(l, "thread::Builder::new")
                + count(l, "thread::spawn(")
                + count(l, "thread::scope(")
                + count(l, ".spawn_scoped(")
        },
    },
    Measure { name: "work::run calls", found: |l| count(l, "work::run(") },
    Measure { name: "Pool::new", found: |l| count(l, "Pool::new(") },
    Measure { name: "work::Later", found: |l| count(l, "Later::run(") },
    Measure { name: "Priority::Background", found: |l| count(l, "Priority::Background") },
    Measure {
        name: "Cancel (work's)",
        found: |l| count(l, "Cancel::new(") + count(l, "Cancel::default("),
    },
    Measure {
        name: "thread::sleep",
        // `sleep(…)` once imported; never a function of that name being declared.
        found: |l| {
            if l.contains("fn sleep(") {
                return 0;
            }
            count(l, "thread::sleep(") + count(l, " sleep(") + count(l, "(sleep(")
        },
    },
    Measure {
        name: "channels (mpsc / sync_channel)",
        found: |l| count(l, "mpsc::channel") + count(l, "sync_channel"),
    },
    Measure { name: "try_recv", found: |l| count(l, ".try_recv(") },
    Measure {
        name: "Arc<Mutex / RwLock>",
        found: |l| count(l, "Arc<Mutex<") + count(l, "Arc<RwLock<"),
    },
    Measure { name: "waker type spelled", found: |l| count(l, "Arc<dyn Fn() + Send + Sync>") },
    Measure {
        name: "waker aliases (type Wake / Waker)",
        found: |l| {
            let l = l.trim_start().trim_start_matches("pub(crate) ").trim_start_matches("pub ");
            usize::from(l.starts_with("type Wake =") || l.starts_with("type Waker ="))
        },
    },
    Measure { name: "probes (kernel::probe)", found: |l| count(l, "probe::") },
];

/// The layer a source is in: the first folder under `crates/` (`modules`, `infra`…).
fn layer(path: &str) -> &str {
    path.split('/').next().unwrap_or("")
}

/// Whether a source is a test's (counted apart from the code: never in the census).
fn is_test(path: &str) -> bool {
    path.contains("/tests/") || path.contains("/benches/") || path.ends_with("/tests.rs")
}

/// The census: for each measure, its count by layer.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Census {
    pub counts: BTreeMap<&'static str, BTreeMap<String, usize>>,
    /// The pools' names given to `work::run` as a literal.
    pub pool_names: BTreeSet<String>,
}

/// The name a `work::run("…"` on `line` gives, if a literal.
fn pool_name(line: &str) -> Option<&str> {
    let after = line.split("work::run(").nth(1)?.trim_start();
    let rest = after.strip_prefix('"')?;
    rest.split('"').next()
}

/// Counts `sources` (paths from `crates/`).
pub fn take(sources: &[Source]) -> Census {
    let mut census = Census::default();
    for source in sources.iter().filter(|s| !is_test(&s.path)) {
        let layer = layer(&source.path).to_owned();
        // A `#[cfg(test)]` module at the end of a file is a test's.
        let code = source.text.split("#[cfg(test)]\nmod tests").next().unwrap_or("");
        for line in code.lines().map(code_of) {
            for measure in MEASURES {
                let n = (measure.found)(line);
                if n > 0 {
                    *census
                        .counts
                        .entry(measure.name)
                        .or_default()
                        .entry(layer.clone())
                        .or_default() += n;
                }
            }
            if let Some(name) = pool_name(line) {
                census.pool_names.insert(name.to_owned());
            }
        }
    }
    census
}

/// The census as a table: a row per measure, a column per layer, and the total.
pub fn table(census: &Census) -> String {
    let layers: BTreeSet<&String> = census.counts.values().flat_map(BTreeMap::keys).collect();
    let mut out = format!(
        "| measure | {} | total |\n",
        layers.iter().map(|l| l.as_str()).collect::<Vec<_>>().join(" | ")
    );
    out.push_str(&format!("|---|{}---|\n", "---|".repeat(layers.len())));
    for measure in MEASURES {
        let by = census.counts.get(measure.name);
        let cell = |l: &String| by.and_then(|b| b.get(l)).copied().unwrap_or(0);
        let total: usize = layers.iter().map(|l| cell(l)).sum();
        let cells: Vec<String> = layers.iter().map(|l| cell(l).to_string()).collect();
        out.push_str(&format!("| {} | {} | {total} |\n", measure.name, cells.join(" | ")));
    }
    out.push_str(&format!(
        "\nwork::run pool names ({}): {}\n",
        census.pool_names.len(),
        census.pool_names.iter().cloned().collect::<Vec<_>>().join(", ")
    ));
    out
}

#[cfg(test)]
#[path = "../tests/unit/work_census.rs"]
mod tests;
