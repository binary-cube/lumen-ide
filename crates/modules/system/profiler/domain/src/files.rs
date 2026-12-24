//! A recording's file, by its name: `profile-<date>-<time>.json` (its moment in UTC), or
//! `-<n>` after it when two were made in the same second.

/// Whether `name` is a recording's.
pub fn is_recording(name: &str) -> bool {
    let Some(stamp) = name.strip_prefix("profile-").and_then(|r| r.strip_suffix(".json")) else {
        return false;
    };
    let (stamp, n) = match stamp.get(15..) {
        Some(rest) if !rest.is_empty() => (&stamp[..15], rest.strip_prefix('-')),
        _ => (stamp, Some("1")),
    };
    stamp.len() == 15
        && stamp
            .bytes()
            .enumerate()
            .all(|(i, b)| (i == 8 && b == b'-') || (i != 8 && b.is_ascii_digit()))
        && n.is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

/// The recordings listed at most (the newest).
pub const MOST: usize = 500;

/// A recording as listed: its file, when it was made, its size.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed {
    pub path: std::path::PathBuf,
    pub name: String,
    pub when: String,
    pub size: u64,
}

/// The recordings kept, as the module reaches them (the domain's port).
pub trait RecordingFiles: Send + Sync + std::fmt::Debug {
    /// The recordings in `folder`, the newest first, at most [`MOST`].
    fn list(&self, folder: &std::path::Path) -> Vec<Listed>;
    /// Recording `path`'s text, or why it can't be read.
    fn read(&self, path: &std::path::Path) -> Result<String, kernel::Failure>;
}

/// No disk (a view before the module wired it): nothing listed, nothing read.
#[derive(Debug, Default, Clone, Copy)]
pub struct Unwired;

impl RecordingFiles for Unwired {
    fn list(&self, _: &std::path::Path) -> Vec<Listed> {
        Vec::new()
    }

    fn read(&self, _: &std::path::Path) -> Result<String, kernel::Failure> {
        Err(kernel::Failure::new(kernel::FailureKind::Missing).detail("no disk"))
    }
}

#[cfg(test)]
#[path = "../tests/unit/files.rs"]
mod tests;
