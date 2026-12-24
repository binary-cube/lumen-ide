//! The `vcs-git` module's domain: the port its working tree is read through ([`WorkingTree`]:
//! a file's real path, its text, its size and date), beside the shared `version_control` (the repository's port,
//! the changes, the merges). Pure: the disk is the infrastructure's.

use std::path::{Path, PathBuf};

/// The working tree's files as the module reads them (outside the repository's own port).
pub trait WorkingTree: Send + Sync + std::fmt::Debug {
    /// `path`'s real spelling (links followed), if it's there.
    fn real_path(&self, path: &Path) -> Option<PathBuf>;
    /// `path`'s text (`None`: it can't be read).
    fn read(&self, path: &Path) -> Option<String>;
    /// `path`'s size in bytes (`None`: it isn't there).
    fn size(&self, path: &Path) -> Option<u64>;
    /// When `path` last changed (`None`: it isn't there, or it's not known).
    fn modified(&self, _path: &Path) -> Option<std::time::SystemTime> {
        None
    }
    /// Something is at `path` (a file or a folder).
    fn exists(&self, path: &Path) -> bool {
        self.size(path).is_some()
    }
}

/// No disk (a model before the module wired it): nothing there.
#[derive(Debug, Default, Clone, Copy)]
pub struct Unwired;

impl WorkingTree for Unwired {
    fn real_path(&self, _: &Path) -> Option<PathBuf> {
        None
    }

    fn read(&self, _: &Path) -> Option<String> {
        None
    }

    fn size(&self, _: &Path) -> Option<u64> {
        None
    }
}

/// The port as a model holds it: the tree given by the module's wiring, or none yet.
#[derive(Debug, Clone)]
pub struct Tree(pub std::sync::Arc<dyn WorkingTree>);

impl Default for Tree {
    fn default() -> Self {
        Self(std::sync::Arc::new(Unwired))
    }
}

impl std::ops::Deref for Tree {
    type Target = dyn WorkingTree;

    fn deref(&self) -> &Self::Target {
        self.0.as_ref()
    }
}
