//! The tree's rows as the shared tree draws them and moves through them: a folder's (its
//! icon, its name), a request's (its method in its color in the icon's place, its label),
//! the one open beside the tree lit. The rows and their folds stay the tree's own (it lists
//! them searched and folded): the shared tree shows them, scrolls them, chooses them, drags a
//! request into a folder, names a collection in its place.

use std::path::PathBuf;

use ui_components::Palette;
use ui_components::list_view::{ListLook, ListSource, Row as ListRow, RowIcon};
use ui_components::tree_view::{TreeSource, TreeView};

use crate::collections::{self, Listing, Row};

/// A row's identity, held by the shared tree (the list is made again on each read: a place
/// would then be another row).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) enum RowKey {
    /// A folder: its path, relative.
    Folder(String),
    /// A request: its file (relative) and its place in it.
    Request(String, usize),
}

/// The rows' tree: the row chosen, hovered, scrolled; a request dragged, a name typed.
#[derive(Debug)]
pub(crate) struct Rows(pub(crate) TreeView<RowKey>);

impl Default for Rows {
    fn default() -> Self {
        Self(TreeView::new(look()))
    }
}

/// How the rows look: a files tree's, a little tighter (as the requests were listed).
fn look() -> ListLook {
    ListLook { row_height: ROW, ..ListLook::default() }
}

/// A row's height (logical pixels).
pub(crate) const ROW: f32 = 26.0;

/// The shared tree's source: the rows listed, the listing they come from, the request open
/// beside the tree, the colors they're drawn in.
pub(crate) struct Requests<'a> {
    pub(crate) rows: &'a [Row],
    pub(crate) generation: u64,
    pub(crate) listing: &'a Listing,
    pub(crate) current: Option<&'a (PathBuf, usize)>,
    pub(crate) palette: &'a Palette,
}

/// The tree's source over a `RequestTree`'s rows, its fields borrowed one by one (the shared
/// tree beside them taken mutably).
macro_rules! requests {
    ($tree:expr) => {
        $crate::views::request_tree::rows::Requests {
            rows: &$tree.rows,
            generation: $tree.rows_generation,
            listing: $tree.work.model().listing.get(),
            current: $tree.current.as_ref(),
            palette: &$tree.palette,
        }
    };
}
pub(crate) use requests;

impl Requests<'_> {
    /// Request `request` of file `file` is the one open beside the tree.
    fn is_current(&self, file: usize, request: usize) -> bool {
        let Some((path, index)) = self.current else { return false };
        *index == request && self.listing.files.get(file).is_some_and(|f| path.ends_with(&f.path))
    }
}

impl ListSource for Requests<'_> {
    type Key = RowKey;

    fn generation(&self) -> u64 {
        self.generation
    }

    fn len(&self) -> usize {
        self.rows.len()
    }

    fn key(&self, n: usize) -> RowKey {
        match self.rows.get(n) {
            Some(Row::Folder { path, .. }) => RowKey::Folder(path.clone()),
            Some(Row::Request { file, request, .. }) => {
                let path = self.listing.files.get(*file).map(|f| f.path.clone());
                RowKey::Request(path.unwrap_or_default(), *request)
            }
            None => RowKey::Folder(String::new()),
        }
    }

    fn is_key(&self, n: usize, key: &RowKey) -> bool {
        match (self.rows.get(n), key) {
            (Some(Row::Folder { path, .. }), RowKey::Folder(k)) => path == k,
            (Some(Row::Request { file, request, .. }), RowKey::Request(k, at)) => {
                request == at && self.listing.files.get(*file).is_some_and(|f| f.path == *k)
            }
            _ => false,
        }
    }

    fn row(&self, n: usize) -> ListRow<'_> {
        match self.rows.get(n) {
            Some(Row::Folder { path, .. }) => {
                let color = self.palette.text_muted;
                ListRow::new(collections::base_name(path))
                    .icon(RowIcon::Folder { name: "folder", color })
            }
            Some(Row::Request { file, request, .. }) => {
                let found = self.listing.files.get(*file).and_then(|f| f.requests.get(*request));
                let Some(listed) = found else { return ListRow::new("") };
                let color = crate::format::method_color(&listed.method, self.palette);
                ListRow::new(&listed.label)
                    .lit(self.is_current(*file, *request))
                    .icon(RowIcon::Word { text: &listed.method, color })
            }
            None => ListRow::new(""),
        }
    }
}

impl TreeSource for Requests<'_> {
    fn depth(&self, n: usize) -> usize {
        self.rows.get(n).map_or(0, |r| usize::from(r.depth()))
    }

    fn is_folder(&self, n: usize) -> bool {
        matches!(self.rows.get(n), Some(Row::Folder { .. }))
    }

    /// The tree keeps the folds (it lists a closed folder's rows out).
    fn open(&self, n: usize) -> Option<bool> {
        match self.rows.get(n)? {
            Row::Folder { expanded, .. } => Some(*expanded),
            Row::Request { .. } => None,
        }
    }
}
