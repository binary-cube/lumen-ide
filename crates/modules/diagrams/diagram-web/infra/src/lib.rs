//! The `diagram-web` module's infrastructure: draw.io's package downloaded, checked and
//! unpacked ([`package`]), and a diagram's file read (bounded), written whole, its stamp
//! read.

use std::io::Read;
use std::path::Path;
use std::time::SystemTime;

pub mod package;

/// `path`'s bytes, at most `most` + 1 (one more says it's longer); `None`: not there.
pub fn read_bounded(path: &Path, most: u64) -> std::io::Result<Option<Vec<u8>>> {
    let file = match std::fs::File::open(path) {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e),
    };
    let mut bytes = Vec::new();
    file.take(most.saturating_add(1)).read_to_end(&mut bytes)?;
    Ok(Some(bytes))
}

/// `text` written as the file, whole or not at all.
pub fn write(path: &Path, text: &str) -> std::io::Result<()> {
    files::write_atomic(path, text.as_bytes())
}

/// `bytes` written as the file, whole or not at all.
pub fn write_bytes(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    files::write_atomic(path, bytes)
}

/// Something is at `path`.
pub fn exists(path: &Path) -> bool {
    path.exists()
}

/// `path`'s size and modification time (`None`: not there, or not known).
pub fn stamp(path: &Path) -> Option<(u64, SystemTime)> {
    let meta = std::fs::metadata(path).ok()?;
    Some((meta.len(), meta.modified().ok()?))
}
