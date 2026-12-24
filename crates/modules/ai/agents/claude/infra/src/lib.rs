//! The `agent-claude` module's infrastructure: the domain's port answered by the local disk
//! ([`Local`]): a record added at the end of a session's file.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::Path;

use kernel::{Failure, FailureKind};

/// The local disk, answering the module's port.
#[derive(Debug, Clone, Copy, Default)]
pub struct Local;

impl agent_claude_domain::Outside for Local {
    fn append_line(&self, file: &Path, record: &str) -> Result<(), Failure> {
        let meta = std::fs::symlink_metadata(file).map_err(|_| {
            Failure::new(FailureKind::Missing).detail("the session's file isn't there")
        })?;
        if !meta.is_file() {
            return Err(
                Failure::new(FailureKind::Invalid).detail("the session's file isn't a file")
            );
        }
        // Its last line ended (else the record starts a line of its own).
        let ended = {
            let mut f = File::open(file).map_err(other)?;
            let len = meta.len();
            len == 0 || {
                let mut last = [0u8; 1];
                f.seek(SeekFrom::Start(len - 1)).and_then(|_| f.read_exact(&mut last)).is_ok()
                    && last[0] == b'\n'
            }
        };
        let mut out = std::fs::OpenOptions::new().append(true).open(file).map_err(other)?;
        let lead = if ended { "" } else { "\n" };
        out.write_all(format!("{lead}{record}").as_bytes()).map_err(other)
    }
}

/// An error of the disk, its text as the system says it.
fn other(error: std::io::Error) -> Failure {
    Failure::new(FailureKind::Other).detail(error.to_string())
}
