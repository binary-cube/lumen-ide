//! The module's own port to the disk ([`Outside`]): what a changed path is, a folder's
//! entries. The files' texts come through the host's port; this is only what the index's feed
//! asks of paths it is told of.

use std::path::{Path, PathBuf};

/// An entry of a folder: its path, and whether it is a folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub path: PathBuf,
    pub dir: bool,
}

/// What the feed asks of the disk: a port, answered by the local system in the module's
/// `infra/` (`indexing_infra::Local`), by a fake in a test.
pub trait Outside: Send + Sync + std::fmt::Debug {
    /// `path` is a folder.
    fn is_dir(&self, path: &Path) -> bool;
    /// Something is at `path`.
    fn exists(&self, path: &Path) -> bool;
    /// What's in folder `dir` (none if it can't be read).
    fn entries(&self, dir: &Path) -> Vec<Entry>;
}
