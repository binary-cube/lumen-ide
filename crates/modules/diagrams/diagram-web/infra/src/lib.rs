//! The `diagram-web` module's infrastructure: draw.io's package downloaded, checked and
//! unpacked ([`package`]), and a diagram's file read (bounded), written whole, its stamp
//! read: the domain's port ([`Local`]).

use std::io::Read;
use std::path::Path;
use std::time::SystemTime;

pub mod package;

/// The local disk, answering the module's port.
#[derive(Debug, Clone, Copy, Default)]
pub struct Local;

impl diagram_web_domain::Outside for Local {
    fn read_bounded(&self, path: &Path, most: u64) -> Result<Option<Vec<u8>>, kernel::Failure> {
        Ok(read_bounded(path, most)?)
    }

    fn write(&self, path: &Path, bytes: &[u8]) -> Result<(), kernel::Failure> {
        Ok(files::write_atomic(path, bytes)?)
    }

    fn exists(&self, path: &Path) -> bool {
        path.exists()
    }

    fn stamp(&self, path: &Path) -> Option<(u64, SystemTime)> {
        let meta = std::fs::metadata(path).ok()?;
        Some((meta.len(), meta.modified().ok()?))
    }
}

/// `path`'s bytes, at most `most` + 1 (one more says it's longer); `None`: not there.
fn read_bounded(path: &Path, most: u64) -> std::io::Result<Option<Vec<u8>>> {
    let file = match std::fs::File::open(path) {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e),
    };
    let mut bytes = Vec::new();
    file.take(most.saturating_add(1)).read_to_end(&mut bytes)?;
    Ok(Some(bytes))
}
