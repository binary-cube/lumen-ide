//! The `diagram-files` module's infrastructure: the project's diagrams folder listed
//! (bounded: depth, count, no links followed), diagrams and folders made in it, entries put
//! in the system's trash.

use std::io;
use std::path::{Path, PathBuf};

use diagram_files_domain::{DiagramDisk, Entry};

pub mod create;

/// A diagram's extension.
const EXTENSION: &str = "drawio";
/// How deep folders are listed, and how many entries at most.
const MAX_DEPTH: usize = 8;
const MAX_ENTRIES: usize = 5000;

/// `dir`'s folders and diagrams (folders first, each level by name, case aside); none if
/// it isn't there. Links aren't followed; at most so deep, so many.
pub fn list(dir: &Path) -> Vec<Entry> {
    fn walk(dir: &Path, depth: usize, out: &mut Vec<Entry>) {
        if depth >= MAX_DEPTH || out.len() >= MAX_ENTRIES {
            return;
        }
        let Ok(read) = std::fs::read_dir(dir) else { return };
        let mut here: Vec<(bool, String, PathBuf)> = read
            .filter_map(Result::ok)
            .filter_map(|e| {
                let kind = e.file_type().ok()?;
                let name = e.file_name().to_string_lossy().into_owned();
                if kind.is_symlink() || name.starts_with('.') {
                    return None;
                }
                let diagram = kind.is_file()
                    && Path::new(&name)
                        .extension()
                        .is_some_and(|x| x.eq_ignore_ascii_case(EXTENSION));
                (kind.is_dir() || diagram).then(|| (kind.is_dir(), name, e.path()))
            })
            .collect();
        here.sort_by_cached_key(|(is_dir, name, _)| (!*is_dir, name.to_lowercase()));
        for (is_dir, name, path) in here {
            if out.len() >= MAX_ENTRIES {
                return;
            }
            out.push(Entry { path: path.clone(), name, depth, is_dir });
            if is_dir {
                walk(&path, depth + 1, out);
            }
        }
    }
    let mut out = Vec::new();
    walk(dir, 0, &mut out);
    out
}

/// The local disk.
#[derive(Debug, Default)]
pub struct LocalDiagrams;

impl DiagramDisk for LocalDiagrams {
    fn list(&self, dir: &Path) -> Vec<Entry> {
        list(dir)
    }

    fn new_diagram(&self, root: &Path, dir: &Path) -> io::Result<PathBuf> {
        create::new_diagram(root, dir)
    }

    fn new_folder(&self, root: &Path, dir: &Path) -> io::Result<PathBuf> {
        create::new_folder(root, dir)
    }

    fn trash(&self, path: &Path) -> io::Result<()> {
        fs_local::move_to_trash(&[path.to_path_buf()])
    }
}
