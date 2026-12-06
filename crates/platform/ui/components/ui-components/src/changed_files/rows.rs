//! The changed files' rows as the shared tree shows them ([`crate::tree_view`]): the rows
//! worked out by [`FilesTree::rebuild`](super::FilesTree::rebuild) read where they are, with
//! their keys and the texts after their names made with them, never per frame. A folder's
//! label is cut at its start (its last folders kept), a file's in its middle (a path's: its
//! folders first); a file's name colored by its state, struck through once deleted, what the
//! search found in the accent, its state's badge on the right. The tree keeps its own folds
//! (`collapsed`), so a fold slides as the tree's own do.

use std::cell::RefCell;
use std::hash::{DefaultHasher, Hash, Hasher};

use super::{ChangeState, ChangedFile, Row as FileRow, RowKind, name_color};
use crate::list_view::{Decoration, LabelCut, ListSource, Row, RowIcon, RowLook};
use crate::tree::FileIcons;
use crate::tree_view::TreeSource;

/// A row's identity: its path's hash (a folder's apart from a file's), the same whatever
/// the files around it, so a row chosen stays chosen when the files change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct RowKey(u64);

impl RowKey {
    /// No row's (a row past the files).
    pub(crate) const NONE: Self = Self(0);
}

/// The key of a folder's path or a file's.
pub(crate) fn key_of((folder, path): (bool, &str)) -> RowKey {
    let mut hasher = DefaultHasher::new();
    folder.hash(&mut hasher);
    path.hash(&mut hasher);
    RowKey(hasher.finish())
}

/// What a key stands for: a file (its index), a folder (its path).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Target {
    File(usize),
    Folder(String),
}

/// What the rows are drawn with (only while painting: elsewhere a row has none): the icons
/// and the palette, the files' icons kept by name, the project's (the files' languages).
pub(crate) type Look<'a> =
    (RowLook<'a>, &'a RefCell<FileIcons>, Option<&'a dyn workbench_model::ProjectQueries>);

/// A folder's label's alpha while it isn't chosen: a little quieter than the files.
const FOLDER_QUIET: f32 = 0.86;

/// The tree's rows, as the shared tree reads them.
pub(crate) struct ChangedRows<'a> {
    pub(crate) rows: &'a [FileRow],
    pub(crate) keys: &'a [RowKey],
    pub(crate) texts: &'a [String],
    pub(crate) files: &'a [ChangedFile],
    pub(crate) flat: bool,
    pub(crate) generation: u64,
    pub(crate) look: Option<Look<'a>>,
}

impl ChangedRows<'_> {
    /// The text after row `i`'s name (none: nothing).
    fn text(&self, i: usize) -> Option<&str> {
        self.texts.get(i).map(String::as_str).filter(|t| !t.is_empty())
    }

    /// A folder's row.
    fn folder<'s>(&'s self, (i, key, label): (usize, &'s str, &'s str)) -> Row<'s> {
        let name = key.rsplit('/').next().unwrap_or(key);
        let icon = self.look.map_or(RowIcon::None, |(look, ..)| RowIcon::Folder {
            name,
            color: look.palette.folder_icon,
        });
        let row = Row::new(label).icon(icon).cut(LabelCut::Start).quiet(Some(FOLDER_QUIET));
        match self.text(i) {
            Some(count) => row.detail(count),
            None => row,
        }
    }

    /// A file's row.
    fn file<'s>(&'s self, (i, index, found): (usize, usize, &'s [usize])) -> Row<'s> {
        let Some(file) = self.files.get(index) else { return Row::new("") };
        let base = file.path.rsplit('/').next().unwrap_or(&file.path);
        let (label, cut) = if self.flat {
            (file.path.as_str(), LabelCut::Path)
        } else {
            (base, LabelCut::FileName)
        };
        let deleted = file.state == ChangeState::Deleted;
        let mut row = Row::new(label).cut(cut).found(found).struck(deleted).dimmed(deleted);
        if let Some((look, kept, queries)) = self.look {
            let p = look.palette;
            let (id, color) = kept.borrow_mut().icon(base, (look.icons, p), queries);
            let warn = file.state == ChangeState::Failed && file.old_path.is_none();
            let sign = look.change(file.state).map_or(Decoration::Empty, Decoration::Sign);
            row = row
                .icon(RowIcon::Icon { id, color })
                .decorations(&[sign])
                .color(Some(name_color(file.state, p)))
                .detail_color(warn.then_some(p.warning));
        }
        match self.text(i) {
            Some(after) => row.detail(after),
            None => row,
        }
    }
}

impl ListSource for ChangedRows<'_> {
    type Key = RowKey;

    fn generation(&self) -> u64 {
        self.generation
    }

    fn len(&self) -> usize {
        self.rows.len()
    }

    fn key(&self, i: usize) -> RowKey {
        self.keys.get(i).copied().unwrap_or(RowKey::NONE)
    }

    fn row(&self, i: usize) -> Row<'_> {
        match self.rows.get(i).map(|r| &r.kind) {
            Some(RowKind::Folder { key, label, .. }) => self.folder((i, key, label)),
            Some(RowKind::File { index, lit }) => self.file((i, *index, lit)),
            None => Row::new(""),
        }
    }
}

impl TreeSource for ChangedRows<'_> {
    fn depth(&self, i: usize) -> usize {
        self.rows.get(i).map_or(0, |r| r.depth)
    }

    fn is_folder(&self, i: usize) -> bool {
        self.open(i).is_some()
    }

    /// The files tree keeps its folds (all open while searching).
    fn open(&self, i: usize) -> Option<bool> {
        match self.rows.get(i).map(|r| &r.kind) {
            Some(RowKind::Folder { expanded, .. }) => Some(*expanded),
            _ => None,
        }
    }
}
