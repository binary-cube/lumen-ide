//! A folder's sizes, in an editor tab: how much it holds and when it was measured, a ring of
//! its biggest entries and the list of them all (biggest first: a bar, the size, the share);
//! a folder clicked (in the list or the ring) is gone into, the path above goes back up.
//! Each row goes to its file or folder: selected in the project's tree (its button, on
//! hover), opened (a file), shown in the system's file manager (its right-click menu).
//! The measure kept is shown at once (read on a worker); "Refresh" measures again (on a
//! worker, its progress shown as it goes), and what's measured is kept. Its tab closed, a
//! measure going on stops. What it shows and waits for is its model ([`Sizes`]).

use std::path::PathBuf;
use std::sync::Arc;

use std::sync::atomic::Ordering;

use i18n::{t, tr};
use kernel::{Point, Rect, Rgba};
use reactive::Store;
use render_api::Quad;
use text_layout::Font;
use ui_components::charts::{Chart, ChartLook, ChartParts, ValueFormat};
use ui_components::control::Control;
use ui_components::ds::{self, ButtonKind, ButtonSpec, Ctx, button_size, radius};
use ui_components::{Viewer, ViewerAction, ViewerCursor, ViewerKey, ViewerPaint};
use ui_kit::{draw_icon, draw_text};

pub use crate::application::sizes::SizesData;
use crate::application::sizes::{Sizes, SizesMessage};
use folder_sizes_domain::{Node, Report};

/// The extension of the view's virtual tab.
pub const EXTENSION: &str = "view-folder-sizes";

/// The slices the ring shows (the biggest entries; the rest one more).
const SLICES: usize = 8;
const ROW_H: f32 = 34.0;
const RING: f32 = 220.0;
/// The ring's hole, a share of its radius (percent).
const HOLE: u8 = 58;
/// A row's bar: its height, its track's alpha of the text and the least a share shows
/// (logical pixels).
const BAR_H: f32 = 6.0;
const BAR_TRACK: f32 = 0.07;
const BAR_MIN: f32 = 2.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Hit {
    Refresh,
    Crumb(usize),
    Row(usize),
    Slice(usize),
    /// A row's "select in the project's tree".
    Locate(usize),
}

/// Its rows' menu: what each does with the entry.
const LOCATE: &str = "sizes-locate";
const OPEN: &str = "sizes-open";
const REVEAL: &str = "sizes-reveal";

#[derive(Default)]
pub struct SizesView {
    /// The folder, the measure, the folders gone into ([`Sizes`]).
    sizes: Store<Sizes>,
    hits: Vec<(Rect, Hit)>,
    hover: Option<Hit>,
    scroll: f32,
    list: Rect,
    row_h: f32,
    /// The ring: the shared chart (a pie with a hole), its data made again only when the
    /// folder shown changes (the model's measure or its trail moved).
    chart: Chart,
    charted: Option<(reactive::Generation, reactive::Generation)>,
    ring_at: Rect,
    /// The entry its menu was opened on, and what it asks of the app.
    menu_on: Option<(PathBuf, bool)>,
    pending: Option<ViewerAction>,
}

impl std::fmt::Debug for SizesView {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SizesView")
            .field("data", self.sizes.model().data.get())
            .finish_non_exhaustive()
    }
}

impl SizesView {
    /// A view whose model reaches the disk through `disk` (the module's infrastructure).
    pub fn new(disk: std::sync::Arc<dyn folder_sizes_domain::SizesDisk>) -> Self {
        Self { sizes: Store::new(Sizes::new(disk)), ..Self::default() }
    }

    /// The measure shown (tests).
    pub fn report(&self) -> Option<&Report> {
        self.sizes.model().report.get().as_ref()
    }

    /// The folder shown now: the measured one, or the one gone into.
    fn node(&self) -> Option<&Node> {
        self.sizes.model().node()
    }

    /// The names of the folders on the path (the measured one first).
    fn crumb_names(&self) -> Vec<String> {
        self.sizes.model().crumb_names()
    }

    /// `message` to the model, applied now.
    fn tell(&mut self, message: SizesMessage) {
        self.sizes.send(message);
        self.sizes.drain();
    }

