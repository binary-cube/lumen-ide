//! The `indexing` module's infrastructure: the domain's port to the disk answered by the local
//! system ([`Local`]): what a changed path is, a folder's entries.

use std::path::Path;

use indexing_domain::disk::Entry;

/// The local disk, answering the module's port.
#[derive(Debug, Clone, Copy, Default)]
pub struct Local;

impl indexing_domain::disk::Outside for Local {
    fn is_dir(&self, path: &Path) -> bool {
        path.is_dir()
    }

    fn exists(&self, path: &Path) -> bool {
        path.exists()
    }

    fn entries(&self, dir: &Path) -> Vec<Entry> {
        let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
        entries
            .flatten()
            .filter_map(|e| Some(Entry { dir: e.file_type().ok()?.is_dir(), path: e.path() }))
            .collect()
    }
}
