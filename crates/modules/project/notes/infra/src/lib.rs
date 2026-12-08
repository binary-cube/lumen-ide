//! The notes module's infrastructure: [`FsNotes`], the notes' folder of a project on the
//! local disk (`<project>/<project dir>/notes/`).
//!
//! - Reads are bounded: so many notes, so many pages, so many bytes of each; links aren't
//!   followed; a folder that isn't a note's (its name not an identity) is left alone.
//! - Writes are atomic (a temporary file renamed over the old one) and made only while the
//!   project's folder is there (a late write never makes a deleted project again).
//! - What's deleted goes to the system's trash (restorable there).

use std::io;
use std::path::{Path, PathBuf};

use notes_domain::excerpt::{EXCERPT, excerpt};
use notes_domain::format::{read_meta, read_notebook, reconciled, write_meta, write_notebook};
use notes_domain::{
    ATTACHMENTS, AttachedFile, Attachment, Loaded, MAIN_PAGE, NOTE_FILE, NOTEBOOK_FILE, Note,
    NoteId, NoteMeta, Notebook, NotesStore, PAGES, TextHit, names,
};

/// How many notes are read at most.
const MAX_NOTES: usize = 10_000;
/// How many pages of a note are listed at most.
const MAX_PAGES: usize = notes_domain::note::MAX_PAGES;
const MAX_ATTACHMENTS: usize = notes_domain::note::MAX_ATTACHMENTS;
/// How much of a page is searched (bytes).
const SEARCHED: u64 = 2 * 1024 * 1024;
/// How much of a metadata file is read (bytes).
const MAX_META: u64 = 256 * 1024;
/// The longest line kept of a search's hit (characters).
const HIT_LINE: usize = 120;

/// A project's notes on the local disk.
#[derive(Debug, Clone)]
pub struct FsNotes {
    /// The project's folder (nothing is made once it's gone).
    root: PathBuf,
    /// Its notes' folder.
    dir: PathBuf,
}

/// Where a notebook's file that doesn't read is kept.
const BROKEN_NOTEBOOK: &str = "notebook.broken.toml";

impl FsNotes {
    /// The notes of the project at `root`.
    pub fn new(root: &Path) -> Self {
        let dir = kernel::paths::project_data(root).join(notes_domain::FOLDER);
        Self { root: root.to_path_buf(), dir }
    }

    /// `dir` made (with its parents) under the project, while it's there.
    fn make(&self, dir: &Path) -> io::Result<()> {
        kernel::paths::make_project_dir(&self.root, dir)
    }

    /// Note `id`'s folder is there: a note deleted is never made again by a page or a file
    /// added to it.
    fn existing(&self, id: NoteId) -> io::Result<()> {
        if self.note_dir(id).is_dir() {
            return Ok(());
        }
        Err(io::Error::new(io::ErrorKind::NotFound, "the note is gone"))
    }

    /// The note folders' identities found on disk (in their names' order: stable).
    fn note_ids(&self) -> Vec<NoteId> {
        let Ok(read) = std::fs::read_dir(&self.dir) else { return Vec::new() };
        let mut ids: Vec<NoteId> = read
            .filter_map(Result::ok)
            .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
            .filter_map(|e| canonical_id(&e.file_name().to_string_lossy()))
            .take(MAX_NOTES)
            .collect();
        ids.sort_unstable();
        ids
    }

    /// The files attached to note `id` (plain files, by name, at most `MAX_ATTACHMENTS`).
    fn attachments(&self, id: NoteId) -> Vec<AttachedFile> {
        let dir = self.note_dir(id).join(ATTACHMENTS);
        let Ok(read) = std::fs::read_dir(dir) else { return Vec::new() };
        let mut files: Vec<AttachedFile> = read
            .filter_map(Result::ok)
            .filter_map(|e| {
                // A link isn't one (followed, it could lead out of the notes).
                e.file_type().ok().filter(std::fs::FileType::is_file)?;
                let meta = e.metadata().ok()?;
                let name = e.file_name().into_string().ok()?;
                // A copy under way (`.part`) isn't an attachment yet.
                (!name.starts_with('.')).then_some(AttachedFile { name, bytes: meta.len() })
            })
            .take(MAX_ATTACHMENTS)
            .collect();
        files.sort_by(|a, b| a.name.cmp(&b.name));
        files
    }

