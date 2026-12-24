//! A recording shown (a `profile-….json` file of the app's recordings folder, opened in its
//! tab). The file is read, summed up and made into its page ([`prepared`]: texts, rows,
//! charts' values, flame nodes) on a worker (`profiler-read`), never on the interface's
//! thread; the recording itself is let go then. The page ([`page`]) says, top to bottom:
//!
//! - what it is and where it ran, with "Copy Summary" (Markdown, for a bug report) and
//!   "Show in Folder";
//! - **What stands out** ([`profiling::Finding`]): each with where to look and what to do;
//! - the figures as metric cards with their charts; the timeline, the values under the
//!   mouse;
//! - tables: the modules by CPU, who asks for frames and why, what takes the interface's
//!   time, the flame graph, the network and the disk, the threads, the parts' own probes.
//!
//! A frame only draws: the plots are made again only when the width changes. The wheel, the
//! scrollbar's thumb and the keys (↑ ↓ Page Up / Down Home End; the flame graph's when the
//! mouse is over it) scroll it.

mod flame;
pub(crate) mod page;
pub(crate) use crate::application::{prepared, words};

use std::path::{Path, PathBuf};
use std::sync::Arc;

use reactive::{Seen, Store};

use i18n::t;
use kernel::{Point, Rect};
use render_api::Quad;
use ui_components::charts::spark::Plot;
use ui_components::charts::{ChartLook, ChartParts};
use ui_components::control::{Control, Controls, Shown, Thumb};
use ui_components::ds::{self, Ctx};
use ui_components::{
    AppRequest, EdgeScrollbar, KeyReach, Viewer, ViewerAction, ViewerCursor, ViewerKey, ViewerPaint,
};

use page::{Col, Hit, Page};
use prepared::Prepared;

use crate::application::reading::{Reading, ReadingMessage};

/// The width a card's plot gives each sample (logical pixels): how many it shows.
const SAMPLE_W: f32 = 3.0;

/// The thread reading a recording.
pub const THREAD: &str = profiling_collect::READ_THREAD;

/// A line's height for the keys' scroll (logical pixels).
const LINE: f32 = 40.0;

/// The cards' plots for a width (by series), made again only when the columns change.
#[derive(Default)]
struct Plots {
    columns: usize,
    cards: Vec<Plot>,
}

/// A recording's view.
pub struct ProfileView {
    path: PathBuf,
    /// The recording read and made into its page (its model).
    store: Store<Reading>,
    /// What was last seen of the page and of the flame graph's nodes.
    seen_read: Seen,
    seen_flame: Seen,
    plots: Plots,
    scroll: f32,
    content_h: f32,
    view_h: f32,
    bar: EdgeScrollbar,
    hits: Vec<(Rect, Hit)>,
    hover: Option<Hit>,
    mouse: Option<Point>,
    timeline: Option<Rect>,
    /// The timeline's chart (the app's one: lanes along time, its tooltip), its data made
    /// once a recording is read.
    chart: ui_components::charts::Chart,
    /// The flame graph (its zoom and hover kept), and where it was drawn.
    flame: ui_components::Icicle,
    flame_area: Option<Rect>,
    /// Its parts' state of use (see [`ProfileView::with_controls`]).
    controls: Controls,
}

impl std::fmt::Debug for ProfileView {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ProfileView").field("path", &self.path).finish_non_exhaustive()
    }
}

impl ProfileView {
    pub fn new(path: &Path, files: std::sync::Arc<dyn profiling::files::RecordingFiles>) -> Self {
        Self {
            path: path.to_path_buf(),
            store: Store::new(Reading::new(path.to_path_buf(), files)),
            seen_read: Seen::new(),
            seen_flame: Seen::new(),
            plots: Plots::default(),
            scroll: 0.0,
            content_h: 0.0,
            view_h: 0.0,
            bar: EdgeScrollbar::default(),
            hits: Vec::new(),
            hover: None,
            mouse: None,
            timeline: None,
            chart: ui_components::charts::Chart::new(),
            flame: flame::icicle(),
            flame_area: None,
            controls: Controls::default(),
        }
    }

    /// Its parts (the page's scrollbar with its offset; the flame graph while it's drawn),
    /// the topmost first, with their state of use.
    fn with_controls<R>(
        &mut self,
        f: impl FnOnce(&mut Controls, &mut [&mut dyn Control]) -> R,
    ) -> R {
        let mut page = Thumb { bar: &mut self.bar, offset: &mut self.scroll };
        // Tab with the flame graph alone to go to leaves its keys there (nowhere else).
        let mut flame = Shown { part: &mut self.flame, shown: self.flame_area.is_some() };
        let mut parts: [&mut dyn Control; 2] = [&mut page, &mut flame];
        f(&mut self.controls, &mut parts)
    }

