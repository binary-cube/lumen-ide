//! A module's family (plan 104, variant B): its crate, its `domain/` and `infra/` beside it,
//! and what its group's modules share (`<group>/shared/<crate>`). A module takes from outside
//! its family only the host's shared zone (`architecture.toml`'s `[host_zone]`): the rest is
//! refused (plan 104z; shown at 104i), it goes into the family it belongs to. A store never
//! crosses modules: the contracts' crates never depend on `reactive`.

use std::collections::BTreeMap;

/// The crates whose types modules meet in (a store is never one of them).
const CONTRACTS: [&str; 2] = ["contracts", "workbench-model"];

/// The state's framework, internal to a module.
const STATE: &str = "reactive";

/// A crate as `check-deps` sees it: its folder (from `crates/`, with `/`) and its path
/// dependencies' names.
#[derive(Debug, Clone)]
pub struct Crate {
    pub folder: String,
    pub deps: Vec<String>,
}

/// The family a crate's folder is in: its module's folder (`modules/system/profiler`, also
/// for its `domain/` and `infra/`), its group's shared folder (`modules/http/shared`), or
/// none (not a module's).
pub fn family(folder: &str) -> Option<String> {
    let rest = folder.strip_prefix("modules/")?;
    let parts: Vec<&str> = rest.split('/').collect();
    if parts.len() >= 3 && parts[1] == "shared" {
        return Some(format!("modules/{}/shared", parts[0]));
    }
    // `<module>/domain`, `<module>/infra`, or a crate of several in them (`infra/<crate>`).
    let own = match parts.iter().rposition(|p| *p == "domain" || *p == "infra") {
        Some(at) if at >= 2 => &parts[..at],
        _ => &parts[..],
    };
    Some(format!("modules/{}", own.join("/")))
}

/// The group of a family (`modules/http/…` → `http`).
fn group(family: &str) -> &str {
    family.strip_prefix("modules/").and_then(|r| r.split('/').next()).unwrap_or_default()
}

/// What modules take from outside their family and the host's zone: one line each (refused).
pub fn warnings(crates: &BTreeMap<String, Crate>, host: &[String]) -> Vec<String> {
    let mut told = Vec::new();
    for (name, krate) in crates {
        let Some(own) = family(&krate.folder) else { continue };
        for dep in &krate.deps {
            let Some(used) = crates.get(dep) else { continue };
            let theirs = family(&used.folder);
            let in_family = theirs.as_deref() == Some(own.as_str())
                || theirs.as_deref() == Some(&format!("modules/{}/shared", group(&own)));
            // Another module's own crate: the layers refuse it (modules don't know each
            // other). Another family's domain, infra or group's shared crate: refused here.
            let another_module = theirs.as_deref() == Some(used.folder.as_str()) && !in_family;
            if in_family || another_module || host.iter().any(|h| h == dep) {
                continue;
            }
            told.push(format!(
                "{name} ({}) uses {dep} (crates/{}): neither its family's nor the host's \
                 ([host_zone]): it goes into its family",
                krate.folder, used.folder
            ));
        }
    }
    told
}

/// The modules missing a part of their family (plan 104, variant B, decided 2026-12-01: every
/// module has all three): a module's own crate (`modules`: their folders) without a crate in
/// its `domain/` or its `infra/`, one line each.
pub fn incomplete(crates: &BTreeMap<String, Crate>, modules: &[String]) -> Vec<String> {
    let mut told = Vec::new();
    for module in modules {
        for part in ["domain", "infra"] {
            let inside = format!("{module}/{part}");
            let has = crates
                .values()
                .any(|k| k.folder == inside || k.folder.starts_with(&format!("{inside}/")));
            if !has {
                told.push(format!(
                    "crates/{module} has no {part} crate: every module has its family's three \
                     (`cargo xtask new-module` makes them)"
                ));
            }
        }
    }
    told
}

/// What's refused: a contracts' crate depending on the state's framework.
pub fn violations(crates: &BTreeMap<String, Crate>) -> Vec<String> {
    CONTRACTS
        .iter()
        .filter(|c| crates.get(**c).is_some_and(|k| k.deps.iter().any(|d| d == STATE)))
        .map(|c| {
            format!("{c} may not depend on {STATE}: a store is a module's own, never in a contract")
        })
        .collect()
}

#[cfg(test)]
#[path = "../tests/unit/families.rs"]
mod tests;
