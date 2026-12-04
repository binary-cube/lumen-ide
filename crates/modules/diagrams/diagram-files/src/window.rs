//! The Diagrams window (a side panel): the project's diagrams — the `.drawio` files kept in
//! `<project dir>/diagrams/`, in their folders (real folders on disk: Git and draw.io see
//! them) — listed on a worker (bounded: depth, count, no links followed), read again when
//! something changes in that folder (the disk's watcher hears it as the project's: the
//! module says it's its own). A diagram clicked opens as a tab; a folder clicked folds.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use ui_components::ds::Pen;

use i18n::t;
use kernel::{Point, Rect};
use ui_components::tree::{EntryIcon, EntryLayout, entry_icon};
use ui_components::{
    EdgeScrollbar, PanelButton, PanelContext, ToolPanel, ToolPanelAction, ViewerPaint, ds,
};
use ui_kit::draw_text;
use workbench_model::ProjectView;

mod keys;

use crate::application::diagram_files::{DiagramFiles, FilesMessage};
use reactive::{Seen, Store};

pub use diagram_files_domain::{Entry, FOLDER};
/// A row's height and a level's indentation (logical pixels).
const ROW_H: f32 = 28.0;
const INDENT: f32 = 16.0;
/// The folder a dragged entry would go into: its accent fill and edge (alphas).
const TARGET_FILL: f32 = 0.12;
const TARGET_EDGE: f32 = 0.6;

/// The panel.

#[derive(Default)]
pub struct DiagramsPanel {
    /// The project's diagrams folder (`None`: no project).
    pub(crate) dir: Option<PathBuf>,
    pub(crate) entries: Vec<Entry>,
    /// Folded folders.
    folded: HashSet<PathBuf>,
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
    /// The rows drawn: where, which entry.
    rows: Vec<(Rect, usize)>,
    /// The project's root and its events (what's deleted here is told there).
    pub(crate) root: Option<PathBuf>,
    pub(crate) events: Option<kernel::EventBus>,
    /// Where something new goes: the folder last clicked (or what a file clicked is in).
    pub(crate) current: Option<PathBuf>,
    /// An entry being renamed in its row.
    pub(crate) renaming: Option<(PathBuf, ui_kit::TextInput)>,
    /// The entry a menu was opened on.
    pub(crate) menu_target: Option<PathBuf>,
    /// What's asked of the app (a diagram opened, an entry renamed or moved).
    pub(crate) action: Option<ToolPanelAction>,
    hovered: Option<usize>,
    /// A row pressed (its entry, where): a click on release, a drag once it moves.
    pressed: Option<(PathBuf, Point)>,
    /// An entry being dragged: where the mouse is and the folder it would go into.
    dragging: Option<Dragging>,
    scroll: f32,
    content_h: f32,
    /// The list's scrollbar, along its right edge.
    bar: EdgeScrollbar,
    bounds: Rect,
    content_scale: f32,
    /// The row chosen (its entry's path: a listing again keeps it), and whether the rows have
    /// the keys.
    cursor: ui_components::row_keys::Cursor<PathBuf>,
    /// The letters typed on the rows a moment ago (they jump to a name).
    ahead: ui_components::row_keys::TypeAhead,
}

/// An entry being dragged (see [`DiagramsPanel::drag_to`]).
#[derive(Debug, Clone)]
pub(crate) struct Dragging {
    pub(crate) path: PathBuf,
    pub(crate) at: Point,
    /// The folder it would go into (`None`: nowhere it can go — itself, where it is).
    pub(crate) into: Option<PathBuf>,
}

