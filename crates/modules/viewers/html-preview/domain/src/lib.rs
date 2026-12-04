//! The `html-preview` module's domain, pure: which files are pages ([`is_page`]), a page as
//! its folder and its entry, the file's name as an address in that folder ([`page_of`]), and
//! what's chosen for a page ([`Choices`]: its engine, its scripts).

use std::path::{Path, PathBuf};

/// The files that are pages, by their extension (lowercase, without the dot).
pub const PAGES: [&str; 3] = ["html", "htm", "xhtml"];

/// `path` is a page (by its extension, any case).
pub fn is_page(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| PAGES.iter().any(|p| p.eq_ignore_ascii_case(e)))
}

/// A page as it's served: its folder, and its file's name as an address in it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Page {
    pub root: PathBuf,
    /// The file's name, its characters past the plain ones escaped (`%20` for a space).
    pub entry: String,
}

/// `path` as a page: served from `project` when it's in it (what it links to above its own
/// folder, `../css/site.css`, found as a browser opening the file finds it), else from its own
/// folder; its entry the rest of its path, each part escaped (`None`: no folder, or a name that
/// isn't text).
pub fn page_of(path: &Path, project: Option<&Path>) -> Option<Page> {
    if let Some(project) = project
        && let Ok(rest) = path.strip_prefix(project)
    {
        let parts: Option<Vec<String>> =
            rest.components().map(|c| c.as_os_str().to_str().map(escaped)).collect();
        let parts = parts?;
        if !parts.is_empty() {
            return Some(Page { root: project.to_path_buf(), entry: parts.join("/") });
        }
    }
    let root = path.parent()?.to_path_buf();
    let name = path.file_name()?.to_str()?;
    Some(Page { root, entry: escaped(name) })
}

/// `name` with every byte but the plain ones (letters, digits, `-._~`) as `%XX`.
fn escaped(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    for byte in name.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            out.push(char::from(byte));
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

/// The engine chosen for a page.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum EngineChoice {
    /// The app's own while it's there, else the system's.
    #[default]
    Default,
    /// The app's own.
    Own,
    /// The system's.
    System,
}

/// What's chosen for a page: its engine, whether its scripts run (they do, as in a browser,
/// until turned off).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Choices {
    pub engine: EngineChoice,
    pub scripts: bool,
}

impl Default for Choices {
    fn default() -> Self {
        Self { engine: EngineChoice::Default, scripts: true }
    }
}

#[cfg(test)]
#[path = "../tests/unit/lib.rs"]
mod tests;
