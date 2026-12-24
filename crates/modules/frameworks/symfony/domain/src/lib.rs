//! The `fw-symfony` module's domain: its models and rules, pure (only `kernel`, `reactive` and the
//! common domains). It holds nothing yet: the module has no rule of its own apart from its views,
//! and one added later has its place and its bounds here.

use std::path::{Path, PathBuf};

/// What the module asks of the world outside it (the disk, programs): a port, answered by
/// the local system in its `infra/` (`fw_symfony_infra::Local`), by a fake in a test.
pub trait Outside: Send + Sync + std::fmt::Debug {
    /// PHP on this computer: the shell's, else where it usually is (`usual`).
    fn php(&self, usual: &[&str]) -> Option<PathBuf>;
    /// Whether `path` is a file.
    fn is_file(&self, path: &Path) -> bool;
    /// `path`'s text, or why it can't be read.
    fn read_text(&self, path: &Path) -> Result<String, kernel::Failure>;
    /// `text` written to `path`, its folder made first.
    fn write(&self, path: &Path, text: &str) -> Result<(), kernel::Failure>;
}
