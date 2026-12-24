//! The `lang-dotenv` module's domain: its models and rules, pure (only `kernel`, `reactive` and the
//! common domains). It holds nothing yet: the module has no rule of its own apart from its views,
//! and one added later has its place and its bounds here.

use std::path::{Path, PathBuf};
use std::time::SystemTime;
use workspace::marks::PathMarks;

/// A file's stamp: its length and when it was changed.
pub type Stamp = (u64, Option<SystemTime>);

/// What the module asks of the world outside it (the disk, programs): a port, answered by
/// the local system in its `infra/` (`lang_dotenv_infra::Local`), by a fake in a test.
pub trait Outside: Send + Sync + std::fmt::Debug {
    /// `path`'s text (`None`: it can't be read).
    fn read_text(&self, path: &Path) -> Option<String>;
    /// The files in `folder` (not its folders) no bigger than `most` bytes, and their texts.
    fn files_in(&self, folder: &Path, most: u64) -> Vec<(PathBuf, String)>;
    /// The project's files under `root` (with their stamps): not in folders never listed, not the
    /// libraries', none too big to be code; at most the search's limit.
    fn project_files(&self, root: &Path, marks: &PathMarks) -> Vec<(PathBuf, Stamp)>;
    /// Something is at `path`.
    fn exists(&self, path: &Path) -> bool;
}
