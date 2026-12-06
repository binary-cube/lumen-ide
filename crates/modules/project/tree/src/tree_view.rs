//! The project tree panel's rows (left): the shared tree (`ui_components::tree_view`) over the
//! file tree's visible rows ([`rows::FileRows`]), only those in view drawn.
//!
//! The panel routes the mouse itself (its search, its own drag of entries): a click chooses a
//! row and opens it — a folder folds or opens, sliding —, ⌘ / Ctrl or ⇧ chooses more, a new
//! entry's or a rename's name is typed in the shared field, in its row. What it shows (cut
//! names, the icons after names, notes) is found under the mouse for the panel's tooltips.

mod paint;
mod rows;

use icons::IconId;
use kernel::{Point, Rect, Rgba};
use text_layout::FontFamily;
use ui_kit::TextInput;
use workspace::marks::PathMarks;
use workspace::{FileTree, NodeId, NodeKind};

use ui_components::list_view::{ListEvent, ListLook, NewItem, RowIcon};
use ui_components::tree_view::TreeView;
use ui_components::{Palette, PressMods};

pub use rows::{FileIconOf, FolderColor};
use rows::{FileRows, MarkTexts, Marking};

/// The room above the first row and below the last (logical pixels).
const PADDING: f32 = 6.0;
/// The label's room a row's marks and note leave at least (logical pixels).
const LABEL_ROOM: f32 = 90.0;

/// The panel's appearance.
#[derive(Debug, Clone, PartialEq)]
pub struct ProjectTreeStyle {
    pub background: Rgba,
    pub foreground: Rgba,
    pub muted: Rgba,
    pub selection: Rgba,
    pub hover: Rgba,
    pub folder: Rgba,
    pub indent_guide: Rgba,
    /// The name field for a new file / directory.
    pub input_background: Rgba,
    pub input_border: Rgba,
    pub error: Rgba,
    pub caret: Rgba,
    pub text_selection: Rgba,
    /// The marks beside a name ([`Mark`]): only here, changed here, changed on the other side
    /// (both sides: `error`).
    pub local: Rgba,
    pub changed: Rgba,
    pub behind: Rgba,
    /// A row's note to look at (a remote file the web server can't read).
    pub warning: Rgba,
    pub font_family: FontFamily,
    /// In logical pixels.
    pub font_size: f32,
    pub row_height: f32,
    pub indent: f32,
}

impl ProjectTreeStyle {
    pub fn from_palette(p: &Palette) -> Self {
        Self {
            background: p.window_background,
            foreground: p.text,
            muted: p.text_muted,
            selection: p.tree_selection,
            hover: p.tree_hover,
            folder: p.folder_icon,
            indent_guide: p.indent_guide,
            input_background: p.input_background,
            input_border: p.accent,
            error: p.danger,
            caret: p.caret,
            text_selection: p.selection,
            local: p.vcs_added,
            changed: p.vcs_modified,
            behind: p.accent,
            warning: p.warning,
            font_family: p.ui_font.clone(),
            font_size: p.ui_font_size,
            row_height: 28.0,
            indent: 16.0,
        }
    }
}

impl Default for ProjectTreeStyle {
    fn default() -> Self {
        Self::from_palette(&Palette::dark())
    }
}

/// What the app must do after a click in the tree.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TreeAction {
    Toggle(NodeId),
    Open(NodeId),
}

#[derive(Debug)]
pub struct ProjectTreeView {
    /// What the user marked in the project, each row's mark as worked out.
    marking: Marking,
    texts: MarkTexts,
    style: ProjectTreeStyle,
    bounds: Rect,
    scale: f32,
    /// The rows: their choice, scroll, fold slides, the field naming an entry.
    nodes: TreeView<NodeId>,
    /// The new file / directory whose name is typed directly in the tree, or the entry
    /// renamed.
    pending: Option<PendingEntry>,
    /// The icon a new file's row shows (found at the last paint).
    file_icon: Option<IconId>,
    /// The theme's colors.
    palette: Palette,
}

