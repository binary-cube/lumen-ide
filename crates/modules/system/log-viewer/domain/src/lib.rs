//! The `log-viewer` module's domain: its models and rules, pure (only `kernel`, `reactive` and the
//! common domains). It holds nothing yet: the module has no rule of its own apart from its views,
//! and one added later has its place and its bounds here.

use std::path::{Path, PathBuf};

/// What the module asks of the world outside it (the disk, programs): a port, answered by
/// the local system in its `infra/` (`log_viewer_infra::Local`), by a fake in a test.
pub trait Outside: Send + Sync + std::fmt::Debug {
    /// The files in `path`'s folder: their names and paths (none if it can't be read).
    fn beside(&self, path: &Path) -> Vec<(String, PathBuf)>;
}
