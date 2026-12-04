//! The `path-marks` module's infrastructure: the marks' file kept in the project's own folder
//! (let through to version control), read back, and the project's files walked with their
//! sizes (for what each folder holds).

use std::path::Path;
use std::time::Instant;

/// `text` kept as `name` in the project's own folder under `root`, which lets `let_through`
/// through to version control (another module's line kept).
pub fn save(root: &Path, (name, let_through): (&str, &str), text: &str) -> std::io::Result<()> {
    let dir = kernel::paths::project_data(root);
    kernel::paths::make_project_dir(root, &dir)?;
    files::ignore::let_through(&dir, &[let_through])?;
    files::write_atomic_into(&dir.join(name), text.as_bytes())
}

/// `file`'s text (`None`: it can't be read).
pub fn read_text(file: &Path) -> Option<String> {
    std::fs::read_to_string(file).ok()
}

/// The files under `root` (relative, with `/`) and their sizes, the folders the search never
/// walks left out; the walk stops at `until`.
pub fn files_under(root: &Path, until: Instant) -> Vec<(String, u64)> {
    let mut found = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        if Instant::now() >= until {
            break;
        }
        let Ok(entries) = std::fs::read_dir(&dir) else { continue };
        for entry in entries.flatten() {
            let Ok(kind) = entry.file_type() else { continue };
            let name = entry.file_name();
            if kind.is_dir() && !workspace::search::skipped_dir(&name.to_string_lossy()) {
                stack.push(entry.path());
            } else if kind.is_file() {
                let path = entry.path();
                let Ok(relative) = path.strip_prefix(root) else { continue };
                let size = entry.metadata().map_or(0, |m| m.len());
                found.push((relative.to_string_lossy().replace('\\', "/"), size));
            }
        }
    }
    found
}
