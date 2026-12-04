//! A module's files are reached only through what it contributes (plan 105h): no file of
//! `crates/` outside a module's family — the platform, the kernel, the app, another module;
//! its sources or its tests — names a path into that module's folder, nor walks the modules'
//! folder itself. What a module brings as data (a server's description, its texts) reaches
//! the others through the load (`ctx.contribute`, `Loaded::all`); a test that needs it asks
//! the load too, or brings data written for itself. Only the tools (`xtask`) read the tree.

use std::path::Path;

/// A file of a crate under `crates/`: its path (from the workspace, with `/`), the family its
/// crate belongs to (`crates/modules/languages/php`; `None` outside the modules), and the
/// places its relative paths name, resolved where they are on disk.
#[derive(Debug, Clone)]
pub struct File {
    pub path: String,
    pub family: Option<String>,
    pub names: Vec<String>,
}

/// Every `.rs` file of every crate under `root/crates` (sources and tests), with its crate.
pub fn read(root: &Path) -> Vec<File> {
    let mut found = Vec::new();
    walk(root, &root.join("crates"), None, &mut found);
    found.sort_by(|a, b| a.path.cmp(&b.path));
    found
}

fn walk(root: &Path, dir: &Path, owner: Option<&str>, found: &mut Vec<File>) {
    let here = relative(root, dir);
    let owner = if dir.join("Cargo.toml").is_file() { Some(here.as_str()) } else { owner };
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name();
        if path.is_dir() {
            if name != "target" && !name.to_string_lossy().starts_with('.') {
                walk(root, &path, owner, found);
            }
            continue;
        }
        let Some(crate_dir) = owner else { continue };
        if path.extension().is_none_or(|e| e != "rs") {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(&path) else { continue };
        let names = named(root, (&relative(root, &path), crate_dir), &text);
        let family = crate_dir
            .strip_prefix("crates/")
            .and_then(crate::families::family)
            .map(|f| format!("crates/{f}"));
        found.push(File { path: relative(root, &path), family, names });
    }
}

fn relative(root: &Path, path: &Path) -> String {
    path.strip_prefix(root).unwrap_or(path).to_string_lossy().replace('\\', "/")
}

/// `path` (with `/`) with its `.` and `..` resolved.
fn normal(path: &str) -> String {
    let mut out: Vec<&str> = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                out.pop();
            }
            other => out.push(other),
        }
    }
    out.join("/")
}

/// The relative paths a text names: string literals starting with `../` (or `/../`, a
/// manifest's folder joined before it; `{}/../`, the same through `format!`).
fn relative_paths(text: &str) -> impl Iterator<Item = &str> {
    text.split('"').skip(1).step_by(2).filter_map(|literal| {
        let path = literal.strip_prefix("{}").unwrap_or(literal);
        let path = path.strip_prefix('/').unwrap_or(path);
        path.starts_with("../").then_some(path)
    })
}

/// The module's family a path under `crates/modules/` is in (its first two folders, or three
/// for an agent's), or `Some("")` for the modules' folder itself.
fn module_of(target: &str) -> Option<String> {
    if target == "crates/modules" {
        return Some(String::new());
    }
    target.strip_prefix("crates/").filter(|t| t.starts_with("modules/"))?;
    let folder = target.strip_prefix("crates/")?;
    crate::families::family(folder).map(|f| format!("crates/{f}"))
}

/// The places `text` (file `path` of the crate in `crate_dir`) names by relative paths: each
/// resolved against the file's folder (`include_str!`) or its crate's (a manifest's folder
/// joined before it), wherever it is on disk.
fn named(root: &Path, (path, crate_dir): (&str, &str), text: &str) -> Vec<String> {
    let dir = path.rsplit_once('/').map_or("", |(dir, _)| dir);
    relative_paths(text)
        .filter_map(|relative| {
            [dir, crate_dir]
                .into_iter()
                .map(|base| normal(&format!("{base}/{relative}")))
                .find(|target| root.join(target.split('{').next().unwrap_or(target)).exists())
        })
        .collect()
}

/// Whether family `own` may name a place of family `theirs`: its own, or its group's shared
/// crates (`crates/modules/<group>/shared`).
fn may_name(own: Option<&str>, theirs: &str) -> bool {
    let Some(own) = own else { return false };
    if theirs.is_empty() {
        return false;
    }
    let group = |family: &str| family.split('/').nth(2).map(str::to_owned);
    theirs == own
        || theirs.starts_with(&format!("{own}/"))
        || (theirs.ends_with("/shared") && group(theirs) == group(own))
}

/// What breaks the rule among `files`, one line each.
pub fn violations(files: &[File]) -> Vec<String> {
    let mut found = Vec::new();
    for file in files {
        for target in &file.names {
            let Some(theirs) = module_of(target) else { continue };
            if may_name(file.family.as_deref(), &theirs) {
                continue;
            }
            let whose = if theirs.is_empty() { "the modules' folder".to_owned() } else { theirs };
            found.push(format!(
                "{}: names a path into {whose} ({target}): a module's data reaches others \
                 through what it contributes (plan 105h)",
                file.path
            ));
        }
    }
    found.sort();
    found.dedup();
    found
}

#[cfg(test)]
#[path = "../tests/unit/module_files.rs"]
mod tests;
