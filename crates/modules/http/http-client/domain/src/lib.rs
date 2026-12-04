//! The `http-client` module's domain: which environment files are the user's own and kept out
//! of the repository ([`private_files`]), and the port the module's files are read and written
//! through ([`HttpFiles`]). Pure: the disk is the infrastructure's.

use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

pub mod private_files;

/// What a folder holds, as listed: each entry's path and name, whether it's a folder or a
/// link (never followed), when it last changed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub path: PathBuf,
    pub name: String,
    pub dir: bool,
    pub link: bool,
    pub modified: Option<SystemTime>,
}

fn no_disk() -> io::Error {
    io::Error::other("no disk")
}

/// The module's files as it reaches them: the requests' `.http`, the environments, a
/// response's body kept on disk.
pub trait HttpFiles: Send + Sync + std::fmt::Debug {
    /// `path`'s text (`None`: it can't be read).
    fn read_text(&self, path: &Path) -> Option<String>;
    /// `bytes` written to `path` whole or not at all, its folder made first.
    fn write(&self, path: &Path, bytes: &[u8]) -> std::io::Result<()>;
    /// The first `most` bytes of `path` (none when it can't be read).
    fn read_head(&self, path: &Path, most: usize) -> Vec<u8>;
    /// `root`'s `.gitignore` made to ignore the user's own environment files, when `root` is a
    /// repository. Whether it was changed.
    fn ignore_private(&self, root: &Path) -> bool;

    /// `path`'s text, or why it can't be read.
    fn load(&self, _path: &Path) -> io::Result<String> {
        Err(no_disk())
    }
    /// `path`'s bytes.
    fn read_bytes(&self, _path: &Path) -> io::Result<Vec<u8>> {
        Err(no_disk())
    }
    /// `path`'s size in bytes (0: not known).
    fn size(&self, _path: &Path) -> u64 {
        0
    }
    /// Something is at `path`.
    fn exists(&self, _path: &Path) -> bool {
        false
    }
    /// A folder is at `path`.
    fn is_dir(&self, _path: &Path) -> bool {
        false
    }
    /// A file is at `path`.
    fn is_file(&self, _path: &Path) -> bool {
        false
    }
    /// `path` absolute, its links resolved (`None`: not there).
    fn canonical(&self, _path: &Path) -> Option<PathBuf> {
        None
    }
    /// Folder `dir` made, with those above it.
    fn make_dir(&self, _dir: &Path) -> io::Result<()> {
        Err(no_disk())
    }
    /// What folder `dir` holds (none when it can't be read).
    fn list(&self, _dir: &Path) -> Vec<Entry> {
        Vec::new()
    }
    /// `from` copied as `to`.
    fn copy(&self, _from: &Path, _to: &Path) -> io::Result<()> {
        Err(no_disk())
    }
    /// `from` moved to `to`.
    fn rename(&self, _from: &Path, _to: &Path) -> io::Result<()> {
        Err(no_disk())
    }
    /// File `path` removed.
    fn remove(&self, _path: &Path) -> io::Result<()> {
        Err(no_disk())
    }
    /// `bytes` written to `path` whole, readable by the user only (a secret's file).
    fn write_private(&self, _path: &Path, _bytes: &[u8]) -> io::Result<()> {
        Err(no_disk())
    }
}

/// No disk (a model before the module wired it): nothing read, nothing written.
#[derive(Debug, Default, Clone, Copy)]
pub struct Unwired;

impl HttpFiles for Unwired {
    fn read_text(&self, _: &Path) -> Option<String> {
        None
    }

    fn write(&self, _: &Path, _: &[u8]) -> std::io::Result<()> {
        Err(no_disk())
    }

    fn read_head(&self, _: &Path, _: usize) -> Vec<u8> {
        Vec::new()
    }

    fn ignore_private(&self, _: &Path) -> bool {
        false
    }
}

/// The port as a model holds it: the files given by the module's wiring, or none yet.
#[derive(Debug, Clone)]
pub struct Files(pub std::sync::Arc<dyn HttpFiles>);

impl Default for Files {
    fn default() -> Self {
        Self(std::sync::Arc::new(Unwired))
    }
}

impl std::ops::Deref for Files {
    type Target = dyn HttpFiles;

    fn deref(&self) -> &Self::Target {
        self.0.as_ref()
    }
}
