//! Where a crate's folder is and what it's called (plans 103 and 105): `crates/` holds the
//! foundation (`kernel`), the shared capabilities (`platform`, each with its `domain/` and
//! `infra/`), the modules and the programs (`app`); a crate's folder is its package's name,
//! or that name without its group's prefix (`modules/languages/php` → `lang-php`), or, in a
//! family, its role (`platform/vcs/version-control/domain` → `version-control`): the folder
//! says the package and the package the folder.

/// The folders `crates/` holds, one per kind of thing.
pub const TOP: [&str; 4] = ["kernel", "platform", "modules", "app"];

/// The short prefixes a group's packages go by, beside the group's own name
/// (`lang-php` in `languages`).
const PREFIXES: &[(&str, &[&str])] = &[
    ("languages", &["lang"]),
    ("frameworks", &["fw"]),
    ("database", &["db", "data"]),
    ("agents", &["agent"]),
    ("viewers", &["viewer"]),
    ("appearance", &["theme", "themes"]),
];

/// A module's own crates beside it (plan 104, variant B), and a shared capability's (plan
/// 105): named by their role, whatever their package (`modules/system/profiler/domain` holds
/// `profiling`, `platform/vcs/version-control/domain` holds `version-control`).
const FAMILY: [&str; 2] = ["domain", "infra"];

/// Whether folder `folder` of group `group` may hold package `package`.
pub fn fits(group: &str, folder: &str, package: &str) -> bool {
    if package == folder {
        return true;
    }
    let own = PREFIXES.iter().find(|(g, _)| *g == group).map_or(&[][..], |(_, p)| *p);
    std::iter::once(group).chain(own.iter().copied()).any(|prefix| {
        package.strip_prefix(prefix).and_then(|r| r.strip_prefix('-')) == Some(folder)
    })
}

/// What breaks the rule: `crates` (the paths of the packages' folders from `crates/`, with
/// their names) and `top` (the folders `crates/` holds).
pub fn violations(crates: &[(String, String)], top: &[String]) -> Vec<String> {
    let mut found = Vec::new();
    for folder in top.iter().filter(|f| !TOP.contains(&f.as_str())) {
        found.push(format!(
            "crates/{folder}: not one of the top folders ({}): it goes in one of them",
            TOP.join(", ")
        ));
    }
    for (path, package) in crates {
        let mut parts = path.rsplit('/');
        let folder = parts.next().unwrap_or_default();
        let group = parts.next().unwrap_or_default();
        // `<module>/domain` (named by role), or `<module>/domain/<crate>` (by its package).
        let in_a_family = (path.starts_with("modules/") || path.starts_with("platform/"))
            && (FAMILY.contains(&folder) || (FAMILY.contains(&group) && folder == package));
        if !in_a_family && !fits(group, folder, package) {
            found.push(format!(
                "crates/{path}: holds `{package}`: the folder is its package's name, or that name \
                 without its group's prefix"
            ));
        }
    }
    found
}

#[cfg(test)]
#[path = "../tests/unit/crate_folders.rs"]
mod tests;
