//! The `agent-sessions` module's domain: its models and rules, pure (only `kernel`, `reactive` and
//! the common domains). It holds nothing yet: the module has no rule of its own apart from its
//! views, and one added later has its place and its bounds here.

use std::path::Path;

/// What the module asks of the world outside it (the disk, programs): a port, answered by
/// the local system in its `infra/` (`agent_sessions_infra::Local`), by a fake in a test.
pub trait Outside: Send + Sync + std::fmt::Debug {
    /// `file`'s text (empty: not there, or not readable).
    fn read_text(&self, file: &Path) -> String;
    /// `text` written to `file` through a temporary file beside it, renamed over it.
    fn write_whole(&self, file: &Path, text: &str) -> std::io::Result<()>;
}
