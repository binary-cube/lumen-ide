//! The `project-tree` module's infrastructure: a file's bytes read (for what the tree
//! copies), a folder's last change read (what changed while the tree was away).

use std::path::Path;
use std::time::SystemTime;

/// `path`'s bytes.
pub fn read(path: &Path) -> std::io::Result<Vec<u8>> {
    std::fs::read(path)
}

/// When `path` last changed (`None`: gone, or not known).
pub fn modified(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path).and_then(|m| m.modified()).ok()
}
