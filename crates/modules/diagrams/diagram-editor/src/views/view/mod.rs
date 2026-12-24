//! A `.drawio` file's tab: the file read on a worker, its page drawn — the sheet and its
//! grid, the shapes and edges from their tiles, the texts by the text system over them — and
//! its pages as tabs at the bottom. Panned with the wheel (or ⌥ and a drag), zoomed around
//! the mouse (fitted to the view when it opens); edited with the mouse and the keys
//! ([`gesture`]), each edit a step of its history, saved over the file. Read again when the
//! file changes on disk (what it already shows changes nothing; unsaved changes are kept).

mod lock;
mod paint;
use std::path::PathBuf;
use std::sync::Arc;
use ui_components::Selecting;
use ui_components::TextEditing as _;

use diagram_model::Diagram;
use i18n::{t, tr};
use kernel::{Point, Rect, Rgba};
use render_api::Quad;
use text_layout::TextSystem;
use ui_components::ds::{self, Ctx};
use ui_components::tab_strip::{self, PillTab};
use ui_components::{PressMods, ViewMemory, Viewer, ViewerAction, ViewerCursor, ViewerPaint};
use ui_kit::draw_text;

use crate::application::diagram_file::{DiagramFile, FileMessage, fingerprint};
use crate::camera::Camera;
use crate::drawing::{Drawing, Text, Theme, draw};
use crate::tiles::{Place, Tiles};
use reactive::{Handoff, Seen, Store};

mod clipboard;
mod connect;
mod draw;
mod export;
mod gesture;
mod menu;
mod palette;
mod parts;
mod properties;
mod quick;
mod text;
mod toolbar;
mod typing;

use gesture::Gesture;

/// What a page's drawing was made from: the document's version, the page, the theme's colors.
type DrawnFrom = (u64, usize, [[u8; 4]; 4]);

/// The texts laid out for (a drawing's generation, a zoom): each one's lines and their height.
type LaidTexts = ((u64, u64), Vec<(i32, Vec<Option<Laid>>)>);

/// A text laid out: its lines, their height.
type Laid = Arc<(Vec<crate::texts::Laid>, f32)>;

/// The text steps kept laid out (a zoom back and forth lays nothing out again).
const LAID_STEPS: usize = 3;

/// The page tabs' bar's height (logical pixels).
const TABS_H: f32 = 30.0;
/// The room before the first page's tab (logical pixels).
const TABS_INSET: f32 = 8.0;

/// A `.drawio` file's view.
pub struct DiagramView {
    path: PathBuf,
    /// The file read and exported (its model): what it read taken once, the exports' ends
    /// taken in order.
    pub(crate) file: Store<DiagramFile>,
    read_seen: Seen,
    exports_taken: usize,
    diagram: Option<Diagram>,
    /// What the file held when last read (read again the same: nothing changes).
    text: Option<u64>,
    error: Option<String>,
    page: usize,
    /// The page drawn, and what it was drawn from.
    drawing: Option<(Arc<Drawing>, DrawnFrom)>,
    generation: u64,
    camera: Camera,
    /// Fitted to the view once its first page is drawn.
    fitted: bool,
    tiles: Tiles,
    waker: kernel::WakeSlot,
    bounds: Rect,
    scale: f32,
    /// The page tabs' boxes (from the last paint).
    tabs: Vec<(Rect, usize)>,
    /// The cells chosen (their ids), the first the one acted on.
    selection: Vec<String>,
    /// The mouse pressed and moving.
    gesture: Option<Gesture>,
    /// Locked (read-only): cells are chosen, never changed.
    locked: bool,
    /// A cell's text being edited in place.
    editing: Option<text::Editing>,
    /// The shape under the mouse (its connection points shown).
    hovered: Option<String>,
    /// The shapes palette on the left.
    palette: palette::Palette,
    show_palette: bool,
    /// The properties panel on the right.
    props: properties::Props,
    show_properties: bool,
    /// The bar's buttons (from the last paint).
    tools: Vec<(Rect, toolbar::Tool)>,
    /// The quick style bar as last painted (its area and buttons): what the mouse is over
    /// is read from it, never worked out again at each move.
    quick_bar: Option<(Rect, Vec<(Rect, quick::Quick)>)>,
    /// The drawing tool chosen (Select: the usual), and whether it stays after a shape.
    draw: draw::Draw,
    draw_kept: bool,
    /// The texts laid out, each when first drawn, for (the drawing's generation, the zoom,
    /// the font).
    laid: LaidTexts,
    /// The page's shapes counted (for the status bar): the version and page they were for.
    shapes: std::cell::Cell<Option<(u64, usize, usize)>>,
    /// The model's memory weighed (for the Task Manager): the version it was for.
    weighed: std::cell::Cell<Option<(u64, u64)>>,
    /// What it tells the user (taken by the app).
    notices: Vec<workbench_model::Notification>,
    /// The export asked for (its format), until where to is chosen.
    export_as: Option<crate::export::Format>,
    /// What's asked of the app (the "Save As" dialog), taken by it.
    action: Option<ViewerAction>,
    /// Every tile in view was there at the last paint.
    whole: bool,
    /// Its parts' state of use (see [`DiagramView::with_controls`]).
    controls: ui_components::control::Controls,
}