    /// The file asked to be read and made into its page (once: the model's work), waking
    /// the view when done.
    fn ask(&mut self, wake: Option<Arc<dyn Fn() + Send + Sync>>) {
        self.store.set_waker(&wake);
        if !self.store.model().asked() {
            self.store.send(ReadingMessage::Ask);
        }
    }

    /// What came for the model applied: the flame graph's nodes handed to it once (then let
    /// go in the model), the timeline's data made once the page is there.
    fn take_read(&mut self) -> bool {
        let mut changed = self.store.drain().changed;
        if self.seen_flame.changed(self.store.model().flame.stamp())
            && let Some(nodes) = self.store.model().flame.get()
        {
            self.flame.set_nodes(nodes.clone());
            self.store.send(ReadingMessage::FlameTaken);
        }
        if self.seen_read.changed(self.store.model().read.stamp()) {
            if let Some(Ok(prepared)) = self.store.model().read.get() {
                timeline_data(&mut self.chart, prepared);
            }
            self.plots = Plots::default();
            changed = true;
        }
        changed
    }

    fn hit(&self, p: Point) -> Option<Hit> {
        self.hits.iter().find(|(r, _)| r.contains(p)).map(|(_, h)| *h)
    }

    /// The scroll kept within the page (a smaller window, a page grown shorter).
    fn clamp_scroll(&mut self) {
        self.scroll = self.scroll.clamp(0.0, (self.content_h - self.view_h).max(0.0)).round();
    }
}

impl Plots {
    /// The plots for `cards` columns (each card's chart), made again only when they change.
    fn for_width(&mut self, prepared: &Prepared, cards: usize) -> &Self {
        if self.columns != cards || self.cards.is_empty() {
            self.columns = cards;
            self.cards = prepared.series.iter().map(|s| page::plot(&s.values, cards)).collect();
        }
        self
    }
}

/// The timeline's series, in their lanes' order.
const TIMELINE: [usize; 4] = [prepared::CPU, prepared::FPS, prepared::NETWORK, prepared::DISK];

/// The timeline's data, made once from a recording: each series' values over its length,
/// their moments as durations (`1:20`), each value in its unit.
fn timeline_data(chart: &mut ui_components::charts::Chart, prepared: &Prepared) {
    use ui_components::charts::ValueFormat;
    let series: Vec<&prepared::Series> =
        TIMELINE.iter().filter_map(|&i| prepared.series.get(i)).collect();
    let n = series.iter().map(|s| s.values.len()).max().unwrap_or(0);
    let step = if n > 1 { prepared.seconds / (n - 1) as f64 } else { 0.0 };
    let times: Vec<f64> = (0..n).map(|i| i as f64 * step).collect();
    let labels = times.iter().map(|&t| words::length(t)).collect();
    let units: Vec<&'static str> = series.iter().map(|s| s.unit).collect();
    let data = charts_model::Prepared::over_time(
        (charts_model::ChartKind::Area, labels),
        (
            times,
            series
                .iter()
                .map(|s| (s.label.clone(), s.values.iter().map(|&v| f64::from(v)).collect()))
                .collect(),
        ),
    );
    chart.set_lanes(true);
    chart.set_options(charts_model::Options { stepped: true, ..charts_model::Options::default() });
    chart.set_format(Some(ValueFormat(std::sync::Arc::new(move |s, v| {
        format!("{v:.1}{}", units.get(s).copied().unwrap_or(""))
    }))));
    chart.set_x_format(Some(ValueFormat(std::sync::Arc::new(|_, t| words::length(t)))));
    chart.set_title(&t("profiler.over_time"));
    // A recording read again (its file changed) is new data.
    chart.set_data(Some(std::sync::Arc::new(data)), kernel::id::new_uuid() as u64);
}

/// A table drawn under its title.
fn paint_table(page: &mut Page<'_, '_>, table: &prepared::Table) {
    page.title(&table.title, &table.hint);
    let cols: Vec<Col<'_>> = table
        .cols
        .iter()
        .map(|(name, sub, share, right)| Col { name, sub, share: *share, right: *right })
        .collect();
    page.table(&cols, &table.rows);
}

