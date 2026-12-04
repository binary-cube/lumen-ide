//! The process-wide state the sources keep (plan 102e): a `static` holding a lock, a lazy
//! value or an atomic is shared by every project and every test in the process, and a module
//! can't be let go while it holds one. A new one says why it's the process's (`process-wide`
//! in a comment just above it); those there before are listed (`xtask/data/statics.txt`),
//! and the list only shrinks: one gone is taken off it, never one added.

use std::collections::BTreeSet;

use crate::app_sources::{Source, code_of};

/// The list of the statics there before, from the workspace's root.
pub const LISTED: &str = "xtask/data/statics.txt";

/// What a comment above one says to make it the process's own (lowercase).
const MARK: &str = "process-wide";

/// How many lines of comments above it are read.
const REACH: usize = 4;

/// The types that make a static shared state.
const SHARED: &[&str] = &["Mutex<", "RwLock<", "LazyLock<", "OnceLock<", "Atomic", "Condvar"];

/// What in a static's value makes it shared state though its type is a struct or an array
/// of its own (`SharedSlot { slot: Mutex::new(…) }`, `[Slot(AtomicIsize::new(0)); N]`).
const SHARED_VALUES: &[&str] =
    &["Mutex::new", "RwLock::new", "Condvar::new", "Atomic", "OnceLock::new", "LazyLock::new"];

/// Each shared static of `source` (its path from `crates/`), as `path NAME`, with whether a
/// comment above marks it the process's.
pub fn statics(source: &Source) -> Vec<(String, bool)> {
    let lines: Vec<&str> = source.text.lines().collect();
    let mut found = Vec::new();
    // Inside `thread_local! { … }`: each thread's own, not the process's.
    let mut thread_local: Option<usize> = None;
    for (n, line) in lines.iter().enumerate() {
        let indent = line.len() - line.trim_start().len();
        let opening = code_of(line).trim_start();
        if opening.starts_with("thread_local!") || opening.starts_with("std::thread_local!") {
            thread_local = Some(indent);
            continue;
        }
        if let Some(at) = thread_local {
            if indent == at && line.trim_start().starts_with('}') {
                thread_local = None;
            }
            continue;
        }
        let code = code_of(line).trim_start();
        let rest = code
            .strip_prefix("pub(crate) ")
            .or_else(|| code.strip_prefix("pub(super) "))
            .or_else(|| code.strip_prefix("pub "))
            .unwrap_or(code);
        let Some(rest) = rest.strip_prefix("static ") else { continue };
        let Some((name, ty)) = rest.split_once(':') else { continue };
        let ty = ty.trim_start().trim_start_matches("std::sync::").trim_start_matches("atomic::");
        let value = ty.split_once('=').map_or("", |(_, v)| v);
        if !SHARED.iter().any(|t| ty.starts_with(t))
            && !SHARED_VALUES.iter().any(|v| value.contains(v))
        {
            continue;
        }
        // The comments and attributes right above it (its doc), at most a few lines.
        let marked = lines[..n]
            .iter()
            .rev()
            .take(REACH)
            .take_while(|l| {
                let l = l.trim_start();
                l.starts_with("//") || l.starts_with("#[")
            })
            // `// process-wide: why`: the mark says it first, never a comment that only
            // mentions the words ("not process-wide").
            .any(|l| {
                l.trim_start().trim_start_matches('/').trim_start().to_lowercase().starts_with(MARK)
            });
        found.push((format!("{} {}", source.path, name.trim()), marked));
    }
    found
}

/// What breaks the rule: a shared static neither marked nor listed, and a listed one gone.
pub fn violations(sources: &[Source], listed: &BTreeSet<String>) -> Vec<String> {
    let mut seen = BTreeSet::new();
    let mut found = Vec::new();
    for source in sources.iter().filter(|s| s.path.contains("/src/") && !s.path.contains("/tests/"))
    {
        for (key, marked) in statics(source) {
            if listed.contains(&key) {
                seen.insert(key);
            } else if !marked {
                found.push(format!(
                    "{key}: process-wide state: a project's goes in `PerProject` / `ProjectData`, a \
                     module's in the module; else say why it's the process's (`// process-wide: …`)"
                ));
            }
        }
    }
    for gone in listed.difference(&seen) {
        found.push(format!("{gone}: gone: take it off {LISTED}"));
    }
    found
}

/// The listed statics (`path NAME` a line; `#` comments).
pub fn read_listed(text: &str) -> BTreeSet<String> {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(str::to_owned)
        .collect()
}

#[cfg(test)]
#[path = "../tests/unit/statics.rs"]
mod tests;
