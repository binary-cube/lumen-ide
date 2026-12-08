//! A folder's files of one kind read with limits (a folder anyone's project may fill): at most
//! so many, in their names' order, none longer than asked, links to elsewhere left out; one
//! file read the same way (a file someone gave).

use std::path::{Path, PathBuf};

/// A file as read: its text, or why not (it's longer than asked, or not text).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Read {
    Text(String),
    TooLong,
    NotText,
}

/// The files of `dir` with `extension` (sorted by name, at most `most`; none if it isn't
/// there; a symbolic link isn't followed), each read unless it's longer than `longest` bytes.
pub fn files_of(
    dir: &Path,
    (extension, most, longest): (&str, usize, usize),
) -> Vec<(PathBuf, Read)> {
    let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut paths: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == extension))
        .collect();
    paths.sort();
    paths.truncate(most);
    paths
        .into_iter()
        .map(|path| {
            let read = file(&path, longest);
            (path, read)
        })
        .collect()
}

/// File `path` read unless it's longer than `longest` bytes (one that can't be read, or isn't
/// UTF-8: not text).
pub fn file(path: &Path, longest: usize) -> Read {
    match std::fs::metadata(path) {
        Ok(m) if m.len() > u64::try_from(longest).unwrap_or(u64::MAX) => Read::TooLong,
        _ => std::fs::read_to_string(path).map_or(Read::NotText, Read::Text),
    }
}

#[cfg(test)]
#[path = "../tests/unit/bounded.rs"]
mod tests;
