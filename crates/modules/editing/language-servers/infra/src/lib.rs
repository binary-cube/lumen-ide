//! The `language-servers` module's infrastructure: the files and folders it keeps (the
//! user's servers, a licence key read once, the servers' own folders, the installed
//! versions), read, made, moved and removed.

use std::io;
use std::path::{Path, PathBuf};

/// `path`'s text.
pub(crate) fn read_text(path: &Path) -> io::Result<String> {
    std::fs::read_to_string(path)
}

/// `dir` made, with what's above it.
pub(crate) fn make_dir(dir: &Path) -> io::Result<()> {
    std::fs::create_dir_all(dir)
}

/// `dir` removed with what it holds (nothing there: done).
pub(crate) fn remove_tree(dir: &Path) -> io::Result<()> {
    if !dir.exists() {
        return Ok(());
    }
    std::fs::remove_dir_all(dir)
}

/// `dir` removed if it's empty.
pub(crate) fn remove_if_empty(dir: &Path) {
    let _ = std::fs::remove_dir(dir);
}

/// What's in `dir` (none if it can't be read).
pub(crate) fn entries(dir: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).collect()
}

pub use language_servers_domain::Moved;

/// Each folder of `from` moved into `to` (made if missing); one already there takes the
/// versions it lacks, one by one.
pub(crate) fn move_into(from: &Path, to: &Path) -> Vec<Moved> {
    entries(from)
        .into_iter()
        .map(|entry| {
            let Some(name) = entry.file_name() else {
                return (entry, to.to_path_buf(), Ok(()));
            };
            let target = to.join(name);
            let moved = std::fs::create_dir_all(to).and_then(|()| {
                if !target.exists() {
                    return std::fs::rename(&entry, &target);
                }
                for version in std::fs::read_dir(&entry)?.flatten() {
                    let into = target.join(version.file_name());
                    if !into.exists() {
                        std::fs::rename(version.path(), into)?;
                    }
                }
                Ok(())
            });
            (entry, target, moved)
        })
        .collect()
}

/// The local system, as the module's domain asks it ([`language_servers_domain::Outside`]).
#[derive(Debug, Default, Clone, Copy)]
pub struct Local;

impl language_servers_domain::Outside for Local {
    fn is_file(&self, path: &Path) -> bool {
        path.is_file()
    }

    fn is_dir(&self, path: &Path) -> bool {
        path.is_dir()
    }

    fn exists(&self, path: &Path) -> bool {
        path.exists()
    }

    fn read_text(&self, path: &Path) -> io::Result<String> {
        read_text(path)
    }

    fn make_dir(&self, dir: &Path) -> io::Result<()> {
        make_dir(dir)
    }

    fn remove_tree(&self, dir: &Path) -> io::Result<()> {
        remove_tree(dir)
    }

    fn remove_if_empty(&self, dir: &Path) {
        remove_if_empty(dir)
    }

    fn entries(&self, dir: &Path) -> Vec<PathBuf> {
        entries(dir)
    }

    fn move_into(&self, from: &Path, to: &Path) -> Vec<Moved> {
        move_into(from, to)
    }
}
