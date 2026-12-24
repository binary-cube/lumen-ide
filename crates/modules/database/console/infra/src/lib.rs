//! The console's infrastructure: the consoles' files read from the local disk as its domain's
//! port asks ([`ConsoleFiles`]); a source's console files listed, written, renamed and
//! removed; a profile's export written.

use std::path::Path;

use database_console_domain::ConsoleFiles;
use database_console_domain::jump::TEXT_MAX;

/// The local disk.
#[derive(Debug, Default, Clone, Copy)]
pub struct LocalFiles;

impl ConsoleFiles for LocalFiles {
    fn head(&self, file: &Path) -> String {
        read_head(file)
    }

    fn exists(&self, path: &Path) -> bool {
        path.exists()
    }

    fn is_file(&self, path: &Path) -> bool {
        path.is_file()
    }
}

/// The first [`TEXT_MAX`](database_console_domain::jump::TEXT_MAX) bytes of `file` as text (nothing when it can't be read).
fn read_head(file: &Path) -> String {
    use std::io::Read as _;
    let mut bytes = Vec::new();
    if let Ok(f) = std::fs::File::open(file) {
        let _ = f.take(TEXT_MAX as u64).read_to_end(&mut bytes);
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

/// The names of the `.sql` files in `folder` (none if it can't be read).
pub fn sql_files(folder: &Path) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(folder) else { return Vec::new() };
    entries
        .filter_map(Result::ok)
        .filter_map(|e| {
            let path = e.path();
            let sql = path
                .extension()
                .and_then(|x| x.to_str())
                .is_some_and(|x| x.eq_ignore_ascii_case("sql"));
            let name = path.file_stem()?.to_str()?.to_owned();
            (sql && path.is_file()).then_some(name)
        })
        .collect()
}

/// `text` written as `path` (its folder made if missing).
pub fn write(path: &Path, text: &str) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(path, text)
}

/// `from` renamed `to`.
pub fn rename(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::rename(from, to)
}

/// `path` removed (not there: done).
pub fn remove(path: &Path) -> std::io::Result<()> {
    match std::fs::remove_file(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        done => done,
    }
}
