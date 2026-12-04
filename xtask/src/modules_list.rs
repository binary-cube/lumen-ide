//! The modules built into the app (`modules.toml`, at the workspace's root) and the app's
//! side written from that list by `cargo xtask modules`:
//!
//! - in `crates/app/app/Cargo.toml`, each module an optional dependency (so a feature of the app,
//!   named after its package) and the `default` feature turning them all on: a build
//!   without one (`--no-default-features --features …`) leaves it out entirely;
//! - `crates/app/app/src/builtin_modules.rs`, their registration in the list's order, each
//!   under its feature.
//!
//! `check-deps` writes both in memory and says when what's on disk differs: the list is the
//! one place a module is added or taken out.

use std::path::Path;

/// The domain's clippy rules (its purity), copied into every domain: a module's, a shared
/// capability's, the foundation's pure crates.
pub const DOMAIN_CLIPPY: &str = "clippy-domain.toml";
/// The infrastructure's clippy rules (its threads on pools), copied into every shared
/// capability's `infra/`.
pub const INFRA_CLIPPY: &str = "clippy-infra.toml";

/// The list's file, from the workspace's root.
pub const LIST: &str = "modules.toml";
/// The app's manifest and the registration written, from the workspace's root.
pub const MANIFEST: &str = "crates/app/app/Cargo.toml";
pub const REGISTRATION: &str = "crates/app/app/src/builtin_modules.rs";

/// Where the written blocks start and end in the app's manifest.
const DEPS_START: &str =
    "# The modules: written by `cargo xtask modules` from modules.toml (change it there).";
const DEPS_END: &str = "# (the modules' end)";
const FEATURES_START: &str =
    "# Every module built (written by `cargo xtask modules` from modules.toml).";
const FEATURES_END: &str = "# (the default's end)";

/// A module of the list: its crate, the expressions giving its modules (one unit value, or
/// the calls of a crate bringing several), why it's where it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub package: String,
    /// A unit value (`lang_php::PhpModule`).
    pub entry: Option<String>,
    /// Calls giving several (`icon_packs::modules()`).
    pub entries: Vec<String>,
    pub note: Option<String>,
    /// It has texts of its own (`i18n::module_texts!`, its `locales/`): the registration
    /// names them, so that they're linked in.
    pub texts: bool,
    /// The folder of modules it lives in (`crates/modules/<group>/…`): the group the
    /// settings list it under.
    pub group: String,
}

impl Entry {
    /// Its crate's name in Rust (`lang_php`): the target its log lines carry.
    fn lib(&self) -> String {
        self.package.replace('-', "_")
    }
}

/// The list read from `text`.
pub fn parse(text: &str) -> Result<Vec<Entry>, String> {
    let table: toml::Table = text.parse().map_err(|e| format!("{LIST}: {e}"))?;
    let modules = table.get("module").and_then(|m| m.as_array()).ok_or("no [[module]]")?;
    modules
        .iter()
        .map(|module| {
            let field = |name: &str| module.get(name).and_then(|v| v.as_str()).map(str::to_owned);
            let package = field("package").ok_or("a module without its package")?;
            let entries: Vec<String> = module
                .get("entries")
                .and_then(|v| v.as_array())
                .into_iter()
                .flatten()
                .filter_map(|v| v.as_str().map(str::to_owned))
                .collect();
            let entry = field("entry");
            if entry.is_none() == entries.is_empty() {
                return Err(format!("{package}: one `entry` or some `entries`"));
            }
            Ok(Entry {
                package,
                entry,
                entries,
                note: field("note"),
                texts: false,
                group: String::new(),
            })
        })
        .collect()
}

/// The registration (`builtin_modules.rs`) of `entries`, in their order.
pub fn registration(entries: &[Entry]) -> String {
    let mut out = String::from(
        "//! The modules built into the app, registered in `modules.toml`'s order: written by\n\
         //! `cargo xtask modules` from that list (change it there, never here). Each is a\n\
         //! feature of the app, all on by default: a build without one leaves it out.\n\
         \n\
         use extensions::ModuleRegistry;\n\
         \n\
         use crate::modules::add;\n\
         \n\
         /// Every module built, registered.\n\
         pub(crate) fn register(registry: &mut ModuleRegistry) {\n\
         \x20   // Used even in a build with no module.\n\
         \x20   let _ = (&registry, add);\n",
    );
    for entry in entries {
        if let Some(note) = &entry.note {
            out.push_str(&format!("    // {note}\n"));
        }
        let feature = format!("    #[cfg(feature = \"{}\")]\n", entry.package);
        let lib = entry.lib();
        if let Some(value) = &entry.entry {
            out.push_str(&feature);
            let group = &entry.group;
            out.push_str(&format!(
                "    add(registry, Box::new({value}), (\"{lib}\", \"{group}\"));\n"
            ));
        }
        for call in &entry.entries {
            out.push_str(&feature);
            out.push_str(&format!(
                "    for module in {call} {{\n        add(registry, Box::new(module), (\"{lib}\", \"{}\"));\n    }}\n",
                entry.group
            ));
        }
        if entry.texts {
            out.push_str(&feature);
            out.push_str(&format!("    std::hint::black_box({lib}::module_texts());\n"));
        }
    }
    out.push_str("}\n");
    out
}