/// An input row in the tree: the name of a new file or directory, under the `parent`
/// directory — or an entry's new name, edited in its own row. Its text is the tree's field
/// ([`ProjectTreeView::input`]).
#[derive(Debug)]
pub struct PendingEntry {
    pub parent: NodeId,
    pub is_dir: bool,
    /// The name is invalid (or already exists): the border is red.
    pub error: bool,
    /// The entry renamed (its row holds the field); `None`: a new entry.
    pub renaming: Option<NodeId>,
}

/// The shared tree, laid out as `style` says: several rows chosen, a scrollbar shown only
/// while used, marks yielding to the names, a name's field fitted to its row.
fn nodes(style: &ProjectTreeStyle) -> TreeView<NodeId> {
    TreeView::new(ListLook {
        row_height: style.row_height,
        indent: style.indent,
        multi: true,
        label_room: Some(LABEL_ROOM),
        bar_hides: true,
        snug_field: true,
        ..ListLook::default()
    })
}

impl ProjectTreeView {
    pub fn new(style: ProjectTreeStyle) -> Self {
        Self {
            marking: Marking::default(),
            texts: MarkTexts::default(),
            nodes: nodes(&style),
            style,
            bounds: Rect::default(),
            scale: 1.0,
            pending: None,
            file_icon: None,
            palette: Palette::dark(),
        }
    }

