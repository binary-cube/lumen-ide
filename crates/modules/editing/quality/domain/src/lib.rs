//! The `quality` module's domain: the port through which it reaches the world outside it
//! ([`Outside`]): a formatter's or a checker's program run, a formatted file written back, the
//! files it reads (the allowed list, a package's version) and the programs it finds.

use code_quality::{Invocation, ToolOutput};
use kernel::Failure;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// A run ended: the file's text it was given (if any), and what it printed.
#[derive(Debug)]
pub struct Ran {
    pub given: Option<String>,
    pub output: ToolOutput,
}

/// What the module asks of the world outside it: a port, answered by the local system in its
/// `infra/` (`quality_infra::Local`), by a fake in a test.
pub trait Outside: Send + Sync + std::fmt::Debug {
    /// `invocation` run in the project at `root`, for at most `timeout`.
    fn execute(
        &self,
        root: &Path,
        invocation: &Invocation,
        timeout: Duration,
    ) -> Result<Ran, Failure>;
    /// The most a run's output holds (bytes): an output this long was cut.
    fn output_most(&self) -> usize;
    /// `file` (relative to `root`) written as `text`.
    fn write_back(&self, root: &Path, file: &Path, text: &str) -> Result<(), Failure>;
    /// `text` kept in `path`, readable only by the user.
    fn write_private(&self, path: &Path, text: &str) -> Result<(), Failure>;
    /// `path`'s text (`None`: it can't be read).
    fn read_text(&self, path: &Path) -> Option<String>;
    /// `path` is a file.
    fn is_file(&self, path: &Path) -> bool;
    /// `name` found in `PATH`.
    fn which(&self, name: &str) -> Option<PathBuf>;
    /// `path` absolute, its links resolved (`None`: not there).
    fn canonical(&self, path: &Path) -> Option<PathBuf>;
}
