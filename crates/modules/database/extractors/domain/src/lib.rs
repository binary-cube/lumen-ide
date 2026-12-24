//! The `data-extractors` module's domain: its models and rules, pure (only `kernel`, `reactive` and
//! the common domains). It holds nothing yet: the module has no rule of its own apart from its
//! views, and one added later has its place and its bounds here.

use std::path::{Path, PathBuf};

/// What the module asks of the world outside it (the disk, programs): a port, answered by
/// the local system in its `infra/` (`data_extractors_infra::Local`), by a fake in a test.
pub trait Outside: Send + Sync + std::fmt::Debug {
    /// `files` (name, text) written into `dir` (made if missing), those already there left as
    /// they are: the files written.
    fn write_new(&self, dir: &Path, files: &[(&str, &str)]) -> std::io::Result<Vec<PathBuf>>;
    /// Something is at `path`.
    fn exists(&self, path: &Path) -> bool;
}
