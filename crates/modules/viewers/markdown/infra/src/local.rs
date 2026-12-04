//! The local files a document shows or writes: an image's modification time and size, a
//! diagram exported from it written.

use std::path::Path;
use std::time::SystemTime;

/// `path`'s modification time (`None`: not there, or not known).
pub fn modified(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path).and_then(|m| m.modified()).ok()
}

/// `path`'s size in bytes (0: not known).
pub fn size(path: &Path) -> u64 {
    std::fs::metadata(path).map_or(0, |m| m.len())
}

/// `bytes` written as `path`.
pub fn write(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    std::fs::write(path, bytes)
}