/// The page of a recording, from what was made of it.
fn paint_page(
    page: &mut Page<'_, '_>,
    prepared: &Prepared,
    (plots, (icicle, chart)): (
        &mut Plots,
        (&mut ui_components::Icicle, &mut ui_components::charts::Chart),
    ),
) {
    let p = page.ds.palette;
    page.header(&prepared.title, &prepared.meta);
    page.title(&t("profiler.findings"), "");
    page.findings(&prepared.findings);
    let cards_w = (page.width / 4.0 / page.ds.px(SAMPLE_W)).max(1.0) as usize;
    let plots = plots.for_width(prepared, cards_w);
    let cards: Vec<page::Card<'_>> = prepared
        .cards
        .iter()
        .map(|c| {
            let s = &prepared.series[c.series];
            (
                c.label.as_str(),
                c.value.clone(),
                c.sub.clone(),
                plots.cards.get(c.series),
                c.tone.color(p),
                s.top,
            )
        })
        .collect();
    page.cards(&cards);
    page.title(&t("profiler.over_time"), &t("profiler.over_time_hint"));
    let colors = TIMELINE.map(|i| prepared.series.get(i).map_or(p.accent, |s| s.tone.color(p)));
    let lanes = TIMELINE.iter().filter(|&&i| prepared.series.get(i).is_some()).count();
    let look = ChartLook::new(page.ds, p.editor_background).colors(&colors).parts(ChartParts {
        x_axis: true,
        y_axis: false,
        grid: false,
        legend: false,
        hover: true,
        // The wheel scrolls the page, as everywhere on it.
        zoom: false,
    });
    page.timeline(chart, &look, lanes);
    for table in &prepared.before_flame {
        paint_table(page, table);
    }
    page.title(&t("profiler.flame"), &t("profiler.flame_hint"));
    page.flame(icicle, prepared.flame_depth);
    for table in &prepared.after_flame {
        paint_table(page, table);
    }
}

impl Viewer for ProfileView {
    fn text_editing(&self) -> Option<&dyn ui_components::TextEditing> {
        Some(self)
    }

    fn text_editing_mut(&mut self) -> Option<&mut dyn ui_components::TextEditing> {
        Some(self)
    }

    fn paint(&mut self, mut ctx: ViewerPaint<'_>) {
        self.paint_view(ctx.lend());
        self.frames().ask(ctx.scene, "profile");
    }

    fn poll(&mut self) -> bool {
        // The timeline's lines rasterized meanwhile.
        self.chart.poll() | self.take_read()
    }

    fn scroll(&mut self, dx: f32, dy: f32) -> bool {
        // Over a part that scrolls (a zoomed flame graph), it scrolls itself first.
        if let Some(m) = self.mouse
            && self.with_controls(|c, parts| c.scroll(parts, m, (dx, dy))).is_some()
        {
            return true;
        }
        let before = self.scroll;
        self.scroll += dy;
        self.clamp_scroll();
        self.scroll != before
    }

    fn hover(&mut self, p: Point) -> bool {
        let hover = self.hit(p);
        let on_timeline = self.timeline.is_some_and(|r| r.contains(p));
        let was_on = self.mouse.is_some_and(|m| self.timeline.is_some_and(|r| r.contains(m)));
        let lit = self.chart.hover(on_timeline.then_some(p));
        let changed = hover != self.hover || lit || (was_on && !on_timeline);
        self.hover = hover;
        self.mouse = Some(p);
        // The keys go to the part under the mouse that takes them (the flame graph's walk).
        self.with_controls(|c, parts| {
            let changed = c.hover(parts, Some(p));
            c.focus(parts, c.hovered());
            changed
        }) | changed
    }

    /// A click (as a tab or a modal window sends it: both come here).
    fn click(&mut self, p: Point) -> Option<ViewerAction> {
        // On its parts: the scrollbar's thumb taken (or the page jumped there, a drag
        // follows), a bar of the flame graph chosen.
        if self.with_controls(|c, parts| c.press(parts, p, 1)).is_some() {
            return None;
        }
        match self.hit(p)? {
            Hit::Copy => {
                let Some(Ok(prepared)) = self.store.model().read.get() else { return None };
                Some(ViewerAction::Request(AppRequest::CopyText(prepared.text.clone())))
            }
            Hit::Reveal => Some(ViewerAction::Request(AppRequest::Reveal(self.path.clone()))),
        }
    }

    /// Its scrollbar's thumb dragged: the page follows.
    fn drag(&mut self, p: Point) -> bool {
        self.with_controls(|c, parts| c.drag(parts, p)).is_some_and(|(_, changed)| changed)
    }

    fn release(&mut self) -> bool {
        self.with_controls(|c, parts| c.release(parts)).is_some_and(|(_, changed)| changed)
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
}

mod capabilities;
mod paint;
#[cfg(test)]
#[path = "../../../tests/unit/views/view.rs"]
mod tests;
