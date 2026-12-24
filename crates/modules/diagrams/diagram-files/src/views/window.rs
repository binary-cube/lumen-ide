//! The Diagrams window (a side panel): the project's diagrams — the `.drawio` files kept in
//! `<project dir>/diagrams/`, in their folders (real folders on disk: Git and draw.io see
//! them) — listed on a worker (bounded: depth, count, no links followed), read again when
//! something changes in that folder (the disk's watcher hears it as the project's: the
//! module says it's its own). A diagram clicked opens as a tab; a folder clicked folds.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use ui_components::ds::space;
use ui_components::ds::type_scale;

use i18n::t;
use kernel::{Point, Rect, Rgba};
use ui_components::list_view::{
    DropInto, EditKey, IconId, ListEvent, ListLook, ListSource, Row, RowIcon, SPRING_OPEN,
};
use ui_components::tools::panel::KeyReach;
use ui_components::tree_view::{Filter, Letters, Preset, TreePreset, TreeSource, TreeView};
use ui_components::{
    PanelButton, PanelContext, ToolPanel, ToolPanelAction, ViewerAction, ViewerPaint, ds,
};
use ui_kit::draw_text;
use workbench_model::{FileOpening, Opening, ProjectView};

mod keys;

use crate::application::diagram_files::{DiagramFiles, FilesMessage};
use reactive::{Seen, Store};

/// The folder named under "no diagrams": quieter than the muted line above it.
const FOLDER_ALPHA: f32 = 0.7;

pub use diagram_files_domain::{Entry, FOLDER};

/// The panel.

#[derive(Default)]
pub struct DiagramsPanel {
    /// The project's diagrams folder (`None`: no project).
    pub(crate) dir: Option<PathBuf>,
    pub(crate) entries: Vec<Entry>,
    /// Changes with every listing taken (the tree works its rows out again then).
    generation: u64,
    /// The entries as a tree (plan 116's `TreeView`): its filter, its folded folders, the row
    /// chosen and the keys', the mouse's, the scroll and its bar, a row renamed or dragged,
    /// kept by the entries' paths.
    pub(crate) tree: DiagramTree,
    /// The folder's entries and what the disk did (its model), taken at a poll.
    pub(crate) files: Store<DiagramFiles>,
    entries_seen: Seen,
    pub(crate) done_taken: usize,
    /// Something changed in the folder: listed again at the next poll.
    stale: Arc<AtomicBool>,
    /// Shown, not listed yet (its first paint lists it).
    unlisted: bool,
    pub(crate) waker: kernel::WakeSlot,
    subscriptions: Vec<kernel::Subscription>,
    /// The project's root and its events (what's deleted here is told there).
    pub(crate) root: Option<PathBuf>,
    pub(crate) events: Option<kernel::EventBus>,
    /// Where something new goes: the folder last clicked (or what a file clicked is in).
    pub(crate) current: Option<PathBuf>,
    /// The entry a menu was opened on.
    pub(crate) menu_target: Option<PathBuf>,
    /// What's asked of the app (a diagram opened, an entry renamed or moved).
    pub(crate) action: Option<ToolPanelAction>,
    /// The clicks of the press being held, read when it's let go (one browses a diagram, two
    /// keep it).
    pressed_clicks: u32,
    bounds: Rect,
    content_scale: f32,
}

/// How the window's tree is made: its filter field, its closed folders opening by
/// themselves under a drag.
pub(crate) struct DiagramLook;

impl TreePreset<PathBuf> for DiagramLook {
    fn made() -> TreeView<PathBuf> {
        let filter = Filter {
            placeholder: t("diagram_files.filter"),
            nothing: t("diagram_files.nothing_found"),
            letters: Letters::Jump,
            by_owner: false,
        };
        // A folder held under a drag opens by itself; a diagram rested on from the keys is
        // shown (plan 117).
        let look = ListLook {
            spring_open: Some(SPRING_OPEN),
            rest_after: Some(ui_components::list_view::REST_AFTER),
            ..ListLook::default()
        };
        TreeView::new(look).with_filter(filter)
    }
}

