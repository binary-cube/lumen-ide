//! The disk, as the module reaches it: the notes' folder read whole (the notebook
//! reconciled with the notes there), a note read again, the notebook and a note's metadata
//! written, a note made (its folder, its metadata, its main page), notes put in the
//! system's trash, a page added, an attachment copied in, the pages' text searched.

use std::io;
use std::path::{Path, PathBuf};

use crate::ids::NoteId;
use crate::note::{Note, NoteMeta};
use crate::notebook::Notebook;

/// The notes' folder as read.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Loaded {
    pub notebook: Notebook,
    pub notes: Vec<Note>,
}

/// What's attached to a note: a file copied in, bytes under a name, or an image's pixels
/// (one copied to the clipboard: written as a PNG).
#[derive(Clone, PartialEq, Eq)]
pub enum Attachment {
    File(PathBuf),
    Bytes {
        name: String,
        bytes: Vec<u8>,
    },
    /// Straight-alpha RGBA, row after row, `width` × `height`.
    Pixels {
        name: String,
        width: u32,
        height: u32,
        rgba: Vec<u8>,
    },
}

impl std::fmt::Debug for Attachment {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::File(path) => f.debug_tuple("File").field(path).finish(),
            Self::Bytes { name, bytes } => write!(f, "Bytes({name}, {} bytes)", bytes.len()),
            Self::Pixels { name, width, height, .. } => {
                write!(f, "Pixels({name}, {width}×{height})")
            }
        }
    }
}

/// A note found by the pages' search: which, and the line it was found on (plain, cut).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextHit {
    pub id: NoteId,
    pub line: String,
}

/// The disk (see the module's doc). Every path it's given or gives is under its folder.
pub trait NotesStore: Send + Sync + std::fmt::Debug {
    /// The notes' folder (absolute).
    fn dir(&self) -> PathBuf;
    /// Everything there: the notebook (reconciled with the notes found) and every note.
    fn load(&self) -> Loaded;
    /// The notebook's file read alone, reconciled with the notes known (`ids`).
    fn load_notebook(&self, ids: &[NoteId]) -> Notebook;
    /// Note `id` read again; `None`: it isn't there.
    fn read_note(&self, id: NoteId) -> Option<Note>;
    fn save_notebook(&self, notebook: &Notebook) -> io::Result<()>;
    /// Note `id` made: its folder, its metadata, its main page holding `text`.
    fn create_note(&self, id: NoteId, meta: &NoteMeta, text: &str) -> io::Result<Note>;
    fn save_meta(&self, id: NoteId, meta: &NoteMeta) -> io::Result<()>;
    /// Notes put in the system's trash (their folders whole).
    fn trash(&self, ids: &[NoteId]) -> io::Result<()>;
    /// A page added to note `id`, named after `name` (made unique), holding `text`: its
    /// file's name.
    fn add_page(&self, id: NoteId, name: &str, text: &str) -> io::Result<String>;
    /// `attachment` copied into note `id`'s attachments (its name made safe and unique):
    /// its file's name.
    fn attach(&self, id: NoteId, attachment: &Attachment) -> io::Result<String>;
    /// Attachment `name` of note `id` deleted for good (its room given back): a plain file
    /// of its `attachments/` only.
    fn delete_attachment(&self, id: NoteId, name: &str) -> io::Result<()>;
    /// The notes among `ids` whose pages hold every word (any case), with a line found.
    fn search(&self, ids: &[NoteId], words: &[String]) -> Vec<TextHit>;

    /// Note `id`'s folder.
    fn note_dir(&self, id: NoteId) -> PathBuf {
        self.dir().join(id.to_string())
    }

    /// Page `page` of note `id`.
    fn page_file(&self, id: NoteId, page: &str) -> PathBuf {
        self.note_dir(id).join(crate::PAGES).join(page)
    }

    /// Attachment `name` of note `id`.
    fn attachment_file(&self, id: NoteId, name: &str) -> PathBuf {
        self.note_dir(id).join(crate::ATTACHMENTS).join(name)
    }

    /// `path` relative to the notes' folder, `/`-separated (`None`: outside it).
    fn inside(&self, path: &Path) -> Option<String> {
        let rest = path.strip_prefix(self.dir()).ok()?;
        let parts: Vec<String> =
            rest.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect();
        (!parts.is_empty()).then(|| parts.join("/"))
    }
}