    /// `f` with the shared tree and the rows (no icons: those are drawn only by the paint).
    fn with_rows<R>(
        &mut self,
        tree: &mut FileTree,
        f: impl FnOnce(&mut TreeView<NodeId>, &FileRows<'_>) -> R,
    ) -> R {
        tree.refresh_visible();
        let rows = FileRows {
            tree,
            marking: &self.marking,
            texts: &self.texts,
            style: &self.style,
            look: None,
        };
        f(&mut self.nodes, &rows)
    }

    /// The theme's colors.
    pub fn set_palette(&mut self, palette: &Palette) {
        if self.palette != *palette {
            self.palette = palette.clone();
        }
    }

    /// A press on its scrollbar (when shown): the rows scrolled there. `true` if it was.
    pub fn bar_press(&mut self, p: Point) -> bool {
        self.nodes.list_mut().press_bar(p)
    }

    /// Its scrollbar's thumb dragged. `true` if it is.
    pub fn bar_drag(&mut self, p: Point) -> bool {
        self.nodes.list_mut().drag_bar(p).is_some()
    }

    pub fn bar_release(&mut self) -> bool {
        self.nodes.list_mut().release_bar()
    }

    /// The pointer over its scrollbar's lane: drawn with the rows' hover ([`Self::hover`]).
    pub fn bar_hover(&mut self, _p: Point) -> bool {
        false
    }

    /// When it next needs a frame: a folder sliding (now), its scrollbar fading.
    pub fn next_frame(&self) -> Option<std::time::Instant> {
        self.nodes.frame_deadline()
    }

    /// Starts creating a file / directory in `parent` (which must be expanded).
    pub fn begin_new(&mut self, parent: NodeId, is_dir: bool, tree: &mut FileTree) {
        self.pending = Some(PendingEntry { parent, is_dir, error: false, renaming: None });
        let icon = match (is_dir, self.file_icon) {
            (true, _) => RowIcon::Folder { name: "", color: self.style.folder },
            (false, Some(id)) => RowIcon::Icon { id, color: self.style.muted },
            (false, None) => RowIcon::None,
        };
        let hint = i18n::t(if is_dir { "files.new_folder" } else { "files.new_file" });
        self.nodes.begin_new(NewItem { under: Some(parent), folder: is_dir, icon, hint });
        self.reveal(parent, tree);
    }

    /// Starts renaming `id` in its own row: its name in the field, a file's without its
    /// extension selected (a folder's whole). The root has no row to rename.
    pub fn begin_rename(&mut self, id: NodeId, tree: &mut FileTree) -> bool {
        let path = tree.path(id);
        let Some(parent) = path.parent().and_then(|p| tree.find(p)) else { return false };
        let is_dir = tree.kind(id) == NodeKind::Directory;
        let name = tree.name(id);
        let stem = match name.rfind('.') {
            Some(dot) if dot > 0 && !is_dir => dot,
            _ => name.len(),
        };
        let mut input = TextInput::new(name);
        input.select(0..stem);
        self.pending = Some(PendingEntry { parent, is_dir, error: false, renaming: Some(id) });
        self.reveal(id, tree);
        self.nodes.list_mut().begin_edit_with(id, input);
        true
    }

    pub fn pending(&self) -> Option<&PendingEntry> {
        self.pending.as_ref()
    }

    pub fn pending_mut(&mut self) -> Option<&mut PendingEntry> {
        self.pending.as_mut()
    }

    /// The name typed for the new entry or the rename.
    pub fn input(&self) -> Option<&TextInput> {
        self.pending.as_ref().and(self.nodes.list().field())
    }

    pub fn input_mut(&mut self) -> Option<&mut TextInput> {
        self.pending.as_ref()?;
        self.nodes.list_mut().field_mut()
    }

    pub fn cancel_new(&mut self) -> Option<PendingEntry> {
        self.nodes.list_mut().cancel_edit();
        self.pending.take()
    }

    /// How many rows a page holds (Page Up / Down), at least one.
    pub fn page_rows(&self) -> usize {
        let row_h = self.row_height();
        if row_h <= 0.0 {
            return 1;
        }
        ((self.rows_area().size.height / row_h).floor() as usize).max(1)
    }

    pub fn selected(&self) -> Option<NodeId> {
        self.nodes.list().chosen().copied()
    }

    pub fn set_style(&mut self, style: ProjectTreeStyle) {
        if style == self.style {
            return;
        }
        // Another row height or indentation: the tree laid out anew (rare: a theme's).
        if (style.row_height, style.indent) != (self.style.row_height, self.style.indent) {
            let chosen = self.selected();
            self.nodes = nodes(&style);
            if let Some(id) = chosen {
                self.nodes.list_mut().choose(id);
            }
        }
        self.style = style;
    }

    pub fn bounds(&self) -> Rect {
        self.bounds
    }

    pub fn scale(&self) -> f32 {
        self.scale
    }

    pub fn set_bounds(&mut self, bounds: Rect, scale: f32) {
        self.bounds = bounds;
        self.scale = scale;
    }

    /// Only `id` selected (the others let go).
    pub fn select(&mut self, id: Option<NodeId>) {
        let list = self.nodes.list_mut();
        match id {
            Some(id) => list.choose(id),
            None => {
                list.cursor_mut().forget();
                list.clear_selection();
            }
        }
    }

    /// Selects the node and scrolls it into view at the next paint (the row must be shown).
    pub fn reveal(&mut self, id: NodeId, tree: &mut FileTree) {
        self.select(Some(id));
        self.with_rows(tree, |nodes, rows| nodes.reveal(id, rows));
    }

    pub fn scroll_by_pixels(&mut self, dy: f32, tree: &mut FileTree) -> bool {
        self.scroll_by(0.0, dy, tree)
    }

    /// Scrolls by `dy` (physical pixels; long names are cut short, never scrolled to
    /// sideways). `true` if it moved.
    pub fn scroll_by(&mut self, _dx: f32, dy: f32, _tree: &mut FileTree) -> bool {
        self.nodes.list_mut().scroll(dy)
    }

    /// The row under point `p` (physical pixels, as drawn last), chosen, and what the app
    /// does with it: a folder folds or opens (sliding), a file opens.
    pub fn click(&mut self, p: Point, tree: &mut FileTree) -> Option<TreeAction> {
        let id = self.node_at(p, tree)?;
        self.select(Some(id));
        Some(match tree.kind(id) {
            NodeKind::Directory => {
                self.with_rows(tree, |nodes, rows| nodes.folding(id, rows));
                TreeAction::Toggle(id)
            }
            NodeKind::File => TreeAction::Open(id),
        })
    }

    /// Whether row `id` is selected (alone or among others).
    pub fn is_selected(&self, id: NodeId) -> bool {
        self.nodes.list().is_selected(&id)
    }

    /// The rows selected that are shown, top to bottom (one hidden since — its folder
    /// collapsed, its entry gone — isn't).
    pub fn selection(&self, tree: &FileTree) -> Vec<NodeId> {
        let list = self.nodes.list();
        if list.selection().nth(1).is_none() {
            let shown = |id: &NodeId| tree.rows().iter().any(|r| r.id == *id);
            return self.selected().filter(shown).into_iter().collect();
        }
        tree.rows().iter().map(|r| r.id).filter(|id| list.is_selected(id)).collect()
    }

    /// A press with ⌘ / Ctrl (`toggle`): the row under `p` added to the selection or taken
    /// out of it; with ⇧: the rows from the last one clicked to it selected. Nothing opens.
    /// `false`: no row there.
    pub fn select_more(&mut self, p: Point, tree: &mut FileTree, toggle: bool) -> bool {
        if self.node_at(p, tree).is_none() {
            return false;
        }
        let mods = PressMods { primary: toggle, shift: !toggle, ..PressMods::default() };
        let event = self.with_rows(tree, |nodes, rows| nodes.click_with((p, mods), rows));
        matches!(event, Some(ListEvent::Chosen(_)))
    }

    /// Updates the row under the cursor (and its scrollbar). Returns `true` if a redraw is
    /// needed.
    pub fn hover(&mut self, p: Point, _tree: &mut FileTree) -> bool {
        self.nodes.hover(p)
    }

    /// The entry at row `n` shown, with where something of it is.
    fn shown(tree: &FileTree, (n, rect): (usize, Rect)) -> Option<(Rect, NodeId)> {
        tree.rows().get(n).map(|r| (rect, r.id))
    }

    /// The name under `p` if it was cut short to fit (its whole name is shown then).
    pub fn cut_name_at(&self, p: Point, tree: &FileTree) -> Option<(Rect, NodeId)> {
        Self::shown(tree, self.nodes.list().cut_at(p)?)
    }

    /// The entry whose note (on its row's right) is under `p`.
    pub fn note_at(&self, p: Point, tree: &FileTree) -> Option<(Rect, NodeId)> {
        let (n, k, rect) = self.nodes.list().decoration_at(p)?;
        if k != rows::NOTE {
            return None;
        }
        Self::shown(tree, (n, rect))
    }

    /// The entry whose mark (beside its name) is under `p`.
    pub fn mark_at(&self, p: Point, tree: &FileTree) -> Option<(Rect, NodeId)> {
        Self::shown(tree, self.nodes.list().after_at(p)?)
    }

    /// Highlights the folder a dragged entry would go into. `true` if it changed.
    pub fn set_drop_target(&mut self, id: Option<NodeId>) -> bool {
        self.nodes.list_mut().set_drop_target(id)
    }

    /// The row under point `p` (nothing selected), as drawn last; the row renamed is its
    /// field's (a click there edits the name).
    pub fn node_at(&self, p: Point, tree: &mut FileTree) -> Option<NodeId> {
        if !self.rows_area().contains(p) {
            return None;
        }
        tree.refresh_visible();
        let rows = FileRows {
            tree,
            marking: &self.marking,
            texts: &self.texts,
            style: &self.style,
            look: None,
        };
        let id = self.nodes.key_at(p, &rows)?;
        (self.nodes.list().edited() != Some(&id)).then_some(id)
    }

    /// What the user marked the project as (`None`: nothing).
    pub fn set_path_marks(&self, marks: Option<std::sync::Arc<PathMarks>>) {
        self.marking.set(marks);
    }

    /// `id`'s mark (see [`Marking::path_mark`]).
    #[cfg(test)]
    fn path_mark(&self, tree: &FileTree, id: NodeId) -> rows::RowMark {
        self.marking.path_mark(tree, id)
    }

    /// Where the rows are: the panel less its padding above and below.
    fn rows_area(&self) -> Rect {
        let pad = (PADDING * self.scale).round();
        let b = self.bounds;
        Rect::new(
            (b.min_x(), b.min_y() + pad),
            (b.size.width, (b.size.height - 2.0 * pad).max(0.0)),
        )
    }

    fn row_height(&self) -> f32 {
        (self.style.row_height * self.scale).round()
    }
}

#[cfg(test)]
#[path = "../tests/unit/tree_view.rs"]
mod tests;
