//! The `remote-projects` module's domain: server paths as it writes them ([`paths`]), the
//! folders suggested while one is typed ([`suggestions`]), and the port the local folders are
//! read through ([`LocalFolders`]). The protocols, the plan and the manifest are the shared
//! `remote`'s. Pure: the disk is the infrastructure's.

use std::path::PathBuf;

pub mod paths;
pub mod suggestions;

/// The local folders as the module reads them (to suggest one while a path is typed).
pub trait LocalFolders: Send + Sync + std::fmt::Debug {
    /// The user's home folder.
    fn home(&self) -> Option<PathBuf>;
    /// The names of the folders in `dir` (`None`: it can't be read).
    fn folders(&self, dir: &str) -> Option<Vec<String>>;
    /// `path` is a file.
    fn is_file(&self, path: &std::path::Path) -> bool;
    /// `path` is a folder.
    fn is_dir(&self, path: &std::path::Path) -> bool;
    /// Something is at `path`.
    fn exists(&self, path: &std::path::Path) -> bool;
}

/// No disk (a model before the module wired it): nothing suggested.
#[derive(Debug, Default, Clone, Copy)]
pub struct Unwired;

impl LocalFolders for Unwired {
    fn home(&self) -> Option<PathBuf> {
        None
    }

    fn folders(&self, _: &str) -> Option<Vec<String>> {
        None
    }

    fn is_file(&self, _: &std::path::Path) -> bool {
        false
    }

    fn is_dir(&self, _: &std::path::Path) -> bool {
        false
    }

    fn exists(&self, _: &std::path::Path) -> bool {
        false
    }
}

/// The port as a model holds it: the folders given by the module's wiring, or none yet.
#[derive(Debug, Clone)]
pub struct Folders(pub std::sync::Arc<dyn LocalFolders>);

impl Default for Folders {
    fn default() -> Self {
        Self(std::sync::Arc::new(Unwired))
    }
}
