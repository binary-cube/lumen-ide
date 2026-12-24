//! The Markdown preview's port to the disk ([`Outside`]): what a document asks of the local
//! files it shows or writes, answered by the local system in the module's `infra/`
//! (`web_fetch::local::Local`), by a fake in a test.

use kernel::Failure;
use std::path::Path;
use std::time::SystemTime;

/// What a document asks of the local files: a port.
pub trait Outside: Send + Sync + std::fmt::Debug {
    /// `path`'s modification time (`None`: not there, or not known).
    fn modified(&self, path: &Path) -> Option<SystemTime>;
    /// `path`'s size in bytes (0: not known).
    fn size(&self, path: &Path) -> u64;
    /// `bytes` written as `path`.
    fn write(&self, path: &Path, bytes: &[u8]) -> Result<(), Failure>;
    /// Something is at `path`.
    fn exists(&self, path: &Path) -> bool;
}
