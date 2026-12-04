//! The folders suggested while a path is typed: the local ones (read through the port), the
//! server's (from what the browsing listed).

use crate::LocalFolders;
use crate::paths::{folder_key, join};

/// Folders completing `typed` (a path being typed; `~` is the home folder): those in its
/// folder whose names start with what follows the last separator (hidden ones only when
/// asked for), sorted, at most 8 — none once it names one exactly. The folder's names are
/// read through `folders` (the domain's port).
pub fn local(typed: &str, folders: &dyn LocalFolders) -> Vec<String> {
    const MAX: usize = 8;
    let sep = std::path::MAIN_SEPARATOR;
    let expanded = match typed.strip_prefix('~') {
        Some(rest) => match folders.home() {
            Some(home) => format!("{}{rest}", home.display()),
            None => return Vec::new(),
        },
        None => typed.to_owned(),
    };
    if expanded.is_empty() {
        return Vec::new();
    }
    let (dir, prefix) = match expanded.rfind(['/', sep]) {
        Some(at) => (&expanded[..=at], &expanded[at + 1..]),
        None => return Vec::new(),
    };
    let Some(names) = folders.folders(dir) else { return Vec::new() };
    let lower = prefix.to_lowercase();
    let mut found: Vec<String> = names
        .into_iter()
        .filter(|name| name.to_lowercase().starts_with(&lower))
        .filter(|name| !name.starts_with('.') || prefix.starts_with('.'))
        .filter(|name| name != prefix)
        .map(|name| format!("{dir}{name}"))
        .collect();
    found.sort_by_key(|p| p.to_lowercase());
    found.truncate(MAX);
    found
}

/// A server path being typed (relative ones from `current`) split into the folder it's in
/// and the start of the name typed after it; nothing for an empty one.
pub fn typed_server_path(typed: &str, current: &str) -> Option<(String, String)> {
    if typed.is_empty() {
        return None;
    }
    let full = if typed.starts_with('/') { typed.to_owned() } else { join(current, typed) };
    let (dir, prefix) = full.rsplit_once('/')?;
    Some((folder_key(dir), prefix.to_owned()))
}

/// The folders of `dir` (`names`) completing `prefix`, like the local copy's: those starting
/// with it (any case; hidden ones only when asked for), sorted, at most 8, as full paths —
/// none once it names one exactly.
pub fn server_suggestions(dir: &str, prefix: &str, names: &[String]) -> Vec<String> {
    const MAX: usize = 8;
    let lower = prefix.to_lowercase();
    let mut found: Vec<String> = names
        .iter()
        .filter(|name| name.to_lowercase().starts_with(&lower))
        .filter(|name| !name.starts_with('.') || prefix.starts_with('.'))
        .filter(|name| name.as_str() != prefix)
        .map(|name| join(dir, name))
        .collect();
    found.sort_by_key(|p| p.to_lowercase());
    found.truncate(MAX);
    found
}
