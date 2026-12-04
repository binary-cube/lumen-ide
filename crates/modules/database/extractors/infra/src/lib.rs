//! The extractors module's infrastructure: the example templates written into a folder, a
//! folder's files of one kind read (at most so many, none too long to be one).

use std::path::{Path, PathBuf};

/// `files` (name, text) written into `dir` (made if missing), those already there left as
/// they are: the files written.
pub fn write_new(dir: &Path, files: &[(&str, &str)]) -> std::io::Result<Vec<PathBuf>> {
    std::fs::create_dir_all(dir)?;
    let mut written = Vec::new();
    for (name, text) in files {
        let path = dir.join(name);
        if path.exists() {
            continue;
        }
        std::fs::write(&path, text)?;
        written.push(path);
    }
    Ok(written)
}

/// A file as read: its text, or why not (it's longer than asked, or not text).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Read {
    Text(String),
    TooLong,
    NotText,
}

/// The files of `dir` with `extension` (sorted by name, at most `most`; none if it isn't
/// there), each read unless it's longer than `longest` bytes.
pub fn files_of(
    dir: &Path,
    (extension, most, longest): (&str, usize, usize),
) -> Vec<(PathBuf, Read)> {
    let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut paths: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == extension) && p.is_file())
        .collect();
    paths.sort();
    paths.truncate(most);
    paths
        .into_iter()
        .map(|path| {
            let read = match std::fs::metadata(&path) {
                Ok(m) if m.len() as usize > longest => Read::TooLong,
                _ => std::fs::read_to_string(&path).map_or(Read::NotText, Read::Text),
            };
            (path, read)
        })
        .collect()
}
