//! The extractors module's infrastructure: the example templates written into a folder, a
//! folder's files of one kind read (at most so many, none too long to be one).

use std::path::{Path, PathBuf};

/// `files` (name, text) written into `dir` (made if missing), those already there left as
/// they are: the files written.
pub(crate) fn write_new(dir: &Path, files: &[(&str, &str)]) -> std::io::Result<Vec<PathBuf>> {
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

/// The local system, as the module's domain asks it ([`data_extractors_domain::Outside`]).
#[derive(Debug, Default, Clone, Copy)]
pub struct Local;

impl data_extractors_domain::Outside for Local {
    fn write_new(&self, dir: &Path, files: &[(&str, &str)]) -> std::io::Result<Vec<PathBuf>> {
        write_new(dir, files)
    }

    fn exists(&self, path: &Path) -> bool {
        path.exists()
    }
}
