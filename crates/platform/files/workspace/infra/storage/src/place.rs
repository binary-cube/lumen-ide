//! Where a store keeps its files ([`Place`]): in a project's data (`<root>/<project dir>/…`),
//! written only while the project is there, or in a folder of the user's (made as needed).
//! One value for every store, so none decides on its own how a project's folder is made.

use std::io;
use std::path::{Path, PathBuf};

/// A file or a folder a store keeps, and whose it is.
#[derive(Debug, Clone)]
pub struct Place {
    /// The project it belongs to; `None`: the user's (config, data) or a test's.
    root: Option<PathBuf>,
    path: PathBuf,
}

impl Place {
    /// `relative` in the data of the project at `root`.
    pub fn in_project(root: &Path, relative: &str) -> Self {
        Self::of_project(root, kernel::paths::project_data(root).join(relative))
    }

    /// `path`, inside the project at `root`.
    pub fn of_project(root: &Path, path: PathBuf) -> Self {
        Self { root: Some(root.to_path_buf()), path }
    }

    /// `path`, nobody's project (the user's folders, a test's).
    pub fn at(path: PathBuf) -> Self {
        Self { root: None, path }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// `name` under it (a folder's file).
    pub fn join(&self, name: &str) -> Self {
        Self { root: self.root.clone(), path: self.path.join(name) }
    }

    /// It made as a folder (a project's only while the project is there).
    pub fn make_dir(&self) -> io::Result<()> {
        match &self.root {
            Some(root) => kernel::paths::make_project_dir(root, &self.path),
            None => std::fs::create_dir_all(&self.path),
        }
    }

    /// `text` written as it, whole or not at all, its folder made as [`Self::make_dir`] does.
    pub fn write(&self, text: &str) -> io::Result<()> {
        match &self.root {
            Some(root) => crate::write_project_file(root, &self.path, text),
            None => crate::write_atomic(&self.path, text),
        }
    }
}

impl AsRef<Path> for Place {
    fn as_ref(&self) -> &Path {
        &self.path
    }
}