/// The window's tree: with its filter field (letters typed on the rows jump to a name), its
/// closed folders opening by themselves under a drag.
pub(crate) type DiagramTree = Preset<PathBuf, DiagramLook>;

/// The entries as the tree reads them (nothing copied): a folder by its name, a diagram by
/// its name without `.drawio`, with their icons.
pub(crate) struct Entries<'a> {
    entries: &'a [Entry],
    generation: u64,
    /// The diagram's icon and the colors (known at a paint; none: no icon drawn).
    look: Option<(IconId, Rgba, Rgba)>,
}

impl<'a> Entries<'a> {
    /// The entries without their looks: what the keys and the mouse read.
    pub(crate) fn bare(entries: &'a [Entry], generation: u64) -> Self {
        Self { entries, generation, look: None }
    }
}

impl ListSource for Entries<'_> {
    type Key = PathBuf;

    fn generation(&self) -> u64 {
        self.generation
    }

    fn len(&self) -> usize {
        self.entries.len()
    }

    fn key(&self, i: usize) -> PathBuf {
        self.entries.get(i).map(|e| e.path.clone()).unwrap_or_default()
    }

    /// Compared in place: painting asks it of every row shown.
    fn is_key(&self, i: usize, key: &PathBuf) -> bool {
        self.entries.get(i).map_or(key.as_os_str().is_empty(), |e| e.path == *key)
    }

    fn row(&self, i: usize) -> Row<'_> {
        let Some(e) = self.entries.get(i) else { return Row::new("") };
        let (label, icon) = match (e.is_dir, self.look) {
            (true, Some((_, folder, _))) => {
                (e.name.as_str(), RowIcon::Folder { name: &e.name, color: folder })
            }
            (false, Some((id, _, accent))) => {
                (crate::window_actions::stem(&e.name), RowIcon::Icon { id, color: accent })
            }
            (true, None) => (e.name.as_str(), RowIcon::None),
            (false, None) => (crate::window_actions::stem(&e.name), RowIcon::None),
        };
        Row::new(label).icon(icon)
    }
}

impl TreeSource for Entries<'_> {
    fn depth(&self, i: usize) -> usize {
        self.entries.get(i).map_or(0, |e| e.depth)
    }

    fn is_folder(&self, i: usize) -> bool {
        self.entries.get(i).is_some_and(|e| e.is_dir)
    }
}

impl std::fmt::Debug for DiagramsPanel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DiagramsPanel")
            .field("dir", &self.dir)
            .field("entries", &self.entries.len())
            .finish_non_exhaustive()
    }
}

impl DiagramsPanel {
    /// Shows the diagrams of folder `dir` (listed on the worker).
    pub fn show(&mut self, dir: PathBuf) {
        if self.dir.as_ref() == Some(&dir) {
            return;
        }
        self.dir = Some(dir.clone());
        self.files.send(FilesMessage::Show(dir));
        self.files.drain();
        self.entries.clear();
        self.generation = self.generation.wrapping_add(1);
        // Another folder: none of its folders closed, nothing chosen.
        self.tree = DiagramTree::default();
        // Listed at its first paint, once it can wake the app (never here, on the UI thread).
        self.unlisted = true;
    }

    /// The folder listed on the worker (a newer listing replaces one going).
    pub(crate) fn list(&mut self) {
        self.files.set_waker(&Some(self.waker.waker()));
        self.files.send(FilesMessage::List);
        self.files.drain();
    }

    /// A listing is going (its rows not in yet).
    pub(crate) fn listing(&self) -> bool {
        self.files.model().listing
    }

