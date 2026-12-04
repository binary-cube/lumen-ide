//! The `diagram-files` module's domain: the project's diagrams folder as listed (its
//! entries), what's done to it (a diagram or a folder made, an entry put in the trash) and
//! the port the disk is reached through.

use std::io;
use std::path::{Path, PathBuf};

/// The folder in the project's own folder where diagrams are kept.
pub const FOLDER: &str = "diagrams";

/// An entry listed: a folder or a diagram, at its depth.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub path: PathBuf,
    pub name: String,
    pub depth: usize,
    pub is_dir: bool,
}

/// What's asked of the disk: in the project at `root`, a diagram or a folder made in
/// `dir`; an entry put in the system's trash.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Job {
    NewDiagram { root: PathBuf, dir: PathBuf },
    NewFolder { root: PathBuf, dir: PathBuf },
    Trash(PathBuf),
}

/// What the disk did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Done {
    Made { path: PathBuf, folder: bool },
    Trashed(PathBuf),
    Failed(String),
}

/// The disk as the module reaches it.
pub trait DiagramDisk: Send + Sync + std::fmt::Debug {
    /// `dir`'s folders and diagrams (folders first, each level by name); none if it isn't
    /// there.
    fn list(&self, dir: &Path) -> Vec<Entry>;
    /// A new, empty diagram in `dir` (in the project at `root`): its path.
    fn new_diagram(&self, root: &Path, dir: &Path) -> io::Result<PathBuf>;
    /// A new folder in `dir` (in the project at `root`): its path.
    fn new_folder(&self, root: &Path, dir: &Path) -> io::Result<PathBuf>;
    /// `path` put in the system's trash.
    fn trash(&self, path: &Path) -> io::Result<()>;

    /// `job` done.
    fn run(&self, job: &Job) -> Done {
        let made = |made: io::Result<PathBuf>, folder| match made {
            Ok(path) => Done::Made { path, folder },
            Err(e) => Done::Failed(e.to_string()),
        };
        match job {
            Job::NewDiagram { root, dir } => made(self.new_diagram(root, dir), false),
            Job::NewFolder { root, dir } => made(self.new_folder(root, dir), true),
            Job::Trash(path) => match self.trash(path) {
                Ok(()) => Done::Trashed(path.clone()),
                Err(e) => Done::Failed(e.to_string()),
            },
        }
    }
}

/// No disk (a model before the module gave it one): nothing listed, nothing made.
#[derive(Debug, Default)]
pub struct Unwired;

impl DiagramDisk for Unwired {
    fn list(&self, _: &Path) -> Vec<Entry> {
        Vec::new()
    }

    fn new_diagram(&self, _: &Path, _: &Path) -> io::Result<PathBuf> {
        Err(io::Error::other("no disk"))
    }

    fn new_folder(&self, _: &Path, _: &Path) -> io::Result<PathBuf> {
        Err(io::Error::other("no disk"))
    }

    fn trash(&self, _: &Path) -> io::Result<()> {
        Err(io::Error::other("no disk"))
    }
}
