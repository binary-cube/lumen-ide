//! The `log-viewer` module's infrastructure: a log file read in pieces (never whole in
//! memory: walked from a place, a range of its bytes read), and the files beside it.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

/// A log file, opened on its first read and kept open.
#[derive(Debug)]
pub struct LogFile {
    path: PathBuf,
    file: Option<File>,
}

impl LogFile {
    pub fn new(path: PathBuf) -> Self {
        Self { path, file: None }
    }

    /// Its size now.
    pub fn size(&self) -> Result<u64, String> {
        std::fs::metadata(&self.path).map(|m| m.len()).map_err(|e| e.to_string())
    }

    /// Opened again at the next read (it was cut or replaced).
    pub fn reopen(&mut self) {
        self.file = None;
    }

    fn opened(&mut self) -> Result<&mut File, String> {
        if self.file.is_none() {
            self.file = Some(File::open(&self.path).map_err(|e| e.to_string())?);
        }
        self.file.as_mut().ok_or_else(String::new)
    }

    /// Its bytes from `from` to its end, given in pieces of `piece` bytes (with where each
    /// starts).
    pub fn walk(
        &mut self,
        (from, piece): (u64, usize),
        mut each: impl FnMut(u64, &[u8]),
    ) -> Result<(), String> {
        let file = self.opened()?;
        file.seek(SeekFrom::Start(from)).map_err(|e| e.to_string())?;
        let mut buffer = vec![0u8; piece];
        let mut at = from;
        loop {
            let read = file.read(&mut buffer).map_err(|e| e.to_string())?;
            if read == 0 {
                return Ok(());
            }
            each(at, &buffer[..read]);
            at += read as u64;
        }
    }

    /// Its bytes from `start`, `length` of them (`None`: not open yet, or not there any
    /// more).
    pub fn bytes(&mut self, start: u64, length: u64) -> Option<Vec<u8>> {
        let file = self.file.as_mut()?;
        file.seek(SeekFrom::Start(start)).ok()?;
        let mut bytes = vec![0u8; usize::try_from(length).ok()?];
        file.read_exact(&mut bytes).ok()?;
        Some(bytes)
    }
}

/// The files in `path`'s folder: their names and paths (none if it can't be read).
pub(crate) fn beside(path: &Path) -> Vec<(String, PathBuf)> {
    let Some(dir) = path.parent() else { return Vec::new() };
    let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
    entries.flatten().filter_map(|e| Some((e.file_name().into_string().ok()?, e.path()))).collect()
}

/// The local system, as the module's domain asks it ([`log_viewer_domain::Outside`]).
#[derive(Debug, Default, Clone, Copy)]
pub struct Local;

impl log_viewer_domain::Outside for Local {
    fn beside(&self, path: &Path) -> Vec<(String, PathBuf)> {
        beside(path)
    }
}