    /// The pages of note `id` (Markdown files, its main one first, then by name).
    fn pages(&self, id: NoteId, main: &str) -> Vec<String> {
        let Ok(read) = std::fs::read_dir(self.note_dir(id).join(PAGES)) else { return Vec::new() };
        let mut pages: Vec<String> = read
            .filter_map(Result::ok)
            .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| names::is_page(n))
            .take(MAX_PAGES)
            .collect();
        pages.sort_by_cached_key(|n| (n != main, n.to_lowercase()));
        pages
    }

    /// Up to `max` bytes of `path` as text (lossy).
    fn read_head(path: &Path, max: u64) -> Option<String> {
        use std::io::Read as _;
        let file = std::fs::File::open(path).ok()?;
        let mut bytes = Vec::new();
        file.take(max).read_to_end(&mut bytes).ok()?;
        Some(String::from_utf8_lossy(&bytes).into_owned())
    }

    /// `name` free in `dir` (a disk may not tell case apart: compared without it).
    fn free_name(dir: &Path, name: &str) -> String {
        let taken: Vec<String> = std::fs::read_dir(dir)
            .map(|r| {
                r.filter_map(Result::ok)
                    .map(|e| e.file_name().to_string_lossy().to_lowercase())
                    .collect()
            })
            .unwrap_or_default();
        names::unique(name, |n| taken.iter().any(|t| *t == n.to_lowercase()))
    }
}

impl FsNotes {
    /// A notebook's file that doesn't read, kept aside once (the next save writes a new one):
    /// its folders and order can be put back by hand.
    fn keep_broken(&self, text: &str) {
        let kept = self.dir.join(BROKEN_NOTEBOOK);
        if kept.exists() {
            return;
        }
        tracing::warn!("the notes' notebook doesn't read: kept aside");
        if let Err(e) = files::write_atomic_into(&kept, text.as_bytes()) {
            tracing::warn!(error = %e, "the unreadable notebook wasn't kept aside");
        }
    }
}

impl NotesStore for FsNotes {
    fn dir(&self) -> PathBuf {
        self.dir.clone()
    }

    fn load(&self) -> Loaded {
        let ids = self.note_ids();
        let notebook = self.load_notebook(&ids);
        let notes = ids.iter().filter_map(|id| self.read_note(*id)).collect();
        Loaded { notebook, notes }
    }

    fn load_notebook(&self, ids: &[NoteId]) -> Notebook {
        let file = self.dir.join(NOTEBOOK_FILE);
        let text = Self::read_head(&file, notes_domain::format::MAX_FILE as u64);
        if let Some(text) = &text
            && !notes_domain::format::notebook_readable(text)
        {
            self.keep_broken(text);
        }
        reconciled(text.as_deref().map(read_notebook).unwrap_or_default(), ids)
    }

    fn read_note(&self, id: NoteId) -> Option<Note> {
        let dir = self.note_dir(id);
        if !dir.is_dir() {
            return None;
        }
        let meta = Self::read_head(&dir.join(NOTE_FILE), MAX_META)
            .and_then(|t| read_meta(&t))
            .unwrap_or_else(|| NoteMeta::new("", 0));
        let pages = self.pages(id, &meta.main);
        let head = Self::read_head(
            &self.page_file(id, &meta.main),
            notes_domain::excerpt::LOOKED_AT as u64,
        );
        let excerpt = head.map(|t| excerpt(&t, EXCERPT)).unwrap_or_default();
        let attachments = self.attachments(id);
        Some(Note { id, meta, pages, excerpt, attachments })
    }

    fn save_notebook(&self, notebook: &Notebook) -> io::Result<()> {
        self.make(&self.dir)?;
        files::write_atomic_into(&self.dir.join(NOTEBOOK_FILE), write_notebook(notebook).as_bytes())
    }

    fn create_note(&self, id: NoteId, meta: &NoteMeta, text: &str) -> io::Result<Note> {
        let dir = self.note_dir(id);
        self.make(&dir.join(PAGES))?;
        files::write_atomic_into(&dir.join(NOTE_FILE), write_meta(meta).as_bytes())?;
        files::write_atomic_into(&dir.join(PAGES).join(&meta.main), text.as_bytes())?;
        Ok(Note {
            id,
            meta: meta.clone(),
            pages: vec![meta.main.clone()],
            excerpt: excerpt(text, EXCERPT),
            attachments: Vec::new(),
        })
    }

    fn save_meta(&self, id: NoteId, meta: &NoteMeta) -> io::Result<()> {
        let dir = self.note_dir(id);
        if !dir.is_dir() {
            return Err(io::Error::new(io::ErrorKind::NotFound, "the note is gone"));
        }
        files::write_atomic_into(&dir.join(NOTE_FILE), write_meta(meta).as_bytes())
    }

