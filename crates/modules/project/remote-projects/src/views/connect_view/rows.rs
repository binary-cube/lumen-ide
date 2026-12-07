//! The server's folders as the shared list and tree show them (an adapter: the rows read
//! where the model keeps them). Step 2's listing is a flat list (a folder goes in, a file is
//! shown dimmed to recognize the project); step 3's tree has a checkbox on each row (off:
//! never transferred; locked under a folder left out), its folders opened by the model, on
//! demand (a spinner while one is listed). Both are part of the step, which scrolls them
//! with the rest ([`ListLook::bar_by_owner`]).

use icons::IconId;
use kernel::Rgba;
use remote::RemoteEntry;
use ui_components::Palette;
use ui_components::list_view::{
    Decoration, Decorations, ListLook, ListSource, ListView, Row, RowIcon,
};
use ui_components::tree_view::{TreeSource, TreeView};

use crate::application::wizard::{Node, Wizard};

/// A listing's row and a tree's row (logical pixels).
pub(super) const LISTING_ROW: f32 = 34.0;
pub(super) const TREE_ROW: f32 = 30.0;

/// A file's icon and an excluded row's name: the muted text at this alpha.
const FILE_ALPHA: f32 = 0.6;

/// How the step's lists look: their rows scrolled by the step, no bar of their own.
fn look(row_height: f32) -> ListLook {
    ListLook { row_height, bar_by_owner: true, ..ListLook::default() }
}

/// What the rows are drawn with: the theme's colors, the file's and the chevron's icons.
/// Kept by the view, made again only when the theme changes, so a row is whole outside a
/// paint too.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct RowColors {
    folder: Rgba,
    muted: Rgba,
    pub(super) file: Option<IconId>,
    pub(super) chevron: Option<IconId>,
}

impl RowColors {
    pub(super) fn of(palette: &Palette, (file, chevron): (Option<IconId>, Option<IconId>)) -> Self {
        Self { folder: palette.folder_icon, muted: palette.text_muted, file, chevron }
    }

    /// An entry's icon: a folder's, or a file's dimmed.
    fn icon(&self, dir: bool) -> RowIcon<'static> {
        match (dir, self.file) {
            (true, _) => RowIcon::Folder { name: "folder", color: self.folder },
            (false, Some(id)) => RowIcon::Icon { id, color: self.muted.with_alpha(FILE_ALPHA) },
            (false, None) => RowIcon::None,
        }
    }
}

impl Default for RowColors {
    fn default() -> Self {
        Self::of(&Palette::dark(), (None, None))
    }
}

/// An entry's name: the last part of its path.
fn name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

/// Step 2's listing: the folder's entries, a folder with a chevron saying it opens.
pub(super) struct ListingRows<'a> {
    pub(super) entries: &'a [RemoteEntry],
    pub(super) generation: u64,
    pub(super) colors: &'a RowColors,
}

impl ListSource for ListingRows<'_> {
    type Key = String;

    fn generation(&self) -> u64 {
        self.generation
    }

    fn len(&self) -> usize {
        self.entries.len()
    }

    fn key(&self, i: usize) -> String {
        self.entries[i].path.clone()
    }

    fn is_key(&self, i: usize, key: &String) -> bool {
        self.entries[i].path == *key
    }

    fn row(&self, i: usize) -> Row<'_> {
        let e = &self.entries[i];
        let c = self.colors;
        let row = Row::new(name(&e.path)).icon(c.icon(e.is_dir));
        if !e.is_dir {
            return row.color(Some(c.muted));
        }
        match c.chevron {
            Some(id) => {
                row.decorations(Decorations::of(&[Decoration::Icon { id, color: c.muted }]))
            }
            None => row,
        }
    }
}

/// Step 3's tree: the chosen folder's entries, each checked unless left out.
pub(super) struct TreeRows<'a> {
    pub(super) model: &'a Wizard,
    pub(super) generation: u64,
    pub(super) colors: &'a RowColors,
}

impl TreeRows<'_> {
    fn nodes(&self) -> &[Node] {
        self.model.tree.get()
    }
}

impl ListSource for TreeRows<'_> {
    type Key = String;

    fn generation(&self) -> u64 {
        self.generation
    }

    fn len(&self) -> usize {
        self.nodes().len()
    }

    fn key(&self, i: usize) -> String {
        self.nodes()[i].path.clone()
    }

    fn is_key(&self, i: usize, key: &String) -> bool {
        self.nodes()[i].path == *key
    }

    fn row(&self, i: usize) -> Row<'_> {
        let node = &self.nodes()[i];
        let c = self.colors;
        let left_out = self.model.is_excluded(&node.path);
        // Left out by a folder above it: its checkbox says so, locked.
        let by_parent = left_out && !self.model.excluded.get().contains(&node.path);
        let mut row = Row::new(name(&node.path))
            .icon(c.icon(node.is_dir))
            .check(Some(!left_out))
            .check_locked(by_parent);
        if left_out {
            row = row.color(Some(c.muted.with_alpha(FILE_ALPHA)));
        }
        // Opened, its entries still being listed.
        if node.expanded && !node.loaded {
            row = row.decorations(Decorations::of(&[Decoration::Busy]));
        }
        row
    }
}

impl TreeSource for TreeRows<'_> {
    fn depth(&self, i: usize) -> usize {
        self.nodes()[i].depth
    }

    fn is_folder(&self, i: usize) -> bool {
        self.nodes()[i].is_dir
    }

    /// The model keeps the folds (a folder's entries listed when it opens).
    fn open(&self, i: usize) -> Option<bool> {
        Some(self.nodes()[i].expanded)
    }
}

/// The step's lists: the listing's and the tree's, made with their looks.
#[derive(Debug)]
pub(super) struct Lists {
    pub(super) listing: ListView<String>,
    pub(super) tree: TreeView<String>,
}

impl Default for Lists {
    fn default() -> Self {
        Self { listing: ListView::new(look(LISTING_ROW)), tree: TreeView::new(look(TREE_ROW)) }
    }
}

impl Lists {
    /// The listing made anew (another folder: nothing chosen there yet).
    pub(super) fn new_listing(&mut self) {
        self.listing = ListView::new(look(LISTING_ROW));
    }
}
