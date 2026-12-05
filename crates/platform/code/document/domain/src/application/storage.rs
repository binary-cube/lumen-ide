//! Opening and saving documents, through the [`DocumentStorage`] port.

use std::io;
use std::path::{Path, PathBuf};

use std::sync::Arc;

use crate::domain::buffer::TextBuffer;
use crate::domain::convert::{Converter, write_encoded};
use crate::domain::document::Document;
use crate::domain::encoding::{
    Encoding, LineEnding, SNIFF_LEN, TextCheck, check_text, decode, large_format, represents_chunks,
};

/// What converts a file's bytes as they stream (see [`Converter`]): the next bytes, whether
/// they end the file, and where the converted text goes.
pub type Convert<'a> = dyn FnMut(&[u8], bool, &mut Vec<u8>) + 'a;

/// What writes a file's bytes as they're made, to the writer it's given.
pub type Fill<'a> = dyn FnMut(&mut dyn io::Write) -> io::Result<()> + 'a;

/// The port to where documents are stored (implemented in `fs-local`).
pub trait DocumentStorage {
    fn read(&self, path: &Path) -> io::Result<Vec<u8>>;
    /// The file's size and at most `max` bytes from its start (without reading the rest).
    fn head(&self, path: &Path, max: usize) -> io::Result<(u64, Vec<u8>)>;
    /// Atomic write: either the full new content appears, or the old one remains.
    fn write(&self, path: &Path, contents: &[u8]) -> io::Result<()>;
    /// [`Self::write`] of bytes made as they're written (a large file's text, never whole in
    /// memory). By default, made whole first.
    fn write_with(&self, path: &Path, fill: &mut Fill<'_>) -> io::Result<()> {
        let mut contents = Vec::new();
        fill(&mut contents)?;
        self.write(path, &contents)
    }
    /// The file's bytes kept where they are (mapped into memory), for a large file opened
    /// without being read whole. `None`: this storage doesn't (the file isn't opened).
    fn map(&self, path: &Path) -> io::Result<Option<Arc<dyn crate::TextSource>>> {
        let _ = path;
        Ok(None)
    }
    /// A large file's text converted (`convert`, a piece at a time) into a file of its own,
    /// kept as [`Self::map`] keeps one and gone with it: for a file whose bytes aren't its
    /// text as they lie (another encoding, `\r\n` lines). `None`: this storage doesn't.
    fn map_converted(
        &self,
        path: &Path,
        convert: &mut Convert<'_>,
    ) -> io::Result<Option<Arc<dyn crate::TextSource>>> {
        let _ = (path, convert);
        Ok(None)
    }
    /// The file can't be written (no permission, the read-only attribute, a read-only
    /// volume): its tab opens locked. By default, every file can.
    fn read_only(&self, path: &Path) -> bool {
        let _ = path;
        false
    }
}

/// Whether `path` can be opened as text (only its start is read).
pub fn probe_text(path: &Path, storage: &dyn DocumentStorage) -> io::Result<TextCheck> {
    let (len, head) = storage.head(path, SNIFF_LEN)?;
    Ok(check_text(len, &head))
}

/// Opens `path` as a document; a binary or too large file is refused (`InvalidData`)
/// before it's read; a large one is opened over its file ([`open_large`]).
pub fn open_document(path: &Path, storage: &dyn DocumentStorage) -> io::Result<Document> {
    let (len, head) = storage.head(path, SNIFF_LEN)?;
    match check_text(len, &head) {
        TextCheck::Text => {}
        TextCheck::Large => return open_large(path, (storage, &head)),
        TextCheck::Binary => {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "not a text file"));
        }
        TextCheck::TooLarge => return Err(too_large()),
    }
    let bytes = storage.read(path)?;
    Ok(Document::from_decoded(Some(path.to_path_buf()), decode(&bytes)))
}

