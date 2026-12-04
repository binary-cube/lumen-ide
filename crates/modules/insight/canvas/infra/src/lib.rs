//! The `canvas` module's infrastructure: the project's sources read from the local disk as its
//! domain's port asks ([`Sources`]): a file only, up to the workspace's largest source file,
//! counted on the module's disk row.

use std::path::Path;

use canvas_domain::Sources;

/// The local disk, counting what it reads on `disk` (the module's row in the Task Manager).
#[derive(Debug, Clone, Copy)]
pub struct LocalSources {
    pub disk: &'static workbench_model::DiskIo,
}

impl Sources for LocalSources {
    fn read(&self, path: &Path) -> Option<String> {
        std::fs::metadata(path)
            .ok()
            .filter(|m| m.is_file() && m.len() <= workspace::MAX_SOURCE_FILE)?;
        let text = std::fs::read_to_string(path).ok()?;
        self.disk.read(text.len() as u64);
        Some(text)
    }
}

#[cfg(test)]
#[path = "../tests/unit/lib.rs"]
mod tests;
