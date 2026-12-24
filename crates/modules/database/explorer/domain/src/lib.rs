//! The `database-explorer` module's domain: its models and rules, pure (only `kernel`, `reactive`
//! and the common domains). It holds nothing yet: the module has no rule of its own apart from its
//! views, and one added later has its place and its bounds here.

use std::path::Path;
use std::time::SystemTime;

/// What the module asks of the world outside it (the disk, programs): a port, answered by
/// the local system in its `infra/` (`database_explorer_infra::Local`), by a fake in a test.
pub trait Outside: Send + Sync + std::fmt::Debug {
    /// `path`'s size and modification time (`None`: not there, or not known).
    fn stamp(&self, path: &Path) -> Option<(u64, SystemTime)>;
    /// `path`'s size in bytes (`None`: not there).
    fn size(&self, path: &Path) -> Option<u64>;
    /// `path` removed (not there: done).
    fn remove(&self, path: &Path) -> std::io::Result<()>;
}