/// A large file's document, never read whole: UTF-8 with `\n` lines mapped where it lies;
/// any other format (its start says which: [`large_format`]) converted once, a piece at a
/// time, into a file of its own (a UTF-8 file found invalid further on, as Latin-1, as a
/// whole read would take it). Saved back in its own format.
fn open_large(path: &Path, (storage, head): (&dyn DocumentStorage, &[u8])) -> io::Result<Document> {
    let mut format = large_format(head);
    if format == (Encoding::Utf8, LineEnding::Lf) {
        let source = storage.map(path)?.ok_or_else(too_large)?;
        match Document::over(path.to_path_buf(), source, format) {
            Ok(doc) => return Ok(doc),
            Err(crate::SourceError::NotUtf8) => format.0 = Encoding::Latin1,
        }
    }
    let (source, invalid) = converted(path, (storage, format.0))?;
    // UTF-8 without a mark found invalid further on (`\r\n` lines): Latin-1, as a whole read
    // takes it (a save would write U+FFFD over its bytes). Converted again: only then.
    let source = if invalid && format.0 == Encoding::Utf8 {
        format.0 = Encoding::Latin1;
        converted(path, (storage, format.0))?.0
    } else {
        source
    };
    Document::over(path.to_path_buf(), source, format).map_err(|_| too_large())
}

/// `path`'s text converted from `encoding` into a file of its own; `true`: an invalid
/// sequence was met (made U+FFFD).
fn converted(
    path: &Path,
    (storage, encoding): (&dyn DocumentStorage, Encoding),
) -> io::Result<(std::sync::Arc<dyn crate::TextSource>, bool)> {
    let mut converter = Converter::new(encoding);
    let mut convert =
        |input: &[u8], last: bool, out: &mut Vec<u8>| converter.feed(input, last, out);
    let source = storage.map_converted(path, &mut convert)?.ok_or_else(too_large)?;
    Ok((source, converter.met_invalid()))
}

fn too_large() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, "too large to open as text")
}

/// Saves to `path` or, if absent, to the document's path.
pub fn save_document(
    doc: &mut Document,
    path: Option<PathBuf>,
    storage: &dyn DocumentStorage,
) -> io::Result<()> {
    let save = prepare_save(doc, path)?;
    save.write_to(storage)?;
    doc.mark_saved(save.path);
    Ok(())
}

/// What a save writes: the bytes, or a large text written as it's encoded. A strategy:
/// [`PreparedSave::write_to`] writes either through the same port, its callers never asking
/// which.
#[derive(Debug)]
pub enum SaveContents {
    Bytes(Vec<u8>),
    /// A text over a file (a snapshot: O(1)), encoded a piece at a time as it's written.
    Streamed(TextBuffer),
}

/// A save's first half, made where the document is: where it goes, its contents, the version
/// and format they are of. Written elsewhere (a worker), then told to the document
/// ([`Document::mark_saved_version`]).
#[derive(Debug)]
pub struct PreparedSave {
    pub path: PathBuf,
    pub contents: SaveContents,
    pub version: u64,
    pub format: (Encoding, LineEnding),
}

impl PreparedSave {
    /// Written to its path in `storage`.
    pub fn write_to(&self, storage: &dyn DocumentStorage) -> io::Result<()> {
        match &self.contents {
            SaveContents::Bytes(bytes) => storage.write(&self.path, bytes),
            SaveContents::Streamed(text) => storage
                .write_with(&self.path, &mut |to| write_encoded(to, text.chunks(), self.format)),
        }
    }
}

/// The document cleaned up for saving (its trailing spaces, its final newline, as it says)
/// and encoded, for `path` or, if absent, its own. A large text (over a file) isn't encoded
/// here: it's written a piece at a time ([`SaveContents::Streamed`]).
pub fn prepare_save(doc: &mut Document, path: Option<PathBuf>) -> io::Result<PreparedSave> {
    let path = path
        .or_else(|| doc.path().map(Path::to_path_buf))
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "the document has no path"))?;
    crate::application::commands::cleanup_for_save(doc);
    // Characters the file's encoding can't hold (`ș` or `€` in a Latin-1 file) are never
    // replaced: the file becomes UTF-8 (the caller tells the user). Only what was typed can
    // hold them in a text over a file (its file's own were read in its encoding).
    if !represents_chunks(doc.buffer().typed(), doc.encoding()) {
        doc.set_encoding(Encoding::Utf8);
    }
    let contents = if doc.buffer().is_outside() {
        SaveContents::Streamed(doc.buffer().clone())
    } else {
        SaveContents::Bytes(doc.encoded())
    };
    Ok(PreparedSave {
        path,
        contents,
        version: doc.version(),
        format: (doc.encoding(), doc.line_ending()),
    })
}

#[cfg(test)]
#[path = "../../tests/unit/application/storage.rs"]
mod tests;
