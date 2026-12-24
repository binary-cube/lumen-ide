//! The remote projects' local side, as the module's domain's port asks ([`LocalFolders`]):
//! the user's home folder, a folder's folders; and the module's own files (its connections,
//! the approvals, the manifest and the outbox kept with the project), read and written.

use std::io;
use std::path::{Path, PathBuf};

use remote_projects_domain::LocalFolders;

/// The local disk.
#[derive(Debug, Default, Clone, Copy)]
pub struct LocalDisk;

impl LocalFolders for LocalDisk {
    fn home(&self) -> Option<PathBuf> {
        dirs::home_dir()
    }

    fn folders(&self, dir: &str) -> Option<Vec<String>> {
        let entries = std::fs::read_dir(dir).ok()?;
        let folders = entries
            .flatten()
            .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        Some(folders)
    }

    fn is_file(&self, path: &Path) -> bool {
        path.is_file()
    }

    fn is_dir(&self, path: &Path) -> bool {
        path.is_dir()
    }

    fn exists(&self, path: &Path) -> bool {
        path.exists()
    }
}

/// `path`'s text (`None`: it can't be read).
pub fn read_text(path: &Path) -> Option<String> {
    std::fs::read_to_string(path).ok()
}

/// `bytes` written as `path`, whole or not at all.
pub fn write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    files::write_atomic(path, bytes)
}

/// `bytes` written as `path`, a file of the project at `root` (its data), whole or not at
/// all — only while the project's folder is there: a late write never makes it again.
pub fn write_in_project((root, path): (&Path, &Path), bytes: &[u8]) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        kernel::paths::make_project_dir(root, dir)?;
    }
    files::write_atomic_into(path, bytes)
}

/// `bytes` written as `path`, whole, readable by the user only.
pub fn write_private(path: &Path, bytes: &[u8]) -> io::Result<()> {
    files::write_private(path, bytes)
}

/// Folder `dir` made, with those above it.
pub fn make_dir(dir: &Path) -> io::Result<()> {
    std::fs::create_dir_all(dir)
}

/// File `path` removed.
pub fn remove(path: &Path) -> io::Result<()> {
    std::fs::remove_file(path)
}

/// Something is at `path`.
pub fn exists(path: &Path) -> bool {
    path.exists()
}

/// File `name` of the user's config folder (`None`: there's none).
pub fn config_file(name: &str) -> Option<PathBuf> {
    files::places::config_file(name)
}

/// What folder `dir` holds: each entry's name and whether it's a folder (a link: its
/// target's kind); none when it can't be read.
pub fn entries(dir: &Path) -> Vec<(String, bool)> {
    let Ok(read) = std::fs::read_dir(dir) else { return Vec::new() };
    read.flatten()
        .filter_map(|entry| {
            let meta = std::fs::metadata(entry.path()).ok()?;
            Some((entry.file_name().to_string_lossy().into_owned(), meta.is_dir()))
        })
        .collect()
}

/// `path` opened to be read through.
pub fn reader(path: &Path) -> io::Result<impl io::Read> {
    std::fs::File::open(path).map(io::BufReader::new)
}