    /// The entries as the tree reads them (`look`: the diagram's icon and the colors, for a
    /// paint).
    pub(crate) fn source(&self, look: Option<(IconId, Rgba, Rgba)>) -> Entries<'_> {
        Entries { look, ..Entries::bare(&self.entries, self.generation) }
    }

    /// The entry under `p` (its place in the entries), as drawn last.
    pub(crate) fn entry_at(&self, p: Point) -> Option<usize> {
        let path = self.tree.key_at(p, &self.source(None))?;
        self.entries.iter().position(|e| e.path == path)
    }

    /// The rows drawn last: where, which entry (its place in the entries).
    #[cfg(test)]
    pub(crate) fn drawn_rows(&self) -> Vec<(Rect, usize)> {
        self.tree
            .list()
            .drawn()
            .iter()
            .filter_map(|(r, _)| self.entry_at(r.center()).map(|i| (*r, i)))
            .collect()
    }

    /// The folder a drop `into` means: a folder, or the diagrams' own at the top.
    fn folder_of_drop(&self, into: &DropInto<PathBuf>) -> Option<PathBuf> {
        match into {
            DropInto::Folder(dir) => Some(dir.clone()),
            DropInto::Top => self.dir.clone(),
            // Beside a row (never offered: the names keep their order): into its folder.
            DropInto::Before(path) | DropInto::After(path) => path.parent().map(Path::to_path_buf),
        }
    }

    /// What a row's event asks: a folder folded is where something new goes, a diagram
    /// opened (its folder then is), an entry dropped moved there (never into itself, nor
    /// where it already is), a name typed checked and applied.
    fn act(&mut self, (event, opening): (ListEvent<PathBuf>, Opening)) -> Option<ToolPanelAction> {
        match event {
            ListEvent::Toggled(dir) => {
                self.current = Some(dir);
                None
            }
            // A click browses it (its group's provisional tab), two keep it.
            ListEvent::Opened(path) => {
                self.current = Some(path.parent().map(Path::to_path_buf).unwrap_or_default());
                let asked = FileOpening::of(path).opening(opening);
                Some(ToolPanelAction::View(ViewerAction::Open(asked)))
            }
            ListEvent::Dropped { from, into } => {
                let into = self.folder_of_drop(&into)?;
                Some(ToolPanelAction::Move { from, into })
            }
            ListEvent::Renamed { key, name } => self.renamed(&key, &name),
            ListEvent::Chosen(_) | ListEvent::Created { .. } | ListEvent::Checked(_) => None,
        }
    }
}

impl DiagramsPanel {
    /// The name being typed when it was left (a press elsewhere, a drag, the keyboard gone):
    /// applied as ↵ applies it.
    fn apply_left_edit(&mut self) {
        let Some(event) = self.tree.list_mut().take_left_edit() else { return };
        if let Some(action) = self.act((event, Opening::Kept)) {
            self.action = Some(action);
        }
    }
}

