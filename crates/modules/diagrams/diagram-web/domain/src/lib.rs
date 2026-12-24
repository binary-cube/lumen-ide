//! The `diagram-web` module's domain: its rules, pure (only `kernel`, `reactive` and the common
//! domains), and the port through which it reaches the disk ([`Outside`]).

use kernel::Failure;
use std::path::Path;
use std::time::SystemTime;

/// What the module asks of the disk: a port, answered by the local system in its `infra/`
/// (`diagram_web_infra::Local`), by a fake in a test.
pub trait Outside: Send + Sync + std::fmt::Debug {
    /// `path`'s bytes, at most `most` + 1 (one more says it's longer); `None`: not there.
    fn read_bounded(&self, path: &Path, most: u64) -> Result<Option<Vec<u8>>, Failure>;
    /// `bytes` written as the file, whole or not at all.
    fn write(&self, path: &Path, bytes: &[u8]) -> Result<(), Failure>;
    /// Something is at `path`.
    fn exists(&self, path: &Path) -> bool;
    /// `path`'s size and modification time (`None`: not there, or not known).
    fn stamp(&self, path: &Path) -> Option<(u64, SystemTime)>;
}
