//! How long a source file may grow (plan 102k): a file under `src/` past [`LIMIT`] lines is
//! split by what its parts do. Those past it from before are listed with their length
//! (`xtask/data/long-files.txt`); `check-deps` refuses a new one past the limit, a listed one
//! that grew, and a listed one back under the limit (or gone) but still listed: the list only
//! shrinks, and each split takes a file off it. A module's `lib.rs` only wires the module
//! (its manifest, what it contributes): past [`MODULE_LIB_LIMIT`] lines, what it does goes in
//! files of their own.

use std::collections::BTreeMap;

use crate::app_sources::Source;

/// The lines a source file may have.
pub const LIMIT: usize = 800;

/// The lines a module's `lib.rs` may have: its manifest, its contributions, the little that
/// joins them (what the module does lives in its other files).
pub const MODULE_LIB_LIMIT: usize = 400;

/// The list of the long files from before, from the workspace's root.
pub const LISTED: &str = "xtask/data/long-files.txt";

/// The listed files (`path lines` a line, from `crates/`; `#` comments).
pub fn read_listed(text: &str) -> BTreeMap<String, usize> {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .filter_map(|l| {
            let (path, lines) = l.rsplit_once(' ')?;
            Some((path.to_owned(), lines.parse().ok()?))
        })
        .collect()
}

/// What breaks the rule in `sources` (paths from `crates/`), `listed` the long files from before.
pub fn violations(sources: &[Source], listed: &BTreeMap<String, usize>) -> Vec<String> {
    let mut found = Vec::new();
    for source in sources.iter().filter(|s| s.path.contains("/src/")) {
        let lines = source.text.lines().count();
        // The module's own crate only: its family's domain/ and infra/ crates and its group's
        // shared ones are crates of their own (not modules).
        let module_lib = source.path.strip_suffix("/src/lib.rs").is_some_and(|folder| {
            folder.starts_with("modules/")
                && crate::families::family(folder).as_deref() == Some(folder)
        });
        if module_lib && lines > MODULE_LIB_LIMIT {
            found.push(format!(
                "{}: {lines} lines (a module's lib.rs at most {MODULE_LIB_LIMIT}): it wires the \
                 module; what it does goes in files of their own",
                source.path
            ));
        }
        match listed.get(&source.path) {
            Some(&before) if lines > before => found.push(format!(
                "{}: {lines} lines, {before} before: a long file doesn't grow, it's split",
                source.path
            )),
            Some(_) if lines <= LIMIT => {
                found.push(format!("{}: {lines} lines now: take it off {LISTED}", source.path))
            }
            // Shorter than listed: the list follows it down, so it can't grow back to the
            // old length unseen.
            Some(&before) if lines < before => found.push(format!(
                "{}: {lines} lines, listed at {before}: write {lines} in {LISTED}",
                source.path
            )),
            Some(_) => {}
            None if lines > LIMIT => found.push(format!(
                "{}: {lines} lines (at most {LIMIT}): split it by what its parts do",
                source.path
            )),
            None => {}
        }
    }
    for path in listed.keys().filter(|p| !sources.iter().any(|s| &s.path == *p)) {
        found.push(format!("{path}: gone: take it off {LISTED}"));
    }
    found
}

#[cfg(test)]
#[path = "../tests/unit/file_sizes.rs"]
mod tests;
