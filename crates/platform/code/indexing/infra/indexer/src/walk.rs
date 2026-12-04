//! The project's files walked: every file under its root but the folders left out (the
//! skipped ones, unless the user marked them normal, and those the user excluded).

use std::path::{Path, PathBuf};

use workspace::search::skipped_dir;

use workspace::marks::PathMarks;

use crate::relative;

/// All files under `root`, excluding ignored directories.
pub(crate) fn walk(root: &Path, marks: &PathMarks) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else { continue };
        for entry in entries.flatten() {
            let name = entry.file_name();
            let Ok(kind) = entry.file_type() else { continue };
            let shown = relative(root, &entry.path());
            if marks.is_excluded(&shown) {
                continue;
            }
            if kind.is_dir() {
                if !skipped_dir(name.to_str().unwrap_or("")) || marks.is_normal(&shown) {
                    stack.push(entry.path());
                }
            } else if kind.is_file() {
                out.push(entry.path());
            }
        }
    }
    out
}
