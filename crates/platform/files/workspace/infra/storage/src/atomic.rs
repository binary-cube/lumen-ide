//! Atomic file writes.

use std::io;
use std::path::Path;

/// Writes `text` to `path` through a temporary file (synced) and a rename: a half-written
/// file (e.g. the app stopped abruptly, a power loss) never replaces a good one.
pub fn write_atomic(path: &Path, text: &str) -> io::Result<()> {
    files::write_atomic(path, text.as_bytes())
}

/// [`write_atomic`] for a file of the project at `root` (its data: the session, the recent
/// files), only while the project's folder is there: a project deleted while open isn't made
/// again by a late save.
pub fn write_project_file(root: &Path, path: &Path, text: &str) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        kernel::paths::make_project_dir(root, dir)?;
    }
    files::write_atomic_into(path, text.as_bytes())
}
