//! The `agent-sessions` module's infrastructure: the files a project keeps of its sessions
//! (favorites, marks, folders) read and written whole.

use std::path::Path;

/// `file`'s text (empty: not there, or not readable).
pub(crate) fn read_text(file: &Path) -> String {
    std::fs::read_to_string(file).unwrap_or_default()
}

/// `text` written to `file` through a temporary file beside it, renamed over it.
pub(crate) fn write_whole(file: &Path, text: &str) -> std::io::Result<()> {
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir)?;
    }
    // One write at a time per project: one temporary name is enough.
    let temp = file.with_extension("json.tmp");
    std::fs::write(&temp, text)?;
    std::fs::rename(&temp, file).inspect_err(|_| {
        let _ = std::fs::remove_file(&temp);
    })
}

/// The local system, as the module's domain asks it ([`agent_sessions_domain::Outside`]).
#[derive(Debug, Default, Clone, Copy)]
pub struct Local;

impl agent_sessions_domain::Outside for Local {
    fn read_text(&self, file: &Path) -> String {
        read_text(file)
    }

    fn write_whole(&self, file: &Path, text: &str) -> std::io::Result<()> {
        write_whole(file, text)
    }
}
