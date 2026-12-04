//! The `diagram-editor` module's infrastructure: a diagram's file read and written whole on
//! the local disk (its domain's [`DiagramStore`]).

use std::path::Path;

use diagram_editor_domain::DiagramStore;

/// The local disk.
#[derive(Debug, Default)]
pub struct LocalDiagram;

impl DiagramStore for LocalDiagram {
    fn size(&self, path: &Path) -> std::io::Result<u64> {
        Ok(std::fs::metadata(path)?.len())
    }

    fn read_text(&self, path: &Path) -> std::io::Result<String> {
        std::fs::read_to_string(path)
    }

    fn write(&self, path: &Path, bytes: &[u8]) -> std::io::Result<()> {
        files::write_atomic(path, bytes)
    }
}