impl std::fmt::Debug for DiagramView {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DiagramView")
            .field("path", &self.path)
            .field("page", &self.page)
            .finish_non_exhaustive()
    }
}

/// The colors a diagram's defaults take in `palette`.
fn theme_of(palette: &ui_components::Palette) -> Theme {
    Theme {
        canvas: palette.editor_background,
        fill: palette.input_background,
        stroke: palette.text_muted,
        text: palette.text,
    }
}

impl DiagramView {
    /// The view of `path`, its reading started.
    pub fn open(path: PathBuf) -> Self {
        let file = Store::new(DiagramFile::new(crate::store(), path.clone()));
        let mut view = Self {
            path,
            file,
            read_seen: Seen::new(),
            exports_taken: 0,
            diagram: None,
            text: None,
            error: None,
            page: 0,
            drawing: None,
            generation: 0,
            camera: Camera::default(),
            fitted: false,
            tiles: Tiles::default(),
            waker: kernel::WakeSlot::default(),
            bounds: Rect::default(),
            scale: 1.0,
            tabs: Vec::new(),
            selection: Vec::new(),
            gesture: None,
            locked: false,
            editing: None,
            hovered: None,
            palette: palette::Palette::default(),
            show_palette: true,
            draw: draw::Draw::default(),
            quick_bar: None,
            draw_kept: false,
            props: properties::Props::default(),
            show_properties: true,
            tools: Vec::new(),
            shapes: std::cell::Cell::new(None),
            weighed: std::cell::Cell::new(None),
            notices: Vec::new(),
            laid: ((0, 0), Vec::new()),
            export_as: None,
            action: None,
            whole: true,
            controls: ui_components::control::Controls::default(),
        };
        view.start_reading();
        view
    }

    /// The file read on the worker (its answer taken at the next poll).
    fn start_reading(&mut self) {
        self.file.set_waker(&Some(self.waker.waker()));
        self.file.send(FileMessage::Read);
        self.file.drain();
    }

    /// The read file taken. `true`: something to draw.
    fn take_read(&mut self) -> bool {
        self.file.drain();
        // A read older than the last one started (or than a save) never comes: it's old.
        if !self.read_seen.changed(self.file.model().read.stamp()) {
            return false;
        }
        let Some(read) = self.file.model().read.get().as_ref().and_then(Handoff::take) else {
            return false;
        };
        match read {
            Ok((print, doc)) => {
                if self.text == Some(print) {
                    return false;
                }
                // Changed on disk under unsaved changes: they're kept (a save writes over it).
                if self.diagram.as_ref().is_some_and(Diagram::is_dirty) {
                    let name = self
                        .path
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_default();
                    self.notices.push(workbench_model::Notification::warning(tr!(
                        "diagram_editor.changed_on_disk",
                        name = name
                    )));
                    return false;
                }
                self.text = Some(print);
                self.page = self.page.min(doc.pages.len().saturating_sub(1));
                self.diagram = Some(Diagram::new(doc));
                self.error = None;
                self.drawing = None;
            }
            Err(why) => {
                tracing::warn!(path = %self.path.display(), error = %why, "a diagram can't be read");
                self.error = Some(why);
            }
        }
        true
    }

    /// The sheet's area (above the page tabs).
    fn sheet(&self) -> Rect {
        let tabs = TABS_H * self.scale;
        let top = self.toolbar_area().max_y();
        let left =
            if self.show_palette { self.palette_area().max_x() } else { self.bounds.min_x() };
        let right = self.properties_area().min_x();
        Rect::new(
            (left, top),
            ((right - left).max(0.0), (self.bounds.max_y() - tabs - top).max(0.0)),
        )
    }