impl ToolPanel for DiagramsPanel {
    fn update(&mut self, _ctx: &PanelContext<'_>) {}

    fn set_data(&mut self, data: &dyn std::any::Any) {
        let Some(view) = data.downcast_ref::<ProjectView>() else { return };
        let Some(root) = view.queries.as_ref().map(|q| q.root()) else { return };
        let dir = kernel::paths::project_data(&root).join(FOLDER);
        self.root = Some(root);
        self.events = Some(view.events.clone());
        // What changes in the folder (made, removed, renamed): listed again.
        let (stale, waker, inside) = (Arc::clone(&self.stale), self.waker.clone(), dir.clone());
        self.subscriptions =
            vec![view.events.subscribe(move |e: &workspace::events::EntriesChanged| {
                if e.paths.iter().any(|p| p.starts_with(&inside) || inside.starts_with(p)) {
                    stale.store(true, Ordering::Release);
                    waker.wake();
                }
            })];
        self.show(dir);
    }

    fn poll(&mut self) -> bool {
        if self.stale.swap(false, Ordering::AcqRel) {
            self.list();
        }
        self.files.drain();
        self.take_done();
        self.glance_rested();
        if !self.entries_seen.changed(self.files.model().entries.stamp()) {
            return false;
        }
        self.entries = self.files.model().entries.get().clone();
        self.generation = self.generation.wrapping_add(1);
        self.tree.list_mut().hover_out();
        true
    }

    /// New Diagram, New Folder (in the folder last clicked).
    fn header(&self) -> Option<Vec<PanelButton>> {
        let button = |id, icon, key: &str| PanelButton { id, icon, tooltip: t(key), group: 0 };
        Some(vec![
            button("new-diagram", "plus", "diagram_files.new_diagram"),
            button("new-folder", "folder-plus", "diagram_files.new_folder"),
        ])
    }

    fn header_action(&mut self, id: &str) -> Option<ToolPanelAction> {
        match id {
            "new-diagram" => self.create(false),
            "new-folder" => self.create(true),
            _ => {}
        }
        None
    }

    fn take_action(&mut self) -> Option<ToolPanelAction> {
        self.action.take()
    }

    fn menu_at(&mut self, p: Point) -> Option<Vec<ui_components::ViewMenuEntry>> {
        self.row_menu(p)
    }

    fn menu_command(&mut self, id: &str) -> bool {
        self.row_command(id)
    }

    /// A name being typed, the filter typed in.
    fn wants_text(&self) -> bool {
        self.tree.list().is_editing() || self.tree.typing()
    }

    fn text_input(&mut self, text: &str) -> bool {
        self.tree.list_mut().edit_text(text) || self.tree.text_input(text)
    }

    fn edit_key(&mut self, key: ui_components::ViewerKey) -> bool {
        self.edit_key_with(key, KeyReach::default())
    }

    /// A name being typed takes the keys (↵ renames); then the filter (Tab to it and back,
    /// Esc empties it); otherwise its rows.
    fn edit_key_with(&mut self, key: ui_components::ViewerKey, reach: KeyReach) -> bool {
        match self.tree.list_mut().edit_key(key) {
            EditKey::Ignored if !self.tree.list().is_editing() => {
                self.tree.field_key(key, reach) || self.row_key(key)
            }
            EditKey::Ignored => false,
            EditKey::Taken => true,
            EditKey::Done(event) => {
                if let Some(action) = self.act((event, Opening::Kept)) {
                    self.action = Some(action);
                }
                true
            }
        }
    }

    /// The keyboard went elsewhere: a name being typed kept as ↵ would.
    fn focus_lost(&mut self) {
        self.tree.list_mut().focus_lost();
        self.apply_left_edit();
    }

    /// Clicked into, it takes the keys (its rows move with the arrows).
    fn takes_keys(&self) -> bool {
        true
    }

    /// Letters typed on the rows: the next entry whose name starts with them.
    fn text_on_rows(&mut self, text: &str) -> bool {
        let source = Entries::bare(&self.entries, self.generation);
        !self.tree.list().is_editing() && self.tree.text_on_rows(text, &source)
    }

    /// A diagram opened from the keys: its tab takes the keyboard.
    fn keeps_keyboard(&mut self) -> bool {
        self.tree.list_mut().keeps_keyboard()
    }

    fn paint(&mut self, ctx: ViewerPaint<'_>) {
        // Whether it has the keyboard: the app's word (the chosen row's accent).
        self.tree.follow_focus(ctx.focused);
        // Listed before the waker was known (its first paint): now it can wake.
        self.waker.set(ctx.waker.as_ref());
        if std::mem::take(&mut self.unlisted) {
            self.list();
        }
        self.bounds = ctx.bounds;
        self.content_scale = ctx.scale;
        let ds = ds::Ctx::new(ctx.palette, ctx.scale);
        let p = ctx.palette;
        let font = ds.ui_font(type_scale::BODY);
        if self.entries.is_empty() {
            let layer = ctx.scene.push_layer(Some(ctx.bounds));
            if self.dir.is_some() && !self.listing() {
                let lines = [
                    (t("diagram_files.none"), p.text_muted),
                    (
                        format!("{}/{FOLDER}/", kernel::brand::PROJECT_DIR),
                        p.text_muted.with_alpha(FOLDER_ALPHA),
                    ),
                ];
                let mut y = ctx.bounds.min_y() + ds.px(space::XL);
                for (line, color) in lines {
                    let shaped = ctx.text.shape_line(&line, &font);
                    let x = (ctx.bounds.center().x - shaped.width / 2.0).round();
                    draw_text(layer, (&shaped, (x, (y + font.size).round()), color));
                    y += font.size * 1.6;
                }
            }
            return;
        }
        // The rows (plan 116's `TreeView`): their icons and colors from the theme; a name being
        // edited, a row dragged, drawn by it.
        let diagram = ctx.icons.id("diagram").unwrap_or_else(|| ctx.icons.id_or_file("file"));
        let source = Entries {
            entries: &self.entries,
            generation: self.generation,
            look: Some((diagram, p.folder_icon, p.accent)),
        };
        let mut pen = ds::ScenePen { scene: ctx.scene, text: ctx.text, icons: ctx.icons, ds: &ds };
        self.tree.paint(&mut pen, (ctx.bounds, &source));
    }

    fn scroll(&mut self, dy: f32) -> bool {
        self.tree.list_mut().scroll(dy)
    }

    /// A row clicked: a folder folds (and is where something new goes), a diagram opens.
    fn click(&mut self, p: Point) -> Option<ToolPanelAction> {
        let source = Entries::bare(&self.entries, self.generation);
        let event = self.tree.click(p, &source);
        self.apply_left_edit();
        self.act((event?, Opening::Provisional))
    }

    /// A row (or the scrollbar): a click once released, a drag if it moves first.
    fn press(&mut self, p: Point, clicks: u32) -> Option<ToolPanelAction> {
        self.pressed_clicks = clicks;
        let source = Entries::bare(&self.entries, self.generation);
        // Below the rows: a name being typed kept as ↵ would, nothing else.
        if !self.tree.press(p, &source) {
            self.tree.list_mut().leave_edit();
        }
        self.apply_left_edit();
        None
    }

    /// The row pressed dragged: where it may go is a folder other than its own and not
    /// inside itself.
    fn drag(&mut self, p: Point) -> bool {
        let source = Entries::bare(&self.entries, self.generation);
        let dir = self.dir.clone();
        let accepts = |from: &PathBuf, into: &DropInto<PathBuf>| {
            let into = match into {
                DropInto::Folder(folder) => Some(folder),
                DropInto::Top => dir.as_ref(),
                DropInto::Before(_) | DropInto::After(_) => None,
            };
            into.is_some_and(|d| !d.starts_with(from) && from.parent() != Some(d.as_path()))
        };
        let moved = self.tree.drag(p, &source, &accepts);
        self.apply_left_edit();
        moved
    }

    fn release(&mut self) -> bool {
        let source = Entries::bare(&self.entries, self.generation);
        let released = self.tree.release(&source);
        self.apply_left_edit();
        let opening = Opening::of_clicks(std::mem::take(&mut self.pressed_clicks));
        if let Some(action) = released.event.and_then(|e| self.act((e, opening))) {
            self.action = Some(action);
        }
        released.held
    }

    // Its tree asks for its own frames while it's drawn (a fold sliding, its scrollbar fading).

    fn hover(&mut self, p: Point) -> bool {
        self.tree.hover(p)
    }

    fn clickable(&self, p: Point) -> bool {
        self.entry_at(p).is_some() || self.tree.cursor_at(p).is_some()
    }

    /// Over the filter: its text's cursor (a hand on ×).
    fn cursor_at(&self, p: Point) -> Option<ui_components::ViewerCursor> {
        self.tree.cursor_at(p)
    }

    /// What's selected in the filter, for copy.
    fn selected_text(&self) -> Option<String> {
        self.tree.selected_text()
    }

    /// The filter's editing commands (⌘A, ⌘X, ⌘Z, paste) while it has the keys.
    fn command(&mut self, id: &str) -> bool {
        self.tree.field_command(id)
    }
}

#[cfg(test)]
#[path = "../../tests/unit/views/window.rs"]
mod tests;