/// The app's manifest `manifest` with its written blocks made from `entries`: a module's
/// dependency line kept as it is elsewhere in `[dependencies]` is moved into the block.
pub fn manifest(manifest: &str, entries: &[Entry]) -> Result<String, String> {
    let packages: Vec<&str> = entries.iter().map(|e| e.package.as_str()).collect();
    let is_module_line = |line: &str| {
        let name = line.split(['.', '=', ' ']).next().unwrap_or_default();
        packages.contains(&name)
    };
    let mut out: Vec<String> = Vec::new();
    let mut section = String::new();
    let mut skipping: Option<&str> = None;
    for line in manifest.lines() {
        if let Some(end) = skipping {
            if line == end {
                skipping = None;
            }
            continue;
        }
        if line == DEPS_START {
            skipping = Some(DEPS_END);
            continue;
        }
        if line == FEATURES_START {
            skipping = Some(FEATURES_END);
            continue;
        }
        if line.starts_with('[') {
            section = line.to_owned();
            out.push(line.to_owned());
            match line {
                "[dependencies]" => {
                    out.push(DEPS_START.to_owned());
                    out.extend(
                        packages
                            .iter()
                            .map(|p| format!("{p} = {{ workspace = true, optional = true }}")),
                    );
                    out.push(DEPS_END.to_owned());
                }
                "[features]" => {
                    out.push(FEATURES_START.to_owned());
                    out.push("default = [".to_owned());
                    out.extend(packages.iter().map(|p| format!("    \"{p}\",")));
                    out.push("]".to_owned());
                    out.push(FEATURES_END.to_owned());
                }
                _ => {}
            }
            continue;
        }
        if section == "[dependencies]" && is_module_line(line) {
            continue;
        }
        out.push(line.to_owned());
    }
    if !out.iter().any(|l| l == "[features]") {
        return Err(format!("{MANIFEST}: no [features]"));
    }
    Ok(out.join("\n") + "\n")
}

/// Package `package`'s folder, as the workspace's dependencies name it
/// (`lang-php = { path = "crates/modules/languages/php" }`).
fn folder<'a>(workspace: &'a str, package: &str) -> Option<&'a str> {
    let value = workspace.lines().find_map(|l| {
        let (name, value) = l.split_once('=')?;
        (name.trim() == package).then_some(value)
    })?;
    value.split_once("path")?.1.split('"').nth(1)
}

/// The folder of modules `dir` lives in (`crates/modules/languages/php` → `languages`).
fn group_of(dir: &str) -> Option<&str> {
    let rest = dir.strip_prefix("crates/modules/")?;
    rest.split('/').next().filter(|g| !g.is_empty() && rest.contains('/'))
}

/// What `cargo xtask modules` writes, made from the list on disk: (path, text) pairs.
fn written(root: &Path) -> Result<Vec<(String, String)>, String> {
    let list = std::fs::read_to_string(root.join(LIST)).map_err(|e| format!("{LIST}: {e}"))?;
    let mut entries = parse(&list)?;
    let workspace =
        std::fs::read_to_string(root.join("Cargo.toml")).map_err(|e| format!("Cargo.toml: {e}"))?;
    for entry in &mut entries {
        let dir = folder(&workspace, &entry.package);
        entry.texts = dir.is_some_and(|dir| root.join(dir).join("locales/en.toml").is_file());
        entry.group = dir.and_then(group_of).unwrap_or_default().to_owned();
    }
    let app =
        std::fs::read_to_string(root.join(MANIFEST)).map_err(|e| format!("{MANIFEST}: {e}"))?;
    let mut files = vec![
        (MANIFEST.to_owned(), manifest(&app, &entries)?),
        (REGISTRATION.to_owned(), registration(&entries)),
    ];
    // A module's own domain is as pure as the domain: clippy reads the nearest clippy.toml,
    // so each gets the domain's, the same text (plan 104, variant B).
    let pure = std::fs::read_to_string(root.join(DOMAIN_CLIPPY))
        .map_err(|e| format!("{DOMAIN_CLIPPY}: {e}"))?;
    // Every module's, listed in `modules.toml` or not (one left out still builds and is
    // checked): one domain crate there, or several under it — the file at `domain/` covers
    // them all.
    for dir in domain_folders(root).into_iter().chain(capability_folders(root, "domain")) {
        files.push((format!("{dir}/clippy.toml"), pure.clone()));
    }
    for dir in pure_foundation(root) {
        files.push((format!("{dir}/clippy.toml"), pure.clone()));
    }
    // A shared capability's adapters keep the infrastructure's rules (plan 105).
    let infra = std::fs::read_to_string(root.join(INFRA_CLIPPY))
        .map_err(|e| format!("{INFRA_CLIPPY}: {e}"))?;
    for dir in capability_folders(root, "infra") {
        files.push((format!("{dir}/clippy.toml"), infra.clone()));
    }
    Ok(files)
}

