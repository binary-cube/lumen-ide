//! Linux: the browsers are the desktop entries opening web links in the XDG data folders'
//! `applications` (the user's first: an entry there hides the system's of the same name); the
//! default is the one `mimeapps.list` names (the user's configuration first). Compiled on
//! every system (it only reads files), used on Linux.

use std::path::{Path, PathBuf};

use browsers::picture::Picture;
use browsers::{Browser, BrowserFinder, Program, desktop};

/// The most desktop entries read in one folder (a folder past it is read that far).
const MOST_ENTRIES: usize = 4000;

/// The largest desktop entry read (bytes): larger ones aren't entries.
const LARGEST_ENTRY: u64 = 64 * 1024;

/// Finds the browsers among the desktop entries of `data` (each folder's `applications`) and
/// the default in the `mimeapps.list` files of `config`, then of `data`'s `applications`.
#[derive(Debug, Clone, Default)]
pub struct DesktopFinder {
    /// The data folders, the user's first (`$XDG_DATA_HOME`, then `$XDG_DATA_DIRS`).
    pub data: Vec<PathBuf>,
    /// The configuration folders, the user's first (`$XDG_CONFIG_HOME`, then
    /// `$XDG_CONFIG_DIRS`).
    pub config: Vec<PathBuf>,
}

impl DesktopFinder {
    /// The folders the XDG variables name, with their defaults; the applications installed
    /// apart (flatpak's exports) after them.
    pub fn from_environment() -> Self {
        let home = std::env::var_os("HOME").map(PathBuf::from);
        let list = |var: &str, default: &str| -> Vec<PathBuf> {
            let value = std::env::var(var).ok().filter(|v| !v.is_empty());
            value.as_deref().unwrap_or(default).split(':').map(PathBuf::from).collect()
        };
        let user = |var: &str, under_home: &str| {
            std::env::var_os(var)
                .map(PathBuf::from)
                .or_else(|| home.as_ref().map(|h| h.join(under_home)))
        };
        let mut data: Vec<PathBuf> = user("XDG_DATA_HOME", ".local/share").into_iter().collect();
        data.extend(list("XDG_DATA_DIRS", "/usr/local/share:/usr/share"));
        data.extend(home.as_ref().map(|h| h.join(".local/share/flatpak/exports/share")));
        data.push(PathBuf::from("/var/lib/flatpak/exports/share"));
        let mut config: Vec<PathBuf> = user("XDG_CONFIG_HOME", ".config").into_iter().collect();
        config.extend(list("XDG_CONFIG_DIRS", "/etc/xdg"));
        Self { data, config }
    }

    fn applications(&self) -> impl Iterator<Item = PathBuf> + '_ {
        self.data.iter().map(|d| d.join("applications"))
    }

    fn mimeapps(&self) -> impl Iterator<Item = PathBuf> + '_ {
        self.config
            .iter()
            .map(|c| c.join("mimeapps.list"))
            .chain(self.applications().map(|a| a.join("mimeapps.list")))
    }

    /// The default browser's desktop entry's file name, from the first list naming one.
    fn default_entry(&self) -> Option<String> {
        self.mimeapps()
            .filter_map(|path| std::fs::read_to_string(path).ok())
            .find_map(|text| desktop::default_browser(&text))
    }
}

impl BrowserFinder for DesktopFinder {
    fn installed(&self) -> Vec<Browser> {
        let default = self.default_entry();
        let mut seen = std::collections::HashSet::new();
        let mut found = Vec::new();
        for folder in self.applications() {
            for (id, path) in entries(&folder) {
                // The first folder's entry wins (the user's hides the system's).
                if !seen.insert(id.clone()) {
                    continue;
                }
                let Some(entry) = read_entry(&path) else { continue };
                if !entry.is_browser() {
                    continue;
                }
                let name = if entry.name.is_empty() { id.clone() } else { entry.name };
                found.push(Browser {
                    default: default.as_deref() == Some(id.as_str()),
                    id,
                    name,
                    program: Program::Command(entry.exec),
                });
            }
        }
        found
    }

    /// The icon its entry names, from the first folder having it (the best size first).
    fn picture(&self, browser: &Browser) -> Option<Picture> {
        let entry = self.applications().find_map(|folder| {
            let (_, path) = entries(&folder).into_iter().find(|(id, _)| *id == browser.id)?;
            read_entry(&path)
        })?;
        let files = entry.icon_files();
        // An absolute file stays itself joined to any folder.
        let places = files.iter().flat_map(|file| self.data.iter().map(move |d| d.join(file)));
        places.filter(|path| path.is_file()).find_map(|path| {
            // An SVG has its own size: drawn large enough, as wide as the rest at most.
            let drawn = image_decode::load_untrusted_for_width(&path, crate::ICON_SIDE, 8.0);
            crate::picture_of(&drawn.ok()?)
        })
    }

    fn stamp(&self) -> u64 {
        let watched: Vec<PathBuf> = self.applications().chain(self.mimeapps()).collect();
        crate::stamp_of(watched.iter().map(PathBuf::as_path))
    }
}

/// The desktop entries in `folder` and its folders one level down, each with its id (its
/// path under `folder`, `/` as `-`, as the specification names them).
fn entries(folder: &Path) -> Vec<(String, PathBuf)> {
    let mut found = Vec::new();
    let Ok(listing) = std::fs::read_dir(folder) else { return found };
    for item in listing.flatten().take(MOST_ENTRIES) {
        let path = item.path();
        let name = item.file_name().to_string_lossy().into_owned();
        let Ok(kind) = item.file_type() else { continue };
        if kind.is_dir() {
            let Ok(inner) = std::fs::read_dir(&path) else { continue };
            for item in inner.flatten().take(MOST_ENTRIES) {
                let file = item.file_name().to_string_lossy().into_owned();
                if file.ends_with(".desktop") {
                    found.push((format!("{name}-{file}"), item.path()));
                }
            }
        } else if name.ends_with(".desktop") {
            found.push((name, path));
        }
    }
    found
}

/// A desktop entry read, if it's small enough to be one.
fn read_entry(path: &Path) -> Option<desktop::DesktopEntry> {
    let size = std::fs::metadata(path).ok()?.len();
    if size > LARGEST_ENTRY {
        return None;
    }
    desktop::parse(&std::fs::read_to_string(path).ok()?)
}

#[cfg(test)]
#[path = "../tests/unit/linux.rs"]
mod tests;
