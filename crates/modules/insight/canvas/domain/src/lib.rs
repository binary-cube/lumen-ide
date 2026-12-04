//! The `canvas` module's domain: the port its graph reads the project's sources through
//! ([`Sources`]). The graph itself is the shared code intelligence's (`code_intelligence`),
//! built over this port.

use std::path::Path;

/// A project's source files as the graph reads them.
pub trait Sources: Send + Sync {
    /// File `path`'s text (absolute), if it's a file not too big to read (`None` otherwise).
    fn read(&self, path: &Path) -> Option<String>;
}

/// No disk (a model before the module wired it): nothing read.
#[derive(Debug, Default, Clone, Copy)]
pub struct Unwired;

impl Sources for Unwired {
    fn read(&self, _: &Path) -> Option<String> {
        None
    }
}
