//! The `path-marks` module's infrastructure: the marks' file kept in the project's own folder
//! (let through to version control), read back, and the project's files walked with their
//! sizes (for what each folder holds).

use std::path::Path;
use std::time::Instant;

use path_marks_domain::{MarksDisk, MarksFile};

/// The local disk.
#[derive(Debug, Default, Clone, Copy)]
pub struct LocalMarks;

impl MarksDisk for LocalMarks {
    fn save(&self, root: &Path, file: MarksFile<'_>, text: &str) -> Result<(), kernel::Failure> {
        save(root, file, text).map_err(kernel::Failure::from)
    }

    fn read_text(&self, file: &Path) -> Option<String> {
        std::fs::read_to_string(file).ok()
    }

    fn files_under(&self, root: &Path, until: Instant) -> Vec<(String, u64)> {
        files_under(root, until)
    }
}

/// `text` kept as `name` in the project's own folder under `root`, which lets `let_through`
/// through to version control (another module's line kept).
fn save(
    root: &Path,
    MarksFile { name, let_through }: MarksFile<'_>,
    text: &str,
) -> std::io::Result<()> {
    let dir = kernel::paths::project_data(root);
    kernel::paths::make_project_dir(root, &dir)?;
    files::ignore::let_through(&dir, &[let_through])?;
    files::write_atomic_into(&dir.join(name), text.as_bytes())
}

/// The files under `root` (relative, with `/`) and their sizes, the folders the search never
/// walks left out; the walk stops at `until`.
fn files_under(root: &Path, until: Instant) -> Vec<(String, u64)> {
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
