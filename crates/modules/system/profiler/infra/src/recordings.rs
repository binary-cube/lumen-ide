//! The recordings kept (the app's data folder, `profiles/`), listed: files named as a
//! recording is, the newest first, at most [`MOST`]; each with when it was made, in the
//! user's zone. Read on a worker, never on the interface's thread.

use std::path::Path;
use std::time::SystemTime;

use profiling::files::RecordingFiles;
pub use profiling::files::{Listed, MOST};

/// The recordings on the local disk.
#[derive(Debug, Default, Clone, Copy)]
pub struct LocalRecordings;

impl RecordingFiles for LocalRecordings {
    fn list(&self, folder: &Path) -> Vec<Listed> {
        listed(folder)
    }

    fn read(&self, path: &Path) -> Result<String, kernel::Failure> {
        std::fs::read_to_string(path).map_err(kernel::Failure::from)
    }
}

/// The recordings in `folder`, the newest first, at most [`MOST`] (files only, named as a
/// recording is).
pub fn listed(folder: &Path) -> Vec<Listed> {
    let Ok(entries) = std::fs::read_dir(folder) else { return Vec::new() };
    let mut rows: Vec<(SystemTime, Listed)> = entries
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().into_string().ok()?;
            if !profiling::is_recording(&name) {
                return None;
            }
            let meta = e.metadata().ok().filter(std::fs::Metadata::is_file)?;
            let modified = meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);
            let when = when_made(&name);
            Some((modified, Listed { path: e.path(), name, when, size: meta.len() }))
        })
        .collect();
    rows.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.name.cmp(&a.1.name)));
    rows.into_iter().take(MOST).map(|(_, l)| l).collect()
}

/// When a recording was made, from its name (its moment in UTC) in the user's zone; empty
/// for a name without one.
pub fn when_made(name: &str) -> String {
    let stamp = name.trim_start_matches("profile-").get(..15).unwrap_or_default();
    chrono::NaiveDateTime::parse_from_str(stamp, "%Y%m%d-%H%M%S").map_or_else(
        |_| String::new(),
        |at| at.and_utc().with_timezone(&chrono::Local).format("%Y-%m-%d %H:%M:%S").to_string(),
    )
}

#[cfg(test)]
#[path = "../tests/unit/recordings.rs"]
mod tests;
