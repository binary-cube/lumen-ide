//! The local files a document shows or writes: an image's modification time and size, a
//! diagram exported from it written — the module's port to the disk ([`Local`]).

use std::path::Path;
use std::time::SystemTime;

/// The local disk, answering the preview's port.
#[derive(Debug, Clone, Copy, Default)]
pub struct Local;

impl markdown_files::Outside for Local {
    fn modified(&self, path: &Path) -> Option<SystemTime> {
        std::fs::metadata(path).and_then(|m| m.modified()).ok()
    }

    fn size(&self, path: &Path) -> u64 {
        std::fs::metadata(path).map_or(0, |m| m.len())
    }

    fn write(&self, path: &Path, bytes: &[u8]) -> Result<(), kernel::Failure> {
        Ok(std::fs::write(path, bytes)?)
    }

    fn exists(&self, path: &Path) -> bool {
        path.exists()
    }
}
