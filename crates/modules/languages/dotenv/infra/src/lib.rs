//! The `lang-dotenv` module's infrastructure: the project's files walked (their stamps, the
//! libraries' and the excluded folders left out, none too big to be code), a file's text, a
//! folder's `.env` files read.

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use workspace::marks::PathMarks;

/// `path`'s text (`None`: it can't be read).
pub fn read_text(path: &Path) -> Option<String> {
    std::fs::read_to_string(path).ok()
}

/// The files in `folder` (not its folders) no bigger than `most` bytes, and their texts.
pub fn files_in(folder: &Path, most: u64) -> Vec<(PathBuf, String)> {
    std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
        .filter(|e| e.metadata().is_ok_and(|m| m.len() <= most))
        .filter_map(|e| {
            let path = e.path();
            let text = std::fs::read_to_string(&path).ok()?;
            Some((path, text))
        })
        .collect()
}

/// A file's stamp: its length and when it was changed.
pub type Stamp = (u64, Option<SystemTime>);

/// The project's files under `root` (with their stamps): not in folders never listed, not the
/// libraries', none too big to be code; at most the search's limit.
pub fn project_files(root: &Path, marks: &PathMarks) -> Vec<(PathBuf, Stamp)> {
    let mut walk = Walk { root, marks, found: Vec::new() };
    walk.folder(root);
    walk.found
}

/// A walk of the project: where it starts, what's excluded, what it found.
struct Walk<'a> {
    root: &'a Path,
    marks: &'a PathMarks,
    found: Vec<(PathBuf, Stamp)>,
}

impl Walk<'_> {
    fn folder(&mut self, dir: &Path) {
        let Ok(entries) = std::fs::read_dir(dir) else { return };
        for entry in entries.flatten() {
            if self.found.len() >= workspace::search::FILE_LIMIT {
                return;
            }
            let path = entry.path();
            let Ok(kind) = entry.file_type() else { continue };
            let relative = path.strip_prefix(self.root).unwrap_or(&path);
            if kernel::in_dependencies_or_git(relative)
                || self.marks.is_excluded(&relative.to_string_lossy().replace('\\', "/"))
            {
                continue;
            }
            if kind.is_dir() {
                if !workspace::search::skipped_dir(&entry.file_name().to_string_lossy()) {
                    self.folder(&path);
                }
            } else if let Ok(meta) = entry.metadata()
                && meta.len() <= workspace::MAX_SOURCE_FILE
            {
                self.found.push((path, (meta.len(), meta.modified().ok())));
            }
        }
    }
}