    /// Measured again (on a worker), then kept.
    fn measure(&mut self) {
        self.tell(SizesMessage::Measure);
    }

    /// Entry `i` of the folder shown gone into, if it's a folder listed apart.
    fn enter(&mut self, i: usize) -> bool {
        let Some(child) = self.node().and_then(|n| n.children.get(i)) else { return false };
        if !child.dir || child.other || child.children.is_empty() {
            return false;
        }
        self.tell(SizesMessage::Enter(i));
        self.scroll = 0.0;
        true
    }

    fn hit(&self, p: Point) -> Option<Hit> {
        if self.ring_at.contains(p)
            && let Some(slice) = self.chart.slice_at(p)
        {
            return Some(Hit::Slice(slice));
        }
        self.hits.iter().rev().find(|(r, _)| r.contains(p)).map(|(_, h)| *h)
    }

    /// Where entry `i` of the folder shown is on disk, and whether it's a folder (`None`:
    /// several summed as one).
    fn path_of(&self, i: usize) -> Option<(PathBuf, bool)> {
        let child = self.node()?.children.get(i)?;
        if child.other {
            return None;
        }
        let report = self.report()?;
        // A file measured alone: its one slice is the file itself.
        if !report.root.dir {
            return Some((report.path.clone(), false));
        }
        let mut path = report.path.clone();
        for name in self.crumb_names().iter().skip(1) {
            path.push(name);
        }
        path.push(&child.name);
        Some((path, child.dir))
    }

    /// `path` selected in the project's tree.
    fn locate(&mut self, path: PathBuf) {
        let job = ui_components::WithHost::once(move |host| {
            host.reveal_in_project(&path);
        });
        self.pending = Some(ViewerAction::WithHost(job));
    }

    /// The ring's slices: the biggest entries by name, then the rest as one (how many,
    /// their sum).
    fn slices(&self) -> Option<charts_model::Prepared> {
        let node = self.node()?;
        let named = node.children.iter().take(SLICES).map(|c| (c.name.clone(), c.size as f64));
        let rest: Vec<u64> = node.children.iter().skip(SLICES).map(|c| c.size).collect();
        let rest = (!rest.is_empty()).then(|| (rest.len(), rest.iter().sum::<u64>() as f64));
        Some(charts_model::Prepared::slices(named.collect(), rest))
    }

    /// The slice lit by the list: the row under the mouse's.
    fn lit_by_row(&self) -> Option<usize> {
        match self.hover {
            Some(Hit::Row(r) | Hit::Locate(r)) => Some(self.slice_of(r)),
            _ => None,
        }
    }

    /// The slice an entry of the list is in (its own, or the rest's).
    fn slice_of(&self, row: usize) -> usize {
        row.min(SLICES)
    }

    fn lit(&self) -> Option<usize> {
        match self.hover {
            Some(Hit::Slice(s)) => Some(s),
            Some(Hit::Row(r) | Hit::Locate(r)) => Some(self.slice_of(r)),
            _ => None,
        }
    }
}

/// The ring's look: the shared chart's, bare (no axes, no legend: the list is its legend),
/// its tooltip and its lit slice kept; the slices the chart's series colors, the rest
/// muted.
fn ring_look(ds: &Ctx<'_>, background: Rgba) -> ChartLook {
    let look = ChartLook::new(ds, background);
    let mut colors = [ds.palette.text_muted.with_alpha(0.45); SLICES + 1];
    for (i, c) in colors.iter_mut().take(SLICES).enumerate() {
        *c = look.series(i);
    }
    look.colors(&colors).parts(ChartParts::bare())
}

/// `2026-11-15 20:10`, in the user's own time zone.
fn when(at: i64) -> String {
    use chrono::TimeZone;
    chrono::Local
        .timestamp_opt(at, 0)
        .single()
        .map_or_else(String::new, |d| d.format("%Y-%m-%d %H:%M").to_string())
}

impl Viewer for SizesView {
    fn text_editing(&self) -> Option<&dyn ui_components::TextEditing> {
        Some(self)
    }

    fn text_editing_mut(&mut self) -> Option<&mut dyn ui_components::TextEditing> {
        Some(self)
    }

