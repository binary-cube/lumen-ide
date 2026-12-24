//! The `path-marks` module's domain: what it asks of the disk (its port, [`MarksDisk`]): the
//! marks' file kept in the project's own folder and read back, the project's files walked with
//! their sizes. The marks themselves are the workspace's (`workspace::marks`).

use std::path::Path;
use std::time::Instant;

use kernel::Failure;

/// Where the marks are kept in the project's own folder: the file's name, and the line that
/// lets it through to version control.
#[derive(Debug, Clone, Copy)]
pub struct MarksFile<'a> {
    pub name: &'a str,
    pub let_through: &'a str,
}

/// What the module asks of the disk (a port: the local disk in `infra/`, a fake in a test).
pub trait MarksDisk: Send + Sync + std::fmt::Debug {
    /// `text` kept as `file`'s name in the project's own folder under `root`, which lets the
    /// file through to version control (another module's line kept).
    fn save(&self, root: &Path, file: MarksFile<'_>, text: &str) -> Result<(), Failure>;
    /// `file`'s text (`None`: it can't be read).
    fn read_text(&self, file: &Path) -> Option<String>;
    /// The files under `root` (relative, with `/`) and their sizes, the folders the search
    /// never walks left out; the walk stops at `until`.
    fn files_under(&self, root: &Path, until: Instant) -> Vec<(String, u64)>;
}
