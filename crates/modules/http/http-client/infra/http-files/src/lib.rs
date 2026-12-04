//! The HTTP client's files on the local disk, as its domain's port asks ([`HttpFiles`]): read,
//! written whole or not at all (through a temporary file renamed over it, its folder made
//! first), a response's head, the private environments kept out of the repository.

use std::path::Path;

use std::io;
use std::path::PathBuf;

use http_client_domain::private_files::with_ignored;
use http_client_domain::{Entry, HttpFiles};

/// The local disk.
#[derive(Debug, Default, Clone, Copy)]
pub struct LocalFiles;

impl HttpFiles for LocalFiles {
    fn read_text(&self, path: &Path) -> Option<String> {
        std::fs::read_to_string(path).ok()
    }

    fn write(&self, path: &Path, bytes: &[u8]) -> std::io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        files::write_atomic(path, bytes)
    }

    fn read_head(&self, path: &Path, most: usize) -> Vec<u8> {
        use std::io::Read;
        let mut out = Vec::new();
        if let Ok(file) = std::fs::File::open(path) {
            let _ = file.take(most as u64).read_to_end(&mut out);
        }
        out
    }

    fn ignore_private(&self, root: &Path) -> bool {
        if !root.join(".git").exists() {
            return false;
        }
        let path = root.join(".gitignore");
        let text = std::fs::read_to_string(&path).unwrap_or_default();
        with_ignored(&text).is_some_and(|text| files::write_atomic(&path, text.as_bytes()).is_ok())
    }

    fn load(&self, path: &Path) -> io::Result<String> {
        std::fs::read_to_string(path)
    }

    fn read_bytes(&self, path: &Path) -> io::Result<Vec<u8>> {
        std::fs::read(path)
    }

    fn size(&self, path: &Path) -> u64 {
        std::fs::metadata(path).map_or(0, |m| m.len())
    }

    fn exists(&self, path: &Path) -> bool {
        path.exists()
    }

    fn is_dir(&self, path: &Path) -> bool {
        path.is_dir()
    }

    fn is_file(&self, path: &Path) -> bool {
        path.is_file()
    }

    fn canonical(&self, path: &Path) -> Option<PathBuf> {
        path.canonicalize().ok()
    }

    fn make_dir(&self, dir: &Path) -> io::Result<()> {
        std::fs::create_dir_all(dir)
    }

    fn list(&self, dir: &Path) -> Vec<Entry> {
        let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
        entries
            .flatten()
            .filter_map(|e| {
                // Its own type, not a link's target's (a link back up never ends).
                let kind = e.file_type().ok()?;
                Some(Entry {
                    path: e.path(),
                    name: e.file_name().to_string_lossy().into_owned(),
                    dir: kind.is_dir(),
                    link: kind.is_symlink(),
                    modified: e.metadata().and_then(|m| m.modified()).ok(),
                })
            })
            .collect()
    }

    fn copy(&self, from: &Path, to: &Path) -> io::Result<()> {
        std::fs::copy(from, to).map(|_| ())
    }

    fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
        std::fs::rename(from, to)
    }

    fn remove(&self, path: &Path) -> io::Result<()> {
        std::fs::remove_file(path)
    }

    fn write_private(&self, path: &Path, bytes: &[u8]) -> io::Result<()> {
        files::write_private(path, bytes)
    }
}

#[cfg(test)]
#[path = "../tests/unit/lib.rs"]
mod tests;
