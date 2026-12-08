//! The notes module's domain: what a project's notebook is and the rules it keeps, pure.
//!
//! - [`ids`]: the identities (UUID v4) of notes, folders and labels;
//! - [`notebook`]: the notebook as an aggregate — its folders (a tree), the order of what
//!   they hold, its labels' catalog, the notes pinned — changed only through [`Change`]s
//!   (commands), each checked against its invariants (no cycles, one parent);
//! - [`note`]: a note's metadata and what's read of it (its pages, the start of its text);
//! - [`names`]: names given to pages and attachments, safe on every disk;
//! - [`links`]: relative links between a note's pages, other notes and attachments;
//! - [`excerpt`]: a note's first words without the Markdown marks;
//! - [`filter`]: what the search and the filters keep (specifications combined);
//! - [`outline`]: the notebook as the rows a tree shows, filtered;
//! - [`format`]: the files' format (`notebook.toml`, `note.toml`), read tolerantly;
//! - [`ports`]: the disk, as the module reaches it.
//!
//! Notes live side by side on disk (`<id>/`), never in folders: folders are the notebook's.
//! Moving a note between folders changes a line of the notebook, never a path, so no link
//! to it ever breaks.

pub mod excerpt;
pub mod filter;
pub mod format;
pub mod ids;
pub mod links;
pub mod names;
pub mod note;
pub mod notebook;
pub mod outline;
pub mod ports;

pub use ids::{FolderId, LabelId, NoteId};
pub use note::{AttachedFile, Note, NoteMeta};
pub use notebook::{Change, Folder, Label, Node, Notebook, Place, Placed, Refused};
pub use ports::{Attachment, Loaded, NotesStore, TextHit};

/// The folder in the project's own folder where notes are kept.
pub const FOLDER: &str = "notes";
/// A note's pages, inside its folder.
pub const PAGES: &str = "pages";
/// A note's attachments, inside its folder.
pub const ATTACHMENTS: &str = "attachments";
/// The notebook's file, in the notes' folder.
pub const NOTEBOOK_FILE: &str = "notebook.toml";
/// A note's metadata, in its folder.
pub const NOTE_FILE: &str = "note.toml";
/// A new note's main page.
pub const MAIN_PAGE: &str = "index.md";
