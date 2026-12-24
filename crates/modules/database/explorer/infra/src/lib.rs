//! The `database-explorer` module's infrastructure: what it reads and removes on the disk
//! beside its drivers (a file's size and stamp, a password vault's file let go).

use std::path::Path;
use std::time::SystemTime;

/// `path`'s size and modification time (`None`: not there, or not known).
pub(crate) fn stamp(path: &Path) -> Option<(u64, SystemTime)> {
    let meta = std::fs::metadata(path).ok()?;
    Some((meta.len(), meta.modified().ok()?))
}

/// `path`'s size in bytes (`None`: not there).
pub(crate) fn size(path: &Path) -> Option<u64> {
    std::fs::metadata(path).ok().map(|m| m.len())
}

/// `path` removed (not there: done).
pub(crate) fn remove(path: &Path) -> std::io::Result<()> {
    match std::fs::remove_file(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        done => done,
    }
}

/// The local system, as the module's domain asks it ([`database_explorer_domain::Outside`]).
#[derive(Debug, Default, Clone, Copy)]
pub struct Local;

impl database_explorer_domain::Outside for Local {
    fn stamp(&self, path: &Path) -> Option<(u64, SystemTime)> {
        stamp(path)
    }

    fn size(&self, path: &Path) -> Option<u64> {
        size(path)
    }

    fn remove(&self, path: &Path) -> std::io::Result<()> {
        remove(path)
    }
}
