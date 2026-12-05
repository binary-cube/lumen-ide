use super::*;
use std::cell::RefCell;
use std::collections::HashMap;

#[derive(Default)]
struct MemoryStorage {
    files: RefCell<HashMap<PathBuf, Vec<u8>>>,
    /// A size told for a file instead of its own (a large file standing for one).
    sizes: RefCell<HashMap<PathBuf, u64>>,
    /// The files mapped: never read whole.
    mapped: RefCell<Vec<PathBuf>>,
    read: RefCell<Vec<PathBuf>>,
}

#[derive(Debug)]
struct Held(Vec<u8>);

impl crate::TextSource for Held {
    fn bytes(&self) -> &[u8] {
        &self.0
    }
}

impl DocumentStorage for MemoryStorage {
    fn read(&self, path: &Path) -> io::Result<Vec<u8>> {
        self.read.borrow_mut().push(path.to_path_buf());
        self.files.borrow().get(path).cloned().ok_or_else(|| io::ErrorKind::NotFound.into())
    }

    fn head(&self, path: &Path, max: usize) -> io::Result<(u64, Vec<u8>)> {
        let bytes = self.files.borrow().get(path).cloned().ok_or(io::ErrorKind::NotFound)?;
        let len = self.sizes.borrow().get(path).copied().unwrap_or(bytes.len() as u64);
        Ok((len, bytes[..max.min(bytes.len())].to_vec()))
    }

    fn map(&self, path: &Path) -> io::Result<Option<std::sync::Arc<dyn crate::TextSource>>> {
        self.mapped.borrow_mut().push(path.to_path_buf());
        let bytes = self.files.borrow().get(path).cloned().ok_or(io::ErrorKind::NotFound)?;
        Ok(Some(std::sync::Arc::new(Held(bytes))))
    }

    fn map_converted(
        &self,
        path: &Path,
        convert: &mut Convert<'_>,
    ) -> io::Result<Option<std::sync::Arc<dyn crate::TextSource>>> {
        self.mapped.borrow_mut().push(path.to_path_buf());
        let bytes = self.files.borrow().get(path).cloned().ok_or(io::ErrorKind::NotFound)?;
        let mut out = Vec::new();
        // Small pieces: characters and `\r\n` cut between them.
        let pieces: Vec<&[u8]> = bytes.chunks(3).collect();
        for (i, piece) in pieces.iter().enumerate() {
            convert(piece, i + 1 == pieces.len(), &mut out);
        }
        Ok(Some(std::sync::Arc::new(Held(out))))
    }

    fn write(&self, path: &Path, contents: &[u8]) -> io::Result<()> {
        self.files.borrow_mut().insert(path.to_path_buf(), contents.to_vec());
        Ok(())
    }
}

/// `bytes` stored at `path`, told as a large file.
fn large(storage: &MemoryStorage, path: &str, bytes: &[u8]) -> PathBuf {
    let path = PathBuf::from(path);
    storage.write(&path, bytes).unwrap();
    storage.sizes.borrow_mut().insert(path.clone(), crate::MAX_TEXT_LEN + 1);
    path
}

#[test]
fn round_trip_keeps_crlf() {
    let storage = MemoryStorage::default();
    let path = PathBuf::from("/a.php");
    storage.write(&path, b"<?php\r\necho 1;\r\n").unwrap();

    let mut doc = open_document(&path, &storage).unwrap();
    assert_eq!(doc.buffer().line_text(0), "<?php");
    crate::application::commands::insert_text(&mut doc, "// ");
    save_document(&mut doc, None, &storage).unwrap();

    assert_eq!(storage.read(&path).unwrap(), b"// <?php\r\necho 1;\r\n");
    assert!(!doc.is_dirty());
}

#[test]
fn untitled_document_needs_a_path() {
    let storage = MemoryStorage::default();
    let mut doc = Document::new("x");
    assert!(save_document(&mut doc, None, &storage).is_err());
    save_document(&mut doc, Some(PathBuf::from("/new.php")), &storage).unwrap();
    assert_eq!(doc.path(), Some(Path::new("/new.php")));
}

#[test]
fn binary_files_are_refused_before_reading() {
    let storage = MemoryStorage::default();
    let path = PathBuf::from("/clip.mp4");
    storage.write(&path, b"\0\0\0\x18ftypmp42").unwrap();
    assert_eq!(probe_text(&path, &storage).unwrap(), crate::TextCheck::Binary);
    let err = open_document(&path, &storage).unwrap_err();
    assert_eq!(err.kind(), io::ErrorKind::InvalidData);
}

/// A Latin-1 file keeps its encoding while it can; a character it can't hold (`ș`) makes
/// it UTF-8 instead of being written as `?`.
#[test]
fn latin1_becomes_utf8_rather_than_losing_characters() {
    let storage = MemoryStorage::default();
    let path = PathBuf::from("/l.txt");
    storage.write(&path, b"caf\xe9\n").unwrap();
    let mut doc = open_document(&path, &storage).unwrap();
    assert_eq!(doc.encoding(), crate::domain::encoding::Encoding::Latin1);
    crate::application::commands::insert_text(&mut doc, "è");
    save_document(&mut doc, None, &storage).unwrap();
    assert_eq!(storage.read(&path).unwrap(), b"\xe8caf\xe9\n", "still Latin-1");
    crate::application::commands::insert_text(&mut doc, "ș");
    save_document(&mut doc, None, &storage).unwrap();
    assert_eq!(doc.encoding(), crate::domain::encoding::Encoding::Utf8);
    assert_eq!(String::from_utf8(storage.read(&path).unwrap()).unwrap(), "èșcafé\n");
}