    /// The pages (their names).
    fn page_names(&self) -> Vec<String> {
        self.diagram.as_ref().map_or_else(Vec::new, |d| {
            d.doc
                .pages
                .iter()
                .enumerate()
                .map(|(i, p)| {
                    if p.name().is_empty() {
                        tr!("diagram_editor.page", n = (i + 1) as i64)
                    } else {
                        p.name().to_owned()
                    }
                })
                .collect()
        })
    }

    /// Page `page` shown.
    pub fn show_page(&mut self, page: usize) -> bool {
        let count = self.diagram.as_ref().map_or(0, |d| d.doc.pages.len());
        if page >= count || page == self.page {
            return false;
        }
        self.end_text();
        self.page = page;
        self.fitted = false;
        true
    }
}

impl DiagramView {
    /// What a press does once its part is known (`None`: none took it, the sheet's): a zone's
    /// own, a number typed let go past the bar, the palette's search past the quick bar.
    fn press_part(
        &mut self,
        part: Option<usize>,
        (p, clicks, mods): (Point, u32, PressMods),
    ) -> Option<ViewerAction> {
        match part {
            Some(parts::BAR) => {
                self.press_toolbar(p, clicks);
                return None;
            }
            Some(parts::PANEL) => {
                self.press_properties(p);
                return None;
            }
            Some(parts::QUICK) => {
                self.end_typing(false);
                self.press_quick(p);
                return None;
            }
            // The palette's search pressed: it has the keys, the number typed let go.
            Some(parts::PALETTE) => {
                self.end_typing(false);
                return None;
            }
            Some(parts::PALETTE_BUTTONS) => {
                self.end_typing(false);
                self.press_palette(p);
                return None;
            }
            Some(parts::TABS) => {
                self.leave_fields();
                if let Some(&(_, page)) = self.tabs.iter().find(|(r, _)| r.contains(p))
                    && self.show_page(page)
                {
                    self.selection.clear();
                }
                return None;
            }
            // A field's (the text edited in place).
            Some(_) => return None,
            None => self.leave_fields(),
        }
        if !self.sheet().contains(p) {
            return None;
        }
        // A double click on a cell: its text edited.
        let near = 5.0 / self.camera.k(self.scale);
        let at = self.camera.to_diagram(p, self.sheet(), self.scale);
        if clicks >= 2
            && let Some(d) = self.drawing.as_ref().map(|(d, _)| Arc::clone(d))
            && let Some(id) = crate::edit::hit(&d, at, near)
        {
            self.gesture = None;
            self.edit_text(&id);
            return None;
        }
        // A second click on an arrow (its first made a shape): nothing more.
        if clicks >= 2 && self.arrow_at(p).is_some() {
            return None;
        }
        // On the sheet, where nothing is: a text there (with Select: a drawing tool draws).
        if clicks >= 2 && !self.locked && self.draw == draw::Draw::Select {
            self.gesture = None;
            self.new_text_at(at);
            return None;
        }
        self.press_sheet(p, mods);
        None
    }

    /// The field at part `part`'s place, lent read-only while it's open (the parts
    /// themselves hold it to change it).
    fn field_part(&self, part: usize) -> Option<&dyn ui_components::control::Control> {
        use ui_components::control::Control;
        match part {
            parts::TYPING => self.props.typing.as_ref().map(|(_, input)| input as &dyn Control),
            parts::PALETTE => {
                self.palette.searching.then_some(&self.palette.search as &dyn Control)
            }
            parts::TEXT => self.editing.as_ref().map(text::Editing::field_control),
            _ => None,
        }
    }

    /// A press beside the panel and the palette: the number typed let go, and the palette's
    /// search while it's shown.
    fn leave_fields(&mut self) {
        self.end_typing(false);
        if self.show_palette {
            self.palette.searching = false;
        }
    }
}

impl Viewer for DiagramView {
    fn text_editing(&self) -> Option<&dyn ui_components::TextEditing> {
        Some(self)
    }

    fn text_editing_mut(&mut self) -> Option<&mut dyn ui_components::TextEditing> {
        Some(self)
    }

    fn lock(&self) -> Option<&dyn ui_components::Lockable> {
        Some(self)
    }

    fn lock_mut(&mut self) -> Option<&mut dyn ui_components::Lockable> {
        Some(self)
    }