/// How far the mouse moves before a press becomes a drag (logical pixels).
const DRAG_START: f32 = 4.0;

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
        self.folded.clear();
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

    /// The entries shown: those whose folders aren't folded.
    fn visible(&self) -> Vec<usize> {
        let mut out = Vec::new();
        let mut hidden_below: Option<usize> = None;
        for (i, e) in self.entries.iter().enumerate() {
            if let Some(depth) = hidden_below {
                if e.depth > depth {
                    continue;
                }
                hidden_below = None;
            }
            out.push(i);
            if e.is_dir && self.folded.contains(&e.path) {
                hidden_below = Some(e.depth);
            }
        }
        out
    }

    pub(crate) fn entry_at(&self, p: Point) -> Option<usize> {
        self.rows.iter().find(|(r, _)| r.contains(p)).map(|(_, i)| *i)
    }

    /// The pressed entry dragged to `p` (past a few pixels): the folder under the mouse
    /// (a diagram's own folder, the diagrams folder below the rows) is where it would go —
    /// never into itself, nor where it already is. `true`: a redraw.
    fn drag_to(&mut self, p: Point) -> bool {
        let Some((path, from)) = self.pressed.clone() else { return false };
        let scale = (self.content_scale).max(1.0);
        if self.dragging.is_none()
            && (p.x - from.x).abs().max((p.y - from.y).abs()) < DRAG_START * scale
        {
            return false;
        }
        let into = match self.entry_at(p).and_then(|i| self.entries.get(i)) {
            Some(e) if e.is_dir => Some(e.path.clone()),
            Some(e) => e.path.parent().map(Path::to_path_buf),
            None if self.bounds.contains(p) => self.dir.clone(),
            None => None,
        };
        let into =
            into.filter(|dir| !dir.starts_with(&path) && path.parent() != Some(dir.as_path()));
        self.renaming = None;
        self.dragging = Some(Dragging { path, at: p, into });
        true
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
        if !self.entries_seen.changed(self.files.model().entries.stamp()) {
            return false;
        }
        self.entries = self.files.model().entries.get().clone();
        self.hovered = None;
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

    fn wants_text(&self) -> bool {
        self.renaming.is_some()
    }

    fn text_input(&mut self, text: &str) -> bool {
        let Some((_, input)) = self.renaming.as_mut() else { return false };
        input.insert(text.lines().next().unwrap_or_default());
        true
    }

    /// A name being typed takes the keys; otherwise its rows do.
    fn edit_key(&mut self, key: ui_components::ViewerKey) -> bool {
        if self.renaming.is_some() {
            return self.rename_key(key);
        }
        self.row_key(key)
    }

    fn focus_lost(&mut self) {
        self.renaming = None;
        self.cursor.focus_lost();
        self.ahead.reset();
    }

    /// Clicked into, it takes the keys (its rows move with the arrows).
    fn takes_keys(&self) -> bool {
        true
    }

    /// Letters typed on the rows: the next entry whose name starts with them.
    fn text_on_rows(&mut self, text: &str) -> bool {
        self.renaming.is_none() && self.type_ahead(text)
    }

    /// A diagram opened from the keys: its tab takes the keyboard.
    fn keeps_keyboard(&mut self) -> bool {
        self.cursor.keeps_keyboard()
    }

    fn paint(&mut self, ctx: ViewerPaint<'_>) {
        // Whether it has the keyboard: the app's word (the chosen row's accent).
        self.cursor.follow_focus(ctx.focused);
        // Listed before the waker was known (its first paint): now it can wake.
        self.waker.set(ctx.waker.as_ref());
        if std::mem::take(&mut self.unlisted) {
            self.list();
        }
        self.bounds = ctx.bounds;
        self.content_scale = ctx.scale;
        let ds = ds::Ctx::new(ctx.palette, ctx.scale);
        let p = ctx.palette;
        let layer = ctx.scene.push_layer(Some(ctx.bounds));
        let font = ds.ui_font(0.0);
        self.rows.clear();
        let visible = self.visible();
        if visible.is_empty() {
            if self.dir.is_some() && !self.listing() {
                let lines = [
                    (t("diagram_files.none"), p.text_muted),
                    (
                        format!("{}/{FOLDER}/", kernel::brand::PROJECT_DIR),
                        p.text_muted.with_alpha(0.7),
                    ),
                ];
                let mut y = ctx.bounds.min_y() + ds.px(24.0);
                for (line, color) in lines {
                    let shaped = ctx.text.shape_line(&line, &font);
                    let x = (ctx.bounds.center().x - shaped.width / 2.0).round();
                    draw_text(layer, (&shaped, (x, (y + font.size).round()), color));
                    y += font.size * 1.6;
                }
            }
            // Nothing to scroll: its bar takes no press.
            self.content_h = 0.0;
            self.bar.paint(ctx.scene, (p, ctx.scale), (ctx.bounds, 0.0, 0.0));
            return;
        }
        let layout = EntryLayout::new(ctx.scale, ROW_H, INDENT);
        let row_h = ds.px(ROW_H);
        self.content_h = row_h * visible.len() as f32;
        let max_scroll = (self.content_h - ctx.bounds.size.height).max(0.0);
        self.scroll = self.scroll.clamp(0.0, max_scroll);
        let diagram = ctx.icons.id("diagram").unwrap_or_else(|| ctx.icons.id_or_file("file"));
        for (n, &i) in visible.iter().enumerate() {
            let top = ctx.bounds.min_y() + row_h * n as f32 - self.scroll;
            if top + row_h < ctx.bounds.min_y() || top > ctx.bounds.max_y() {
                continue;
            }
            let row = Rect::new((ctx.bounds.min_x(), top), (ctx.bounds.size.width, row_h));
            self.rows.push((row, i));
            let e = &self.entries[i];
            // Where what's dragged would go: lit (the hover would mislead meanwhile).
            let target = self.dragging.as_ref().and_then(|d| d.into.as_ref()) == Some(&e.path);
            let hovered = self.hovered == Some(i) && self.dragging.is_none();
            let lit = ds::RowHighlight::new(target, hovered)
                .radius(layout.pill_radius() / ctx.scale)
                .selected_alpha(TARGET_FILL)
                .hover(ds::HoverFill::Tree);
            let lit = if target { lit.outline(p.accent.with_alpha(TARGET_EDGE)) } else { lit };
            let pill = layout.pill(ctx.bounds, top);
            // The row chosen: the accent while the window has the keys, grey otherwise.
            if let Some(chosen) = self.cursor.highlight(&e.path) {
                chosen.radius(layout.pill_radius() / ctx.scale).paint(layer, &ds, pill);
            }
            lit.paint(layer, &ds, pill);
            let x = layout.x(ctx.bounds.min_x(), e.depth);
            let entry = if e.is_dir {
                EntryIcon::Folder {
                    name: &e.name,
                    expanded: !self.folded.contains(&e.path),
                    color: p.folder_icon,
                }
            } else {
                EntryIcon::File { icon: diagram, color: p.accent }
            };
            let icon = entry_icon(
                (layer, ctx.icons),
                (&layout, (x, top)),
                (entry, (p.text_muted, &|c| c)),
            );
            let label_x = layout.label_x(icon);
            // A diagram by its name without `.drawio`.
            let name =
                if e.is_dir { e.name.as_str() } else { crate::window_actions::stem(&e.name) };
            let room = (ctx.bounds.max_x() - label_x - ds.px(8.0)).max(0.0);
            // Being renamed: its field in the label's place.
            if let Some((_, input)) = self.renaming.as_ref().filter(|(at, _)| *at == e.path) {
                let field = Rect::new(
                    (label_x - ds.px(4.0), top + ds.px(3.0)),
                    (room + ds.px(4.0), row_h - ds.px(6.0)),
                );
                let style = crate::window_actions::field_style(ctx.palette, &ds, font.clone());
                input.paint((layer, ctx.text), (field, true), ("", &style));
                continue;
            }
            let label = ds::ellipsize(ctx.text, (name, &font), room);
            let shaped = ctx.text.shape_line(&label, &font);
            draw_text(
                layer,
                (&shaped, (label_x, (top + row_h / 2.0 + font.size * 0.35).round()), p.text),
            );
        }
        self.bar.paint(ctx.scene, (p, ctx.scale), (ctx.bounds, self.content_h, self.scroll));
        // What's dragged follows the mouse, over the rows.
        if let Some(drag) = &self.dragging
            && let Some(e) = self.entries.iter().find(|e| e.path == drag.path)
        {
            let (icon, color) =
                if e.is_dir { ("folder", p.folder_icon) } else { ("diagram", p.accent) };
            let name =
                if e.is_dir { e.name.as_str() } else { crate::window_actions::stem(&e.name) };
            let top = ctx.scene.push_layer(Some(ctx.bounds));
            let lead = ui_components::drag_card::Lead::Icon(ctx.icons.id_or_file(icon), color);
            ui_components::drag_card::paint(
                &mut Pen { layer: top, text: ctx.text, icons: ctx.icons, ds: &ds },
                (lead, name),
                drag.at,
            );
        }
    }

    fn scroll(&mut self, dy: f32) -> bool {
        let before = self.scroll;
        let max = (self.content_h - self.bounds.size.height).max(0.0);
        self.scroll = (self.scroll + dy).clamp(0.0, max);
        self.scroll != before
    }

    fn click(&mut self, p: Point) -> Option<ToolPanelAction> {
        let e = self.entries.get(self.entry_at(p)?)?.clone();
        self.renaming = None;
        self.cursor.click(e.path.clone());
        let parent = e.path.parent().map(Path::to_path_buf).unwrap_or_default();
        self.current = Some(if e.is_dir { e.path.clone() } else { parent });
        if e.is_dir {
            if !self.folded.remove(&e.path) {
                self.folded.insert(e.path);
            }
            return None;
        }
        Some(ToolPanelAction::Open { path: e.path, line: 0 })
    }

    /// A row: a click once released (a drag if it moves first).
    fn press(&mut self, p: Point, _clicks: u32) -> Option<ToolPanelAction> {
        if let Some(offset) = self.bar.press(p) {
            self.scroll = offset;
            return None;
        }
        match self.entry_at(p).and_then(|i| self.entries.get(i)) {
            Some(e) => {
                self.pressed = Some((e.path.clone(), p));
                None
            }
            None => self.click(p),
        }
    }

    fn drag(&mut self, p: Point) -> bool {
        if self.bar.is_dragging() {
            let Some(offset) = self.bar.drag(p) else { return false };
            return std::mem::replace(&mut self.scroll, offset) != offset;
        }
        self.drag_to(p)
    }

    fn release(&mut self) -> bool {
        if self.bar.release() {
            return true;
        }
        let pressed = self.pressed.take();
        if let Some(drag) = self.dragging.take() {
            if let Some(into) = drag.into {
                self.action = Some(ToolPanelAction::Move { from: drag.path, into });
            }
            return true;
        }
        let Some((_, at)) = pressed else { return false };
        if let Some(action) = self.click(at) {
            self.action = Some(action);
        }
        true
    }

    fn hover(&mut self, p: Point) -> bool {
        let bar = self.bar.hover(p);
        let at = self.entry_at(p).filter(|_| !self.bar.contains(p));
        (std::mem::replace(&mut self.hovered, at) != at) | bar
    }

    fn clickable(&self, p: Point) -> bool {
        self.entry_at(p).is_some()
    }
}

#[cfg(test)]
#[path = "../tests/unit/window.rs"]
mod tests;
