//! A folder of one's own under the system's temporary one, gone when let go ([`Scratch`]):
//! what a test makes on disk, removed at its end even when it fails, so nothing is left
//! behind for the next run (a folder of thousands of entries slows every program reading it).

use std::path::{Path, PathBuf};
use std::time::Duration;

/// A fresh folder `<temp>/<kind>-<uuid>`, made at once and removed with what's in it when
/// dropped. Kept alive while used: bound to a name (`let dir = …`), never to `_`.
#[derive(Debug)]
pub struct Scratch(PathBuf);

impl Scratch {
    /// A new empty folder named after `kind` (what the test is about: `tree-drag`). One that
    /// can't be made fails what's written in it next, with its path.
    pub fn new(kind: &str) -> Self {
        let path = std::env::temp_dir().join(format!("{kind}-{:x}", crate::id::new_uuid()));
        let _ = std::fs::create_dir_all(&path);
        Self(path)
    }

    /// [`Self::new`] with a short name, `<kind>-<8 hex digits>`: for a folder holding a socket,
    /// whose whole path is limited (about a hundred bytes on macOS).
    pub fn short(kind: &str) -> Self {
        let id = crate::id::new_uuid() & u128::from(u32::MAX);
        let path = std::env::temp_dir().join(format!("{kind}-{id:08x}"));
        let _ = std::fs::create_dir_all(&path);
        Self(path)
    }

    /// Folder `dir`, made by the caller (a name it needs), removed with this one when let go.
    pub fn adopt(dir: PathBuf) -> Self {
        Self(dir)
    }

    /// The folder.
    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl std::ops::Deref for Scratch {
    type Target = Path;

    fn deref(&self) -> &Path {
        &self.0
    }
}

impl AsRef<Path> for Scratch {
    fn as_ref(&self) -> &Path {
        &self.0
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        remove_all(&self.0);
    }
}

/// The tries at removing a folder a worker may still be writing in.
const REMOVE_TRIES: u32 = 50;

/// The pause between two tries, in milliseconds: a late write (an index, a session) ends in
/// a few.
const REMOVE_PAUSE_MS: u64 = 10;

/// Folder `path` removed with what's in it, tried again while something still writes in it
/// (a test's project, its workers saving late: a removal racing them stops half way, "not
/// empty"). Gone already is done.
pub fn remove_all(path: &Path) {
    for _ in 0..REMOVE_TRIES {
        match std::fs::remove_dir_all(path) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                std::thread::sleep(std::time::Duration::from_millis(REMOVE_PAUSE_MS));
            }
            _ => return,
        }
    }
}

/// The folders of a test process's own, shared by its tests: `<temp>/<prefix><process id>`.
const PROCESS_PREFIX: &str = "tests-";

/// How long a process's folder is kept untouched before another process sweeps it: far past
/// the longest test run, so one still running keeps its own.
const PROCESS_STALE: Duration = Duration::from_secs(3600);

/// Folder `kind` shared by the tests of this process (an isolated home, a store of the
/// user's kept for a test run, a module's test files): `<temp>/tests-<process id>/<kind>`,
/// made when first asked. It can't go with one test (the others use it): the first ask of a
/// process sweeps those of earlier processes untouched for an hour, and an earlier one with
/// this process's id.
pub fn for_process(kind: &str) -> PathBuf {
    let temp = std::env::temp_dir();
    let own = temp.join(format!("{PROCESS_PREFIX}{}", std::process::id()));
    // process-wide: the sweep of earlier processes' folders, once for the whole process.
    static SWEPT: std::sync::Once = std::sync::Once::new();
    SWEPT.call_once(|| {
        sweep(&temp, PROCESS_STALE);
        remove_all(&own);
    });
    let dir = own.join(kind);
    let _ = std::fs::create_dir_all(&dir);
    dir
}

/// The folders of earlier test processes in `temp` ([`for_process`]) untouched for `age`,
/// removed.
pub fn sweep(temp: &Path, age: Duration) {
    let Ok(entries) = std::fs::read_dir(temp) else { return };
    for entry in entries.flatten() {
        if !entry.file_name().to_string_lossy().starts_with(PROCESS_PREFIX) {
            continue;
        }
        let old = entry
            .metadata()
            .and_then(|m| m.modified())
            .ok()
            .and_then(|at| at.elapsed().ok())
            .is_some_and(|elapsed| elapsed >= age);
        if old {
            remove_all(&entry.path());
        }
    }
}

#[cfg(test)]
#[path = "../tests/unit/scratch.rs"]
mod tests;