    fn paint(&mut self, ctx: ViewerPaint<'_>) {
        self.paint_view(ctx);
    }

    fn poll(&mut self) -> bool {
        self.take_read() | self.tiles.poll() | self.palette.thumbs.poll() | self.take_exported()
    }

    /// The wheel: the part under the mouse's (the palette's sections), else the sheet panned.
    fn scroll(&mut self, dx: f32, dy: f32) -> bool {
        if self.with_controls(|c, parts| c.scroll_hovered(parts, (dx, dy))).is_some() {
            return true;
        }
        if self.diagram.is_none() {
            return false;
        }
        self.camera.pan(-dx, -dy);
        true
    }

    /// The part holding the pointer follows it, else the gesture.
    fn drag(&mut self, p: Point) -> bool {
        match self.with_controls(|c, parts| c.drag(parts, p)) {
            Some((_, changed)) => changed,
            None => self.drag_to(p),
        }
    }

    fn release(&mut self) -> bool {
        match self.with_controls(|c, parts| c.release(parts)) {
            Some((_, changed)) => changed,
            None => self.finish(),
        }
    }

    /// ⌘Z / ⇧⌘Z, ⌘A, ⌘X (after the app copied), ⌘D — a text being edited: its own.
    fn command(&mut self, id: &str) -> bool {
        // A field with the keys (a number typed, the search, a text edited): its own,
        // never the cells'.
        let (used, focused) = self.with_controls(|c, parts| (c.command(parts, id), c.focused()));
        if focused.is_some() {
            return used.is_some();
        }
        if let Some(done) = self.export_command(id) {
            return done;
        }
        match id {
            "cut" => self.delete_chosen(),
            "duplicate" => self.duplicate_chosen(),
            // The first chosen cell's text edited.
            "edit" => self.selection.first().cloned().is_some_and(|id| self.edit_text(&id)),
            "select_all" => self.select_all(),
            "undo" | "redo" if self.locked => false,
            "undo" => self.diagram.as_mut().is_some_and(Diagram::undo),
            "redo" => self.diagram.as_mut().is_some_and(Diagram::redo),
            // A row of its right-click menu.
            other => self.menu_command(other),
        }
    }

    fn take_action(&mut self) -> Option<ViewerAction> {
        self.action.take()
    }

    fn take_notifications(&mut self) -> Vec<workbench_model::Notification> {
        std::mem::take(&mut self.notices)
    }

    fn context_menu(&mut self, p: Point) -> Option<Vec<ui_components::ViewMenuEntry>> {
        self.menu_at(p)
    }

    /// The shapes its menu acts on: those chosen (the one under the mouse, or all chosen with
    /// it: plan 108).
    fn menu_targets(&self) -> Vec<workbench_model::Target> {
        let shape = |id: &String| crate::shape_target(self.path.clone(), id.clone());
        self.selection.iter().map(shape).collect()
    }

    /// Over a shape: its connection points.
    fn hover(&mut self, p: Point) -> bool {
        let parts = self.with_controls(|c, parts| c.hover(parts, Some(p)));
        self.hover_shape(p) || parts
    }

    fn file_view(&self) -> Option<&dyn ui_components::FileView> {
        Some(self)
    }

    fn file_view_mut(&mut self) -> Option<&mut dyn ui_components::FileView> {
        Some(self)
    }

    fn upkeep(&self) -> Option<&dyn ui_components::Upkeep> {
        Some(self)
    }

    fn upkeep_mut(&mut self) -> Option<&mut dyn ui_components::Upkeep> {
        Some(self)
    }

    fn zoomable(&self) -> Option<&dyn ui_components::Zoomable> {
        Some(self)
    }

    fn zoomable_mut(&mut self) -> Option<&mut dyn ui_components::Zoomable> {
        Some(self)
    }

    fn selecting(&self) -> Option<&dyn ui_components::Selecting> {
        Some(self)
    }

    fn selecting_mut(&mut self) -> Option<&mut dyn ui_components::Selecting> {
        Some(self)
    }

    fn pointing(&self) -> Option<&dyn ui_components::Pointing> {
        Some(self)
    }

    fn pointing_mut(&mut self) -> Option<&mut dyn ui_components::Pointing> {
        Some(self)
    }

    fn in_tab(&self) -> Option<&dyn ui_components::InTab> {
        Some(self)
    }
}

mod capabilities;
#[cfg(test)]
#[path = "../../../tests/unit/views/view.rs"]
pub(crate) mod tests;