/// The shared capabilities' `role` folders (`crates/platform/<group>/<capability>/domain`),
/// sorted.
fn capability_folders(root: &Path, role: &str) -> Vec<String> {
    let mut found = Vec::new();
    for group in children(&root.join("crates/platform")) {
        for capability in children(&group) {
            let folder = capability.join(role);
            if folder.is_dir()
                && let Ok(relative) = folder.strip_prefix(root)
            {
                found.push(relative.to_string_lossy().replace('\\', "/"));
            }
        }
    }
    found.sort();
    found
}

/// The foundation's pure crates (`crates/kernel/*` but the kernel itself, which makes the
/// pools and may run threads), sorted.
fn pure_foundation(root: &Path) -> Vec<String> {
    let mut found: Vec<String> = children(&root.join("crates/kernel"))
        .into_iter()
        .filter(|dir| dir.join("Cargo.toml").is_file() && !dir.ends_with("kernel"))
        .filter_map(|dir| {
            dir.strip_prefix(root).ok().map(|r| r.to_string_lossy().replace('\\', "/"))
        })
        .collect();
    found.sort();
    found
}

/// The folders right under `dir` (links never followed).
fn children(dir: &Path) -> Vec<std::path::PathBuf> {
    let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
    entries
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .map(|e| e.path())
        .collect()
}

/// How deep under `crates/modules` a module's `domain/` is looked for (`<group>/<module>/
/// domain`, a family's `<group>/<kind>/<module>/domain`).
const DOMAIN_DEPTH: usize = 4;

/// The `domain/` folders of the modules (paths from the workspace's root, with `/`),
/// sorted; links are never followed.
fn domain_folders(root: &Path) -> Vec<String> {
    let mut found = Vec::new();
    let mut next = vec![(root.join("crates/modules"), 0)];
    while let Some((dir, depth)) = next.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else { continue };
        for entry in entries.flatten() {
            let Ok(kind) = entry.file_type() else { continue };
            if !kind.is_dir() {
                continue;
            }
            let path = entry.path();
            if entry.file_name() == "domain" && depth >= 1 {
                if let Ok(relative) = path.strip_prefix(root) {
                    found.push(relative.to_string_lossy().replace('\\', "/"));
                }
            } else if depth + 1 < DOMAIN_DEPTH && entry.file_name() != "target" {
                next.push((path, depth + 1));
            }
        }
    }
    found.sort();
    found
}

/// Writes the app's side from the list.
pub fn generate(root: &Path) -> Result<String, String> {
    let mut changed = Vec::new();
    for (path, text) in written(root)? {
        let at = root.join(&path);
        if std::fs::read_to_string(&at).ok().as_deref() != Some(text.as_str()) {
            std::fs::write(&at, text).map_err(|e| format!("{path}: {e}"))?;
            changed.push(path);
        }
    }
    Ok(if changed.is_empty() {
        "up to date".into()
    } else {
        format!("wrote {}", changed.join(", "))
    })
}

/// The file `on_disk` says what `made` says, whatever the checkout's line endings (CRLF on
/// Windows).
pub fn same_text(on_disk: &str, made: &str) -> bool {
    on_disk.replace("\r\n", "\n") == made
}

/// The app's side that differs from what the list makes (`check-deps`).
pub fn stale(root: &Path) -> Vec<String> {
    match written(root) {
        Err(e) => vec![e],
        Ok(files) => files
            .into_iter()
            .filter(|(path, text)| {
                std::fs::read_to_string(root.join(path)).ok().is_none_or(|t| !same_text(&t, text))
            })
            .map(|(path, _)| format!("{path}: not as {LIST} makes it: run `cargo xtask modules`"))
            .collect(),
    }
}

#[cfg(test)]
#[path = "../tests/unit/modules_list.rs"]
mod tests;
