//! Large files' text kept outside memory: mapped where it lies, or converted once (another
//! encoding, `\r\n` lines) into a file of its own in the system's temporary folder, mapped
//! and gone with its map (on Unix removed at once: the map keeps it until it's let go).

use std::io::{self, Read as _, Write as _};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

/// How often a mapped file's length is looked at again (ms): a file made shorter by another
/// program (a log rotated by truncation) is read only as far as it still goes. Its pages
/// past the new end can't be read (on Unix the read stops the process), so the window
/// between two looks is the risk left: a few milliseconds, against the file's whole life.
const LENGTH_LOOK_MS: u64 = 50;

/// A file's bytes mapped into memory: a large document's text, read where it lies, as far as
/// the file still goes (its length looked at every [`LENGTH_LOOK_MS`]: one `fstat`, a few
/// hundred nanoseconds, from the file's metadata in memory).
#[derive(Debug)]
struct Mapped {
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
    Ok(Arc::new(Mapped { map, file, born, looked: AtomicU64::new(0), len }))
}

/// `file` mapped, read only.
fn map_file(file: &std::fs::File) -> io::Result<memmap2::Mmap> {
    // SAFETY: the map is only read, and every read of it is checked as text again (a file
    // changed under it by another program reads as far as it's still text). A file made
    // shorter meanwhile is read only as far as it goes once its length is looked at again
    // (`Mapped`, every `LENGTH_LOOK_MS`); between two looks it's the risk every mapped read
    // takes (as the indexer's).
    #[allow(unsafe_code)]
    unsafe {
        memmap2::Mmap::map(file)
    }
}

/// `path`'s text converted by `convert` a piece at a time into a temporary file, mapped.
pub(crate) fn map_converted(
    path: &Path,
    convert: &mut document::Convert<'_>,
) -> io::Result<Arc<dyn document::TextSource>> {
    let mut source = std::fs::File::open(path)?;
    // process-wide: ids unique within the process.
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let name = format!("converted-text-{}-{n}", std::process::id());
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
