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
use ui_components::control::{Control, Controls, ListBar};
use ui_components::ds::{self, ButtonKind, ButtonSpec, Ctx, radius};
use ui_components::list_view::ListEvent;
use ui_components::{Viewer, ViewerAction, ViewerCursor, ViewerKey, ViewerPaint};
use ui_kit::draw_text;
use workbench_model::{FileOpening, Opening};

pub use crate::application::sizes::SizesData;
use crate::application::sizes::{Sizes, SizesMessage};
use folder_sizes_domain::{Node, Report};

/// The extension of the view's virtual tab.
pub const EXTENSION: &str = "view-folder-sizes";

/// The slices the ring shows (the biggest entries; the rest one more).
const SLICES: usize = 8;
const RING: f32 = 220.0;
/// The rest's slice: the muted text at this alpha.
const REST_ALPHA: f32 = 0.45;
/// The ring's hole, a share of its radius (percent).
const HOLE: u8 = 58;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Hit {
    Refresh,
    Crumb(usize),
    Slice(usize),
}

/// What's under the mouse in the list: the row, and whether on its button to the project's
/// tree.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Under {
    row: Option<usize>,
    on_locate: bool,
}

/// Its rows' menu: what each does with the entry.
const LOCATE: &str = "sizes-locate";
const OPEN: &str = "sizes-open";
const REVEAL: &str = "sizes-reveal";

#[derive(Default)]
pub struct SizesView {
    /// The folder, the measure, the folders gone into ([`Sizes`]).
    sizes: Store<Sizes>,
    /// The clicks of the press being handled (two keep the file opened).
    clicks: u32,
    hits: Vec<(Rect, Hit)>,
    hover: Option<Hit>,
    /// The entries: their texts (made when the folder shown changes), how they're drawn,
    /// the shared list (chosen, scrolled, its scrollbar), what's under the mouse in it.
    listed: rows::Listed,
    colors: rows::Colors,
    list: rows::EntryList,
    under: Under,
    /// The measure's and the trail's stamps the entries were listed for.
    listed_for: Option<(reactive::Generation, reactive::Generation)>,
    /// The list's area, as drawn last.
    list_at: Rect,
    /// Its parts' state of use (the list's scrollbar).
    controls: Controls,
    /// The theme the rows' colors were made from.
    palette: ui_components::Palette,
    /// The ring: the shared chart (a pie with a hole), its data made again only when the
    /// folder shown changes (the model's measure or its trail moved).
    chart: Chart,
    charted: Option<(reactive::Generation, reactive::Generation)>,
    ring_at: Rect,
    /// The path gone down, scrolled sideways when it's wider than its room; the measure's
    /// and the trail's stamps it was last put at its end for; where the mouse was last.
    path: ui_components::SideScroll,
    path_for: Option<(reactive::Generation, reactive::Generation)>,
    pointer: Option<Point>,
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
        self.follow();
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
        self.list.0.scroll_to(0.0);
        true
    }

    /// Gone back up to the folder at `depth` on the path.
    fn up(&mut self, depth: usize) {
        self.tell(SizesMessage::Up(depth));
        self.list.0.scroll_to(0.0);
    }

    /// Its controls (the list's scrollbar), the topmost first, with their state of use.
    fn with_controls<R>(
        &mut self,
        f: impl FnOnce(&mut Controls, &mut [&mut dyn Control]) -> R,
    ) -> R {
        let mut bar = ListBar { list: &mut self.list.0 };
        let mut parts: [&mut dyn Control; 1] = [&mut bar];
        f(&mut self.controls, &mut parts)
    }

    /// The entries' texts made again when the folder shown changed (the model's measure or
    /// its trail moved).
    fn follow(&mut self) {
        let m = self.sizes.model();
        let shown = (m.report.stamp(), m.trail.stamp());
        if self.listed_for == Some(shown) {
            return;
        }
        self.listed_for = Some(shown);
        self.listed.take(self.sizes.model().node());
    }

    /// What a row asked (a click: the file browsed; ↵: kept): a folder gone into, a file
    /// opened.
    fn opened(
        &mut self,
        (event, opening): (Option<ListEvent<usize>>, Opening),
    ) -> Option<ViewerAction> {
        let Some(ListEvent::Opened(i)) = event else { return None };
        self.open(i, opening)
    }

    /// Entry `i` gone into (a folder), or opened (a file) as `opening` says: a click browses
    /// it in its group's provisional tab (plan 117), ↵ keeps it.
    fn open(&mut self, i: usize, opening: Opening) -> Option<ViewerAction> {
        if self.enter(i) {
            return None;
        }
        let (path, false) = self.path_of(i)? else { return None };
        Some(ViewerAction::Open(FileOpening::of(path).opening(opening)))
    }

    /// The row at `p` in the list, as drawn last.
    fn row_at(&self, p: Point) -> Option<usize> {
        if !self.list_at.contains(p) || self.list.0.on_bar(p) {
            return None;
        }
        self.list.0.drawn().iter().find(|(r, _)| r.contains(p)).map(|(_, n)| *n)
    }

    /// The row whose button to the project's tree is at `p`.
    fn locate_at(&self, p: Point) -> Option<usize> {
        let (n, k, _) = self.list.0.decoration_at(p)?;
        (k == rows::LOCATE && self.listed.has_place(n) && self.under.row == Some(n)).then_some(n)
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

    /// The slice lit by the list: the row under the mouse's (its own, or the rest's).
    fn lit_by_row(&self) -> Option<usize> {
        self.under.row.map(|r| r.min(SLICES))
    }
}

