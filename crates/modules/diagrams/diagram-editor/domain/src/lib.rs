//! The `diagram-editor` module's domain: the port its file is reached through (read whole,
//! bounded; written whole).

use std::path::Path;

/// A diagram's file on the disk.
pub trait DiagramStore: Send + Sync + std::fmt::Debug {
    /// `path`'s size in bytes.
    fn size(&self, path: &Path) -> std::io::Result<u64>;
    /// `path`'s text.
    fn read_text(&self, path: &Path) -> std::io::Result<String>;
    /// `bytes` written as `path`, whole or not at all.
    fn write(&self, path: &Path, bytes: &[u8]) -> std::io::Result<()>;
}

/// No disk (a model before the module gave it one): nothing read, nothing written.
#[derive(Debug, Default)]
pub struct Unwired;

impl DiagramStore for Unwired {
    fn size(&self, _: &Path) -> std::io::Result<u64> {
        Err(std::io::Error::other("no disk"))
    }

    fn read_text(&self, _: &Path) -> std::io::Result<String> {
        Err(std::io::Error::other("no disk"))
    }

    fn write(&self, _: &Path, _: &[u8]) -> std::io::Result<()> {
        Err(std::io::Error::other("no disk"))
    }
}