/// A save made in halves: prepared here, written elsewhere, told after; typed on meanwhile,
/// the document stays unsaved against what was written.
#[test]
fn a_save_in_halves_marks_the_version_written() {
    let storage = MemoryStorage::default();
    let path = PathBuf::from("/a.txt");
    storage.write(&path, b"a").unwrap();
    let mut doc = open_document(&path, &storage).unwrap();
    doc.apply(crate::Transaction::single(1..1, "b"), None, crate::EditKind::Typing);
    let save = prepare_save(&mut doc, None).unwrap();
    assert_eq!(save.path, path);
    // Typed on before the write is told.
    doc.apply(crate::Transaction::single(0..0, "x"), None, crate::EditKind::Typing);
    save.write_to(&storage).unwrap();
    doc.mark_saved_version(save.version, save.format);
    assert!(doc.is_dirty(), "typed after what was written");
    // Nothing typed since: saved.
    let save = prepare_save(&mut doc, None).unwrap();
    doc.mark_saved_version(save.version, save.format);
    assert!(!doc.is_dirty());
    assert_eq!(doc.path(), Some(path.as_path()));
}

/// A large file is opened over its bytes (mapped), never read whole; edited, it's saved a
/// piece at a time.
#[test]
fn a_large_file_opens_over_its_bytes_and_saves_in_pieces() {
    let storage = MemoryStorage::default();
    let path = large(&storage, "/big.log", b"first\nsecond\n");
    let mut doc = open_document(&path, &storage).unwrap();
    assert!(doc.buffer().is_outside());
    assert_eq!(doc.buffer().line_text(1), "second");
    assert!(!doc.is_read_only(), "edited as any file");
    assert_eq!(storage.mapped.borrow().as_slice(), std::slice::from_ref(&path));
    assert!(storage.read.borrow().is_empty(), "never read whole");
    doc.apply(crate::Transaction::single(6..6, "2nd "), None, crate::EditKind::Typing);
    let save = prepare_save(&mut doc, None).unwrap();
    assert!(matches!(save.contents, SaveContents::Streamed(_)), "never encoded whole");
    save.write_to(&storage).unwrap();
    assert_eq!(storage.files.borrow()[&path], b"first\n2nd second\n");
    assert!(storage.read.borrow().is_empty());
}

/// A large file in another format (`\r\n` lines, a mark, UTF-16, Latin-1, UTF-8 found
/// invalid past its start) is converted as it's read and saved back in its own format.
#[test]
fn a_large_file_in_another_format_round_trips() {
    let utf16 = |mark: [u8; 2], text: &str, le: bool| -> Vec<u8> {
        let units = text.encode_utf16();
        let bytes: Vec<u8> = if le {
            units.flat_map(u16::to_le_bytes).collect()
        } else {
            units.flat_map(u16::to_be_bytes).collect()
        };
        mark.into_iter().chain(bytes).collect()
    };
    let cases: Vec<(&str, Vec<u8>, &str, Encoding, LineEnding)> = vec![
        ("/crlf.log", b"a\r\nb\r\n".to_vec(), "b", Encoding::Utf8, LineEnding::CrLf),
        ("/bom.log", b"\xEF\xBB\xBFa\nb\n".to_vec(), "b", Encoding::Utf8Bom, LineEnding::Lf),
        (
            "/le.log",
            utf16([0xFF, 0xFE], "ă\r\nș\r\n", true),
            "ș",
            Encoding::Utf16Le,
            LineEnding::CrLf,
        ),
        ("/be.log", utf16([0xFE, 0xFF], "ă\nș\n", false), "ș", Encoding::Utf16Be, LineEnding::Lf),
        ("/latin.log", b"caf\xE9\nb\n".to_vec(), "b", Encoding::Latin1, LineEnding::Lf),
    ];
    for (path, bytes, second, encoding, line_ending) in cases {
        let storage = MemoryStorage::default();
        let path = large(&storage, path, &bytes);
        let mut doc = open_document(&path, &storage).unwrap();
        assert!(doc.buffer().is_outside(), "{path:?}");
        assert_eq!(doc.buffer().line_text(1), second, "{path:?}");
        assert_eq!((doc.encoding(), doc.line_ending()), (encoding, line_ending), "{path:?}");
        assert!(storage.read.borrow().is_empty(), "never read whole");
        // Saved unchanged: the same bytes.
        let save = prepare_save(&mut doc, None).unwrap();
        save.write_to(&storage).unwrap();
        assert_eq!(storage.files.borrow()[&path], bytes, "{path:?}");
    }
    // UTF-8 at its start, invalid further: read as Latin-1, as a whole read takes it.
    let storage = MemoryStorage::default();
    let path = large(&storage, "/mixed.log", b"plain start\nthen caf\xE9\n");
    let doc = open_document(&path, &storage).unwrap();
    assert_eq!(doc.encoding(), Encoding::Latin1);
    assert_eq!(doc.buffer().line_text(1), "then café");
}

/// UTF-8 at its start with `\r\n` lines, Latin-1 further on: read as Latin-1 (converted
/// again), saved back byte for byte.
#[test]
fn a_large_crlf_file_invalid_further_on_is_latin1() {
    let storage = MemoryStorage::default();
    let bytes = b"plain start\r\nthen caf\xE9\r\n".to_vec();
    let path = large(&storage, "/mixed-crlf.log", &bytes);
    let mut doc = open_document(&path, &storage).unwrap();
    assert_eq!((doc.encoding(), doc.line_ending()), (Encoding::Latin1, LineEnding::CrLf));
    assert_eq!(doc.buffer().line_text(1), "then café");
    let save = prepare_save(&mut doc, None).unwrap();
    save.write_to(&storage).unwrap();
    assert_eq!(storage.files.borrow()[&path], bytes);
}
