//! The `agent-claude` module's domain: the port through which it writes to Claude Code's files
//! ([`Outside`]). What it reads of them is `agent-files`' (bounded listings and reads).

use kernel::Failure;
use std::path::Path;

/// What the module asks of the disk: a port, answered by the local system in its `infra/`
/// (`agent_claude_infra::Local`), by a fake in a test.
pub trait Outside: Send + Sync + std::fmt::Debug {
    /// `record` added at the end of `file` (only an existing one, a file itself — never a
    /// link), on a line of its own.
    fn append_line(&self, file: &Path, record: &str) -> Result<(), Failure>;
}
