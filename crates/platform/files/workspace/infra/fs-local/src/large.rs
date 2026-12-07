//! Large files' text kept outside memory: mapped where it lies, or converted once (another
//! encoding, `\r\n` lines) into a file of its own in the system's temporary folder, mapped
//! and gone with its map (on Unix removed at once: the map keeps it until it's let go).

use std::io::{self, Read as _, Write as _};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

#[cfg(unix)]
mod truncated;

/// How often a mapped file's length is looked at again (ms): a file made shorter by another
/// program (a log rotated by truncation) is read only as far as it still goes; a read of its
/// gone pages between two looks finds zeros (`truncated`).
const LENGTH_LOOK_MS: u64 = 50;

/// A file's bytes mapped into memory: a large document's text, read where it lies, as far as
/// the file still goes (its length looked at every [`LENGTH_LOOK_MS`]: one `fstat`, a few
/// hundred nanoseconds, from the file's metadata in memory).
#[derive(Debug)]
struct Mapped {
    /// Its pages made unreadable by a truncation read as zeros (Unix); before `map`, so it
    /// goes first.
    #[cfg(unix)]
    _guard: truncated::Guard,
    map: memmap2::Mmap,
    file: std::fs::File,
    /// When it was mapped: the looks are counted from it.
    born: std::time::Instant,
    /// The ms (from `born`) of the last look, and the length it saw.
    looked: AtomicU64,
    len: AtomicUsize,
}

impl document::TextSource for Mapped {
    fn bytes(&self) -> &[u8] {
        let now = u64::try_from(kernel::time::since(self.born).as_millis()).unwrap_or(u64::MAX);
        let last = self.looked.load(Ordering::Relaxed);
        if now.saturating_sub(last) >= LENGTH_LOOK_MS
            && self.looked.compare_exchange(last, now, Ordering::Relaxed, Ordering::Relaxed).is_ok()
        {
            let len = self.file.metadata().map_or(0, |m| usize::try_from(m.len()).unwrap_or(0));
            self.len.store(len, Ordering::Relaxed);
        }
        let len = self.len.load(Ordering::Relaxed).min(self.map.len());
        // Never past a page mended after a truncation (zeros, not the file).
        #[cfg(unix)]
        let len = len.min(self._guard.readable());
        self.map.get(..len).unwrap_or_default()
    }
}

/// A converted text's file, mapped; removed when it's let go (where it wasn't already).
#[derive(Debug)]
struct Converted {
    map: Option<memmap2::Mmap>,
    path: PathBuf,
}

impl document::TextSource for Converted {
    fn bytes(&self) -> &[u8] {
        self.map.as_deref().unwrap_or_default()
    }
}

impl Drop for Converted {
    fn drop(&mut self) {
        // Unmapped first: Windows removes no mapped file.
        drop(self.map.take());
        let _ = std::fs::remove_file(&self.path);
    }
}

/// `path` mapped.
pub(crate) fn map(path: &Path) -> io::Result<Arc<dyn document::TextSource>> {
    let file = std::fs::File::open(path)?;
    let map = map_file(&file)?;
    let len = AtomicUsize::new(map.len());
    let born = kernel::time::now();
    #[cfg(unix)]
    let _guard = truncated::Guard::of(&map);
    Ok(Arc::new(Mapped {
        #[cfg(unix)]
        _guard,
        map,
        file,
        born,
        looked: AtomicU64::new(0),
        len,
    }))
}

/// `file` mapped, read only.
fn map_file(file: &std::fs::File) -> io::Result<memmap2::Mmap> {
    // SAFETY: the map is only read, and every read of it is checked as text again (a file
    // changed under it by another program reads as far as it's still text). A file made
    // shorter meanwhile is read only as far as it goes once its length is looked at again
    // (`Mapped`, every `LENGTH_LOOK_MS`); a read between two looks finds zeros where its
    // pages went (`truncated`, on Unix; Windows refuses to shorten a mapped file).
    #[allow(unsafe_code)]
    unsafe {
        memmap2::Mmap::map(file)
    }
}

/// The start of a converted text's file name: its process's id and a number follow.
const CONVERTED: &str = "converted-text-";

/// How long a converted text's file stays untouched before another process takes it for a
/// leftover: a day, far past any conversion being written (they take seconds a GB) and any
/// file a running instance would still be making.
const LEFT_AFTER: std::time::Duration = std::time::Duration::from_secs(24 * 60 * 60);

/// The converted texts other processes left in `temp` (stopped before they could remove
/// them: on Windows a file is removed only once its map is let go), removed once untouched
/// for [`LEFT_AFTER`]. A recent one may still be another instance's (being written, mapped):
/// it stays. This process's own are never touched.
fn sweep_converted(temp: &Path, (own, age): (u32, std::time::Duration)) {
    let Ok(entries) = std::fs::read_dir(temp) else { return };
    let ours = format!("{CONVERTED}{own}-");
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if !name.starts_with(CONVERTED) || name.starts_with(&ours) {
            continue;
        }
        let untouched = entry.metadata().and_then(|m| m.modified()).ok();
        if untouched.and_then(|at| at.elapsed().ok()).is_some_and(|elapsed| elapsed >= age) {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

/// `path`'s text converted by `convert` a piece at a time into a temporary file, mapped.
pub(crate) fn map_converted(
    path: &Path,
    convert: &mut document::Convert<'_>,
) -> io::Result<Arc<dyn document::TextSource>> {
    let mut source = std::fs::File::open(path)?;
    // process-wide: the earlier processes' leftovers looked for once in a process.
    static SWEPT: std::sync::Once = std::sync::Once::new();
    SWEPT.call_once(|| sweep_converted(&std::env::temp_dir(), (std::process::id(), LEFT_AFTER)));
    // process-wide: ids unique within the process.
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let name = format!("{CONVERTED}{}-{n}", std::process::id());
    let converted = std::env::temp_dir().join(name);
    let written = (|| {
        let mut out =
            std::fs::OpenOptions::new().read(true).write(true).create_new(true).open(&converted)?;
        let mut piece = vec![0; document::CONVERT_PIECE];
        let mut text = Vec::with_capacity(document::CONVERT_PIECE * 2);
        loop {
            let read = source.read(&mut piece)?;
            text.clear();
            convert(&piece[..read], read == 0, &mut text);
            out.write_all(&text)?;
            if read == 0 {
                break;
            }
        }
        map_file(&out)
    })();
    let map = match written {
        Ok(map) => map,
        Err(e) => {
            let _ = std::fs::remove_file(&converted);
            return Err(e);
        }
    };
    // Unix: gone from the folder now, kept by the map until it's let go.
    #[cfg(unix)]
    let _ = std::fs::remove_file(&converted);
    Ok(Arc::new(Converted { map: Some(map), path: converted }))
}

#[cfg(test)]
#[path = "../tests/unit/large.rs"]
mod tests;