    fn set_data(&mut self, data: &dyn std::any::Any) {
        let Some(data) = data.downcast_ref::<SizesData>() else { return };
        self.tell(SizesMessage::Open(data.clone()));
    }

    fn poll(&mut self) -> bool {
        self.sizes.drain().changed | self.chart.poll()
    }

    fn command(&mut self, id: &str) -> bool {
        if id == "refresh" {
            self.measure();
            return true;
        }
        let Some((path, dir)) = self.menu_on.take() else { return false };
        match id {
            LOCATE => self.locate(path),
            OPEN if !dir => {
                self.pending = Some(ViewerAction::OpenFile { path, line: None, column: None });
            }
            REVEAL => {
                let job = ui_components::WithHost::once(move |host| {
                    host.reveal_in_file_manager(&path);
                });
                self.pending = Some(ViewerAction::WithHost(job));
            }
            _ => return false,
        }
        true
    }

    fn take_action(&mut self) -> Option<ViewerAction> {
        self.pending.take()
    }

    /// The row its menu was opened on: a file or a folder of the disk, whose menus the other
    /// modules give (plan 108).
    fn menu_targets(&self) -> Vec<workbench_model::Target> {
        let on = self.menu_on.clone();
        on.map(|(path, dir)| workbench_model::Target::new(path, dir)).into_iter().collect()
    }

    /// A row's menu: to its place in the project's tree, opened (a file), in the system's
    /// file manager.
    fn context_menu(&mut self, p: Point) -> Option<Vec<ui_components::ViewMenuEntry>> {
        use ui_components::ViewMenuEntry;
        let (Hit::Row(i) | Hit::Locate(i) | Hit::Slice(i)) = self.hit(p)? else { return None };
        let (path, dir) = self.path_of(i)?;
        self.menu_on = Some((path, dir));
        let mut rows = vec![ViewMenuEntry::item(LOCATE, t("sizes.locate")).with_icon("crosshair")];
        if !dir {
            rows.push(ViewMenuEntry::item(OPEN, t("sizes.open")).with_icon("file"));
        }
        rows.push(ViewMenuEntry::item(REVEAL, t("sizes.reveal")).with_icon("folder"));
        Some(rows)
    }

    fn click(&mut self, p: Point) -> Option<ViewerAction> {
        match self.hit(p)? {
            Hit::Refresh => self.measure(),
            Hit::Crumb(depth) => {
                self.tell(SizesMessage::Up(depth));
                self.scroll = 0.0;
            }
            Hit::Locate(i) => {
                if let Some((path, _)) = self.path_of(i) {
                    self.locate(path);
                }
            }
            // A folder gone into; a file opened.
            Hit::Row(i) | Hit::Slice(i) => {
                if !self.enter(i)
                    && let Some((path, false)) = self.path_of(i)
                {
                    return Some(ViewerAction::OpenFile { path, line: None, column: None });
                }
            }
        }
        None
    }

    fn hover(&mut self, p: Point) -> bool {
        let on_ring = self.ring_at.contains(p).then_some(p);
        let ring = Control::hover(&mut self.chart, on_ring);
        let hover = self.hit(p);
        let changed = hover != self.hover;
        self.hover = hover;
        // A row under the mouse lights its slice.
        let lit = self.chart.set_lit(self.lit_by_row());
        changed || ring || lit
    }

    fn scroll(&mut self, _dx: f32, dy: f32) -> bool {
        let count = self.node().map_or(0, |n| n.children.len());
        let content = count as f32 * self.row_h;
        let before = self.scroll;
        self.scroll = (self.scroll + dy).clamp(0.0, (content - self.list.size.height).max(0.0));
        self.scroll != before
    }

    fn paint(&mut self, ctx: ViewerPaint<'_>) {
        self.paint_view(ctx);
    }

    fn upkeep(&self) -> Option<&dyn ui_components::Upkeep> {
        Some(self)
    }

    fn upkeep_mut(&mut self) -> Option<&mut dyn ui_components::Upkeep> {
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
mod paint;
#[cfg(test)]
#[path = "../../tests/unit/views/sizes.rs"]
mod tests;
