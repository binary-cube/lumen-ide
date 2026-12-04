//! A module's anatomy (plan 104 §7f): its use cases (`src/application/`) orchestrate and do no
//! I/O, and never reach into its views. A file there that names `crate::views`, or the disk
//! (`std::fs`), or starts a process (`std::process`), is refused: the I/O goes behind a port in
//! the module's `domain/`, implemented in its `infra/`; what a model and a view share lives in
//! the model's side.

use crate::app_sources::Source;

/// What a use case may not name, and why.
const REFUSED: [(&str, &str); 4] = [
    ("crate::views", "a model never reaches into the views (what both use lives beside the model)"),
    (
        "crate::view::",
        "a model never reaches into the views (what both use lives beside the model)",
    ),
    ("std::fs", "the disk goes behind a port in the module's domain, implemented in its infra"),
    (
        "std::process",
        "a process goes behind a port in the module's domain, implemented in its infra",
    ),
];

/// What breaks the rule in `sources` (paths from `crates/`).
pub fn violations(sources: &[Source]) -> Vec<String> {
    let mut found = Vec::new();
    for source in sources.iter().filter(|s| is_use_case(&s.path)) {
        for (n, line) in source.text.lines().enumerate() {
            let code = line.split("//").next().unwrap_or_default();
            for (name, why) in REFUSED {
                if code.contains(name) {
                    found.push(format!("{}:{}: `{name}` in a use case: {why}", source.path, n + 1));
                }
            }
        }
    }
    found
}

/// A module's use case: a file under its own crate's `src/application/` (its tests aside).
fn is_use_case(path: &str) -> bool {
    path.starts_with("modules/") && path.contains("/src/application/") && !path.contains("/tests/")
}

#[cfg(test)]
#[path = "../tests/unit/anatomy.rs"]
mod tests;
