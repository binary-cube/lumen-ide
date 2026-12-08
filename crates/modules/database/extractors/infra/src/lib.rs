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

// A folder's files of one kind, read with limits: the shared adapter's.
pub use files::bounded::{Read, files_of};