    fn trash(&self, ids: &[NoteId]) -> io::Result<()> {
        let dirs: Vec<PathBuf> =
            ids.iter().map(|id| self.note_dir(*id)).filter(|d| d.is_dir()).collect();
        if dirs.is_empty() {
            return Ok(());
        }
        fs_local::move_to_trash(&dirs)
    }

    fn add_page(&self, id: NoteId, name: &str, text: &str) -> io::Result<String> {
        self.existing(id)?;
        let dir = self.note_dir(id).join(PAGES);
        self.make(&dir)?;
        let name = Self::free_name(&dir, &names::page_name(name, "page"));
        files::write_atomic_into(&dir.join(&name), text.as_bytes())?;
        Ok(name)
    }

    fn delete_attachment(&self, id: NoteId, name: &str) -> io::Result<()> {
        let plain = Path::new(name).file_name().is_some_and(|n| n == name);
        if !plain || name.starts_with('.') {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "not an attachment's name"));
        }
        let path = self.note_dir(id).join(ATTACHMENTS).join(name);
        if !std::fs::symlink_metadata(&path)?.is_file() {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "not a file"));
        }
        std::fs::remove_file(path)
    }

    fn attach(&self, id: NoteId, attachment: &Attachment) -> io::Result<String> {
        self.existing(id)?;
        let dir = self.note_dir(id).join(ATTACHMENTS);
        self.make(&dir)?;
        match attachment {
            Attachment::File(source) => {
                let meta = std::fs::symlink_metadata(source)?;
                if !meta.is_file() {
                    return Err(io::Error::new(io::ErrorKind::InvalidInput, "not a file"));
                }
                let raw = source
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                let name = Self::free_name(&dir, &names::file_name(&raw, "file"));
                // Copied beside, then renamed: a copy cut short never takes the name.
                let partial = dir.join(format!(".{name}.part"));
                std::fs::copy(source, &partial)?;
                std::fs::rename(&partial, dir.join(&name)).inspect_err(|_| {
                    let _ = std::fs::remove_file(&partial);
                })?;
                Ok(name)
            }
            Attachment::Bytes { name, bytes } => {
                let name = Self::free_name(&dir, &names::file_name(name, "file"));
                files::write_atomic_into(&dir.join(&name), bytes)?;
                Ok(name)
            }
            Attachment::Pixels { name, width, height, rgba } => {
                let png = encode_png((*width, *height), rgba)?;
                let name = Self::free_name(&dir, &names::file_name(name, "image.png"));
                files::write_atomic_into(&dir.join(&name), &png)?;
                Ok(name)
            }
        }
    }

    fn search(&self, ids: &[NoteId], words: &[String]) -> Vec<TextHit> {
        if words.is_empty() {
            return Vec::new();
        }
        let mut hits = Vec::new();
        for id in ids {
            let main = Self::read_head(&self.note_dir(*id).join(NOTE_FILE), MAX_META)
                .and_then(|t| read_meta(&t))
                .map_or_else(|| MAIN_PAGE.to_owned(), |m| m.main);
            let texts: Vec<String> = self
                .pages(*id, &main)
                .iter()
                .filter_map(|p| Self::read_head(&self.page_file(*id, p), SEARCHED))
                .collect();
            let all = texts.join("\n").to_lowercase();
            if !words.iter().all(|w| all.contains(w.as_str())) {
                continue;
            }
            let first = &words[0];
            let line = texts
                .iter()
                .flat_map(|t| t.lines())
                .find(|l| l.to_lowercase().contains(first.as_str()))
                .unwrap_or_default();
            let line = kernel::Text::of(line)
                .one_line()
                .without_controls()
                .trim()
                .limit(HIT_LINE)
                .into_string();
            hits.push(TextHit { id: *id, line });
        }
        hits
    }
}

/// Pixels (straight-alpha RGBA) as a PNG's bytes; refused when they don't fill the size.
fn encode_png((width, height): (u32, u32), rgba: &[u8]) -> io::Result<Vec<u8>> {
    let wanted = (width as usize).checked_mul(height as usize).and_then(|n| n.checked_mul(4));
    if wanted != Some(rgba.len()) || width == 0 || height == 0 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "the image's pixels don't fit its size",
        ));
    }
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().map_err(io::Error::other)?;
    writer.write_image_data(rgba).map_err(io::Error::other)?;
    writer.finish().map_err(io::Error::other)?;
    Ok(out)
}

/// A note's identity from its folder's name, only when written as the notes write it (another
/// spelling of the same id names a folder `note_dir` would never find).
fn canonical_id(name: &str) -> Option<NoteId> {
    NoteId::parse(name).filter(|id| id.to_string() == name)
}

#[cfg(test)]
#[path = "../tests/unit/lib.rs"]
mod tests;
