//! Where a chart is saved, as the module reaches it: the domain's port to the disk.

use std::path::Path;

/// A chart saved as a file.
pub trait ChartFiles: Send + Sync + std::fmt::Debug {
    /// `svg` written to `path`: as it is for an `.svg`, rasterized to PNG otherwise, whole or
    /// not at all. The file's name on success, why not otherwise.
    fn save(&self, path: &Path, svg: &str) -> Result<String, kernel::Failure>;
}

/// No disk (a pane before the module wired it): nothing saved.
#[derive(Debug, Default, Clone, Copy)]
pub struct Unwired;

impl ChartFiles for Unwired {
    fn save(&self, _: &Path, _: &str) -> Result<String, kernel::Failure> {
        Err(kernel::Failure::new(kernel::FailureKind::Missing).detail("no disk"))
    }
}
