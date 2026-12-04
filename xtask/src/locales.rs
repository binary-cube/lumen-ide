//! The texts' catalogs, wherever they are: the core's (`crates/kernel/i18n/locales`) and
//! each module's (`<module>/locales`, built in with `i18n::module_texts!`). `check-deps` reads
//! them all: a key the code names must be in one of them, each key is in only one, both
//! languages of a catalog have the same keys, and a module with a catalog builds it in.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use crate::conventions::locale_keys;

/// The core's catalogs' folder, from the workspace's root.
pub const CORE: &str = "crates/kernel/i18n/locales";

/// The languages every catalog has.
const LANGUAGES: [&str; 2] = ["en", "ro"];

/// A catalog's folder (from the workspace's root) and its keys in each language.
#[derive(Debug)]
pub struct Catalog {
    pub dir: String,
    pub keys: BTreeMap<&'static str, BTreeSet<String>>,
    /// Its crate builds it in (`i18n::module_texts!` in its `src/lib.rs`): always the core.
    pub built_in: bool,
}

/// Every catalog under `root`: the core's first, then the crates' `locales` folders.
pub fn catalogs(root: &Path) -> Vec<Catalog> {
    let mut dirs = vec![CORE.to_owned()];
    let mut walk = vec![root.join("crates")];
    while let Some(at) = walk.pop() {
        for entry in std::fs::read_dir(&at).into_iter().flatten().flatten() {
            let path = entry.path();
            if !path.is_dir() || path.file_name().is_some_and(|n| n == "target" || n == "src") {
                continue;
            }
            let relative =
                path.strip_prefix(root).unwrap_or(&path).to_string_lossy().replace('\\', "/");
            if path.file_name().is_some_and(|n| n == "locales") {
                if relative != CORE && path.join("en.toml").is_file() {
                    dirs.push(relative);
                }
            } else {
                walk.push(path);
            }
        }
    }
    dirs[1..].sort();
    dirs.into_iter()
        .map(|dir| {
            let keys = LANGUAGES
                .iter()
                .map(|lang| {
                    let text =
                        std::fs::read_to_string(root.join(&dir).join(format!("{lang}.toml")));
                    (*lang, locale_keys(&text.unwrap_or_default()))
                })
                .collect();
            let lib = root.join(&dir).join("../src/lib.rs");
            let built_in = dir == CORE
                || std::fs::read_to_string(lib).is_ok_and(|t| t.contains("i18n::module_texts!"));
            Catalog { dir, keys, built_in }
        })
        .collect()
}

/// The keys every catalog defines (in English: both have the same, checked below).
pub fn all_keys(catalogs: &[Catalog]) -> BTreeSet<String> {
    catalogs.iter().flat_map(|c| c.keys.get("en").into_iter().flatten().cloned()).collect()
}

/// What's wrong with the catalogs: a language missing keys of the other, a key in two
/// catalogs, a module's catalog not built in.
pub fn violations(catalogs: &[Catalog]) -> Vec<String> {
    let mut found = Vec::new();
    let mut owner: BTreeMap<&str, &str> = BTreeMap::new();
    for catalog in catalogs {
        let (Some(en), Some(ro)) = (catalog.keys.get("en"), catalog.keys.get("ro")) else {
            continue;
        };
        for key in en.symmetric_difference(ro) {
            found.push(format!("{}: `{key}` is in one language only", catalog.dir));
        }
        for key in en {
            if let Some(first) = owner.insert(key, &catalog.dir) {
                found.push(format!("{}: `{key}` is in {first} too", catalog.dir));
            }
        }
        if !catalog.built_in {
            found.push(format!(
                "{}: not built in: its crate's lib.rs needs `i18n::module_texts!();`",
                catalog.dir
            ));
        }
    }
    found
}

#[cfg(test)]
#[path = "../tests/unit/locales.rs"]
mod tests;