/// The list's source over `listed` drawn with `colors`, the row `under` the mouse, the slice
/// lit in the ring (`hover`) lighting its row: from the view's fields, so the list beside them
/// can be borrowed to draw it.
fn entries<'a>(
    (listed, colors): (&'a rows::Listed, &'a rows::Colors),
    (under, hover): (Under, Option<Hit>),
) -> rows::Entries<'a> {
    let lit = match hover {
        Some(Hit::Slice(s)) if s < SLICES => Some(s),
        _ => None,
    };
    rows::Entries { listed, colors, hovered: under.row, on_locate: under.on_locate, lit }
}

/// The ring's look: the shared chart's, bare (no axes, no legend: the list is its legend),
/// its tooltip and its lit slice kept; the slices the chart's series colors, the rest
/// muted.
fn ring_look(ds: &Ctx<'_>, background: Rgba) -> ChartLook {
    let look = ChartLook::new(ds, background);
    let colors = slice_colors(&look, ds.palette.text_muted);
    look.colors(&colors).parts(ChartParts::bare())
}

/// The slices' colors: the chart's series for the biggest entries, the rest's muted (the
/// ring's, and the list's swatches and bars, its legend).
fn slice_colors(look: &ChartLook, muted: Rgba) -> [Rgba; SLICES + 1] {
    let mut colors = [muted.with_alpha(REST_ALPHA); SLICES + 1];
    for (i, c) in colors.iter_mut().take(SLICES).enumerate() {
        *c = look.series(i);
    }
    colors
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
        let changed = self.sizes.drain().changed;
        self.follow();
        changed | self.chart.poll()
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
                self.pending = Some(ViewerAction::Open(workbench_model::FileOpening::of(path)));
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
        let i = match self.row_at(p) {
            Some(i) => i,
            None => {
                let Hit::Slice(i) = self.hit(p)? else { return None };
                i
            }
        };
        let (path, dir) = self.path_of(i)?;
        self.menu_on = Some((path, dir));
        let mut rows = vec![ViewMenuEntry::item(LOCATE, t("sizes.locate")).with_icon("crosshair")];
        if !dir {
            rows.push(ViewMenuEntry::item(OPEN, t("sizes.open")).with_icon("file"));
        }
        rows.push(ViewMenuEntry::item(REVEAL, t("sizes.reveal")).with_icon("folder"));
        Some(rows)
    }

    /// A press, `clicks` in a row: a click, a file under it browsed once and kept by two.
    fn press(&mut self, p: Point, clicks: u32) -> Option<ViewerAction> {
        self.clicks = clicks;
        let action = self.click(p);
        self.clicks = 1;
        action
    }

    fn click(&mut self, p: Point) -> Option<ViewerAction> {
        // Its controls first: the list's scrollbar is held or jumped to.
        if self.with_controls(|c, parts| c.press(parts, p, 1)).is_some() {
            return None;
        }
        if let Some(i) = self.locate_at(p) {
            if let Some((path, _)) = self.path_of(i) {
                self.locate(path);
            }
            return None;
        }
        if self.list_at.contains(p) {
            let source = entries((&self.listed, &self.colors), (self.under, self.hover));
            let event = self.list.0.click(p, &source);
            return self.opened((event, Opening::of_clicks(self.clicks)));
        }
        match self.hit(p)? {
            Hit::Refresh => self.measure(),
            Hit::Crumb(depth) => self.up(depth),
            // A folder gone into; a file opened.
            Hit::Slice(i) => return self.open(i, Opening::of_clicks(self.clicks)),
        }
        None
    }

    /// A letter typed on the rows: the next entry whose name starts with what was typed.
    fn key(&mut self, c: char) -> bool {
        let source = entries((&self.listed, &self.colors), (self.under, self.hover));
        self.list.0.typed(c.encode_utf8(&mut [0; 4]), &source);
        // Taken with no row matching too: never typed into the tab's hidden document.
        !c.is_control()
    }

    fn hover(&mut self, p: Point) -> bool {
        self.pointer = Some(p);
        let on_ring = self.ring_at.contains(p).then_some(p);
        let ring = Control::hover(&mut self.chart, on_ring);
        let hover = self.hit(p);
        let row = self.row_at(p);
        let under = Under { row, on_locate: row.is_some() && self.locate_at(p) == row };
        let changed = hover != self.hover || under != self.under;
        self.hover = hover;
        self.under = under;
        let bar = self.with_controls(|c, parts| c.hover(parts, Some(p)));
        // A row under the mouse lights its slice.
        let lit = self.chart.set_lit(self.lit_by_row());
        changed || ring || lit || bar
    }

    fn drag(&mut self, p: Point) -> bool {
        self.with_controls(|c, parts| c.drag(parts, p)).is_some_and(|(_, moved)| moved)
    }

    fn release(&mut self) -> bool {
        self.with_controls(|c, parts| c.release(parts)).is_some_and(|(_, changed)| changed)
    }

    fn scroll(&mut self, dx: f32, dy: f32) -> bool {
        // Over the path (longer than its room): it, sideways; elsewhere the list.
        if let Some(moved) = self.pointer.and_then(|p| self.path.wheel(p, (dx, dy))) {
            return moved;
        }
        self.list.0.scroll(dy)
    }

    fn paint(&mut self, mut ctx: ViewerPaint<'_>) {
        self.paint_view(ctx.lend());
        self.frames().ask(ctx.scene, "folder-sizes");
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
mod rows;
#[cfg(test)]
#[path = "../../tests/unit/views/sizes.rs"]
mod tests;
