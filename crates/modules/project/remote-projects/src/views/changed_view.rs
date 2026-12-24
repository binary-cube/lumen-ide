//! The Remote tool window's "Changed" tab: the files changed here in a span of time, each
//! once (newest first) on a timeline — each day a dot on a line down its left side, named,
//! its files under it with their times —, and whether the server has each as it is or it's
//! still to upload. The span is chosen above the list: the last hour, the last 4 hours (at
//! first), today, the last 24 hours, the last 7 days, or days picked on a calendar; a search
//! beside it narrows the list by the files' paths.
//!
//! The local copy is walked on a worker (`remote-changed`): when the tab first shows, when
//! the span changes, and after the project's files change (a save, a download, the disk) —
//! only while the tab is painted (hidden, it reads nothing). A click opens the file; its
//! menu copies its path (or all of them) and shows its properties on the server.

mod paint;
mod typing;
use std::path::Path;
use std::sync::Arc;
use ui_components::ds::type_scale;

use i18n::{t, tr};
use kernel::{Point, Rect};
use render_api::Quad;
use ui_components::control::{Control, Controls, Thumb};
use ui_components::date_range::{RangeAnswer, RangePart};
use ui_components::ds::{self, Ctx, Tone, radius};
use ui_components::search_field::SearchField;
use ui_components::{
    AppRequest, Date, DateRangePicker, EdgeScrollbar, KeyReach, PickerEvent, ViewMenuEntry, Viewer,
    ViewerAction, ViewerCursor, ViewerKey, ViewerKind, ViewerPaint, ViewerProvider,
};
use ui_kit::draw_text;

use crate::application::walk::{Walk, WalkMessage};
use crate::local_time;
use crate::session::RecentFile;

mod search;
mod timeline;

use timeline::{Item, Stamp};

/// The extension of the view (in the Remote tool window).
pub const EXTENSION: &str = "view-remote-changed";

/// What the view is opened with: the remote project, its events (it follows the files'
/// changes through them), and its queries (the files' icons).
#[derive(Clone)]
pub struct ChangedData {
    pub project: kernel::ProjectId,
    pub events: kernel::EventBus,
    pub queries: Option<Arc<dyn workbench_model::ProjectQueries>>,
}

#[derive(Debug)]
pub(crate) struct ChangedProvider;

impl ViewerProvider for ChangedProvider {
    fn id(&self) -> &'static str {
        "remote.changed"
    }

    fn kind(&self, path: &Path) -> Option<ViewerKind> {
        path.extension().is_some_and(|e| e == EXTENSION).then_some(ViewerKind::Replace)
    }

    fn open(&self, _path: &Path) -> std::io::Result<Box<dyn Viewer>> {
        Ok(Box::new(ChangedFiles::default()))
    }
}

/// The span of time shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Span {
    /// The last hours, up to now.
    Hours(u32),
    /// Since today's local midnight.
    Today,
    /// Days picked (both whole, local).
    Days(Date, Date),
}

impl Span {
    /// The quick choices above the list, in order (the last 4 hours at first).
    pub const QUICK: [Span; 5] =
        [Span::Hours(1), Span::Hours(4), Span::Today, Span::Hours(24), Span::Hours(24 * 7)];
    pub const DEFAULT: Span = Span::Hours(4);

    /// When it starts and ends (`None`: now), at `now` (seconds since the epoch).
    pub fn bounds(self, now: i64) -> (i64, Option<i64>) {
        match self {
            Span::Hours(h) => (now.saturating_sub(i64::from(h) * 3600), None),
            Span::Today => (local_time::day_start(local_time::today()).unwrap_or(now), None),
            Span::Days(a, b) => {
                let start = local_time::day_start(a).unwrap_or(0);
                (start, local_time::day_start(b.add_days(1)))
            }
        }
    }

    fn label(self) -> String {
        match self {
            Span::Hours(h) if h >= 48 && h % 24 == 0 => tr!("remote.changed_days", count = h / 24),
            Span::Hours(h) => tr!("remote.changed_hours", count = h),
            Span::Today => t("remote.changed_today"),
            Span::Days(a, b) => {
                ui_components::DateLocale::current().range((a, b), local_time::today())
            }
        }
    }
}

/// The places of its parts (see [`ChangedFiles::with_controls`]).
const CALENDAR: usize = 0;
const SEARCH: usize = 1;

/// What can be pressed above the list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Chip {
    Quick(usize),
    /// The days, on a calendar.
    Pick,
}

/// The rows' menu.
const COPY_PATH: &str = "remote.changed.copy_path";
const COPY_ALL: &str = "remote.changed.copy_all";
const PROPERTIES: &str = "remote.changed.properties";

pub struct ChangedFiles {
    project: Option<kernel::ProjectId>,
    queries: Option<Arc<dyn workbench_model::ProjectQueries>>,
    span: Span,
    /// The files as last read (for the span read), each with its stamp (same order).
    rows: Vec<RecentFile>,
    stamps: Vec<Stamp>,
    read_for: Option<Span>,
    /// Counts the walks taken in (what the list was made for).
    generation: u64,
    /// The walks (its model): the one going, whether the project's files changed since
    /// (heard on its events, through its inbox), what was found and for which span.
    walk: reactive::Store<Walk<(Span, Read)>>,
    walk_seen: reactive::Seen,
    subscriptions: Vec<kernel::Subscription>,
    waker: Option<Arc<dyn Fn() + Send + Sync>>,
    chips: Vec<(Rect, Chip)>,
    hover: Option<Chip>,
    picker: Option<DateRangePicker>,
    /// Where "Days…" is (the calendar opens under it).
    pick_rect: Rect,
    /// What's searched for in the paths (the app's search field: it has the keys once
    /// clicked into), and where it's laid out.
    query: SearchField,
    field: Rect,
    scroll: f32,
    max_scroll: f32,
    bar: EdgeScrollbar,
    /// Its controls' state of use (see [`ChangedFiles::with_controls`]).
    controls: Controls,
    /// The last press closed the calendar by landing outside it.
    closed_outside: bool,
    list: Rect,
    /// The rows shown (the span's, the search's), newest first: what the menu copies.
    shown: Vec<usize>,
    /// The span's rows (before the search) they were made from.
    in_span: usize,
    /// The list: the days and their files, and where each starts (logical, see
    /// [`timeline::tops`]).
    items: Vec<Item>,
    tops: Vec<f32>,
    scale: f32,
    /// What `shown` and `items` were made for: the walk, the span, the search, the span's rows.
    made_for: Option<(u64, Span, String, usize)>,
    hovered_row: Option<usize>,
    menu: Option<String>,
    action: Option<ViewerAction>,
    /// Made-up files shown without a project (snapshots).
    #[cfg(feature = "snapshot")]
    sample: bool,
    /// The clicks of the press being handled (two keep the file opened).
    clicks: u32,
}

impl Default for ChangedFiles {
    fn default() -> Self {
        Self {
            project: None,
            queries: None,
            span: Span::DEFAULT,
            rows: Vec::new(),
            stamps: Vec::new(),
            read_for: None,
            generation: 0,
            walk: reactive::Store::default(),
            walk_seen: reactive::Seen::new(),
            subscriptions: Vec::new(),
            waker: None,
            chips: Vec::new(),
            hover: None,
            picker: None,
            pick_rect: Rect::default(),
            query: SearchField::default(),
            field: Rect::default(),
            scroll: 0.0,
            max_scroll: 0.0,
            bar: EdgeScrollbar::default(),
            controls: Controls::default(),
            closed_outside: false,
            list: Rect::default(),
            shown: Vec::new(),
            in_span: 0,
            items: Vec::new(),
            tops: Vec::new(),
            scale: 1.0,
            made_for: None,
            hovered_row: None,
            menu: None,
            action: None,
            #[cfg(feature = "snapshot")]
            sample: false,
            clicks: 1,
        }
    }
}

impl std::fmt::Debug for ChangedFiles {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ChangedFiles")
            .field("span", &self.span)
            .field("rows", &self.rows.len())
            .finish_non_exhaustive()
    }
}

/// A walk's files, with their stamps.
type Read = (Vec<RecentFile>, Vec<Stamp>);

use kernel::clock::unix_now as now;

/// The rows of `rows` in `span` at `now` (what was read may have aged out since: a span up
/// to now moves on).
pub fn in_span(rows: &[RecentFile], span: Span, now: i64) -> Vec<usize> {
    let (from, to) = span.bounds(now);
    let inside = |r: &RecentFile| r.modified >= from && to.is_none_or(|to| r.modified < to);
    rows.iter().enumerate().filter(|(_, r)| inside(r)).map(|(i, _)| i).collect()
}

impl ChangedFiles {
    /// The project's changed files watched: read again when next shown after any of its
    /// files changed (saved, renamed, removed, brought, written by another program; a
    /// transfer ended: whether the server has it).
    fn watch(&mut self, data: &ChangedData) {
        self.project = Some(data.project);
        self.queries.clone_from(&data.queries);
        // The project's files changed (saved, renamed, removed, brought, written by another
        // program; a transfer ended: whether the server has it): read again when next shown.
        let heard = |walk: &reactive::Store<Walk<(Span, Read)>>| {
            let inbox = walk.inbox();
            move || {
                inbox.send(WalkMessage::Stale);
            }
        };
        let events = &data.events;
        let (a, b, c, d, e, f) = (
            heard(&self.walk),
            heard(&self.walk),
            heard(&self.walk),
            heard(&self.walk),
            heard(&self.walk),
            heard(&self.walk),
        );
        self.subscriptions = vec![
            events.subscribe(move |_: &document::events::FileSaved| a()),
            events.subscribe(move |_: &workspace::events::FileRenamed| b()),
            events.subscribe(move |_: &workspace::events::EntriesDeleted| c()),
            events.subscribe(move |_: &workspace::events::EntriesChanged| d()),
            events.subscribe(move |_: &workspace::events::FilesWritten| e()),
            events.subscribe(move |_: &remote::events::TransferFinished| f()),
        ];
        self.read_for = None;
    }

    /// A walk of the local copy for the span (when none runs): on a worker, woken when done.
    fn read(&mut self) {
        let Some(state) = self.project.and_then(crate::session::session) else { return };
        let span = self.span;
        let (from, to) = span.bounds(now());
        self.walk.set_waker(&self.waker);
        self.walk.send(WalkMessage::Walk(Box::new(move || {
            let rows = state.changed_between(from, to);
            let stamps = rows.iter().map(Stamp::of).collect();
            (span, (rows, stamps))
        })));
        self.walk.drain();
    }

    /// The walk's files taken in: `true` if they came.
    fn take_read(&mut self) -> bool {
        self.walk.drain();
        if !self.walk_seen.changed(self.walk.model().found.stamp()) {
            return false;
        }
        let found = self.walk.model().found.get().as_ref().and_then(reactive::Handoff::take);
        let Some((span, (rows, stamps))) = found else { return false };
        self.read_for = Some(span);
        (self.rows, self.stamps) = (rows, stamps);
        self.generation += 1;
        true
    }

    /// Read again when what's shown isn't the span's, or the files changed since.
    fn read_if_needed(&mut self) {
        if self.walk.model().reading {
            return;
        }
        if self.read_for != Some(self.span) || self.walk.model().stale {
            self.read();
        }
    }

    fn choose(&mut self, span: Span) {
        if span != self.span {
            self.span = span;
            self.scroll = 0.0;
            self.hovered_row = None;
        }
    }

    fn chip_at(&self, p: Point) -> Option<Chip> {
        self.chips.iter().find(|(r, _)| r.contains(p)).map(|(_, c)| *c)
    }

    /// The file (an index in `rows`) under `p` (a day's row has none).
    fn row_at(&self, p: Point) -> Option<usize> {
        if !self.list.contains(p) {
            return None;
        }
        let scale = self.scale.max(0.1);
        let scroll = self.scroll.round() / scale;
        // Under the day pinned at the top: its heading, not the file passing beneath.
        if let Some(pinned) = timeline::pinned(&self.items, &self.tops, scroll)
            && (p.y - self.list.min_y()) / scale < timeline::DAY_H - pinned.pushed
        {
            return None;
        }
        let y = (p.y - self.list.min_y()) / scale + scroll;
        match self.items.get(timeline::item_at(&self.tops, y)?)? {
            Item::File(i) => Some(*i),
            Item::Day { .. } => None,
        }
    }

    /// The list for the span's rows `span_rows` (newest first), made again only when the
    /// walk, the span, the search or those rows changed.
    fn make_list(&mut self, span_rows: Vec<usize>) {
        let key = (self.generation, self.span, self.query.text().to_owned(), span_rows.len());
        if self.made_for.as_ref() == Some(&key) {
            return;
        }
        let words = timeline::words(self.query.text());
        self.in_span = span_rows.len();
        self.shown = span_rows
            .into_iter()
            .filter(|&i| self.stamps.get(i).is_some_and(|s| timeline::matches(&s.lower, &words)))
            .collect();
        self.items = timeline::items(&self.shown, &self.stamps);
        self.tops = timeline::tops(&self.items);
        self.made_for = Some(key);
    }

    /// The search changed: the list from its top.
    fn searched(&mut self) {
        self.scroll = 0.0;
        self.hovered_row = None;
    }

    /// Its controls, the topmost first, with their state of use: the calendar while it's
    /// open (over everything), the search, the list's scrollbar. What they said is done
    /// after: a range chosen, the calendar closed by a press outside it, the search changed
    /// or left (the keys go nowhere then).
    fn with_controls<R: Default>(
        &mut self,
        f: impl FnOnce(&mut Controls, &mut [&mut dyn Control]) -> R,
    ) -> R {
        let mut f = Some(f);
        let mut said = None;
        // Called once, always: what `f` said.
        self.use_parts(&mut |c, parts| said = f.take().map(|f| f(c, parts)));
        said.unwrap_or_default()
    }

    /// [`Self::with_controls`] without a result (not generic: it calls itself to let the
    /// keys go).
    fn use_parts(&mut self, f: &mut dyn FnMut(&mut Controls, &mut [&mut dyn Control])) {
        let (mut answer, mut edited, mut left) = (None, false, false);
        let open = self.picker.is_some();
        {
            // While it's closed, its place takes nothing.
            let mut calendar =
                self.picker.as_mut().map(|picker| RangePart { picker, answer: &mut answer });
            let mut search =
                search::SearchPart { field: &mut self.query, edited: &mut edited, left: &mut left };
            let mut list = Thumb { bar: &mut self.bar, offset: &mut self.scroll };
            let mut parts: [&mut dyn Control; 3] = [&mut calendar, &mut search, &mut list];
            f(&mut self.controls, &mut parts);
        }
        match answer {
            Some(RangeAnswer::Chose(event)) => self.picker_event(event),
            Some(RangeAnswer::Outside) => {
                self.picker = None;
                self.closed_outside = true;
            }
            None => {}
        }
        if edited {
            self.searched();
        }
        if left || (open && self.picker.is_none()) {
            self.use_parts(&mut |c, parts| c.focus(parts, None));
        }
    }

    /// The search has the keys.
    fn typing(&self) -> bool {
        self.controls.focused() == Some(SEARCH)
    }

    fn open_picker(&mut self) {
        let today = local_time::today();
        let presets = ui_components::date_range::standard_presets(today, false);
        let range = match self.span {
            Span::Days(a, b) => Some((a, b)),
            _ => None,
        };
        let mut picker = DateRangePicker::new(today, presets, range);
        picker.max = Some(today);
        self.picker = Some(picker);
        // Open, it has the keys (its fields, its days).
        self.with_controls(|c, parts| c.focus(parts, Some(CALENDAR)));
    }

    fn picker_event(&mut self, event: PickerEvent) {
        let picker = self.picker.take();
        match event {
            PickerEvent::Preset(i) => {
                let range = picker.and_then(|p| p.presets.get(i).and_then(|p| p.range));
                if let Some((a, b)) = range {
                    self.choose(Span::Days(a, b));
                }
            }
            PickerEvent::Apply(a, b) => self.choose(Span::Days(a, b)),
            PickerEvent::Cancel => {}
        }
    }

    /// The paths of the rows shown, one a line.
    fn all_paths(&self) -> String {
        let paths: Vec<&str> = self.shown.iter().map(|&i| self.rows[i].path.as_str()).collect();
        paths.join("\n")
    }
}

/// A day's heading on the line: its ring, its name, its date and how many of its files
/// are shown, in a row of [`timeline::DAY_H`] from `top`.
struct DayHeading {
    day: Date,
    count: usize,
    today: Date,
    lane: f32,
    top: f32,
}

impl DayHeading {
    fn paint(
        &self,
        layer: &mut render_api::Layer,
        text: &mut text_layout::TextSystem,
        ds: &Ctx<'_>,
    ) {
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        let h = px(timeline::DAY_H);
        let mid = (self.top + h / 2.0).round();
        let ring = Some((px(DOT_RING), p.editor_background));
        timeline::dot(layer, (Point::new(self.lane, mid), px(DOT_R)), (ring, p.accent));
        let day_font = ds.ui_font(type_scale::BODY).with_weight(text_layout::Font::SEMIBOLD);
        let quiet = ds.ui_font(type_scale::FIELD);
        let (name, date) = local_time::day_heading(self.day, self.today);
        let x = self.lane + px(TEXT_X);
        let base = ds::optical_baseline(self.top, h, &day_font);
        let name = text.shape_line(&name, &day_font);
        draw_text(layer, (&name, (x, base), p.text));
        let more = format!("{date} · {}", tr!("remote.changed_count", count = self.count));
        let more = text.shape_line(&more, &quiet);
        draw_text(layer, (&more, (x + name.width + px(MORE_GAP), base), p.text_muted));
    }
}

/// The header's line height, and the search field's width (logical pixels).
const HEADER_H: f32 = 44.0;
/// A row under the mouse: the text's alpha over it.
const ROW_HOVER: f32 = 0.05;
const FIELD_MIN: f32 = 180.0;
const FIELD_MAX: f32 = 280.0;
/// A day's dot on the timeline (logical pixels: its ring, its radius), a row's text from the
/// lane, before "more".
const DOT_RING: f32 = 1.6;
const DOT_R: f32 = 5.0;
const TEXT_X: f32 = 20.0;
const MORE_GAP: f32 = 10.0;

impl Viewer for ChangedFiles {
    fn text_editing(&self) -> Option<&dyn ui_components::TextEditing> {
        Some(self)
    }

    fn text_editing_mut(&mut self) -> Option<&mut dyn ui_components::TextEditing> {
        Some(self)
    }

    fn set_data(&mut self, data: &dyn std::any::Any) {
        let given = ui_components::Given::of(data);
        #[cfg(feature = "snapshot")]
        let given = given.on(|sample: &Sample| self.show_sample(sample));
        given.on(|data: &ChangedData| self.watch(data));
    }

    fn poll(&mut self) -> bool {
        self.take_read()
    }

    fn scroll(&mut self, _dx: f32, dy: f32) -> bool {
        let before = self.scroll;
        self.scroll = (self.scroll + dy).clamp(0.0, self.max_scroll);
        self.scroll != before
    }

    /// A press, `clicks` in a row: a click, a file under it browsed once and kept by two.
    fn press(&mut self, p: Point, clicks: u32) -> Option<ViewerAction> {
        self.clicks = clicks;
        let action = self.click(p);
        self.clicks = 1;
        action
    }

    fn click(&mut self, p: Point) -> Option<ViewerAction> {
        // Its controls first: the calendar (a press outside closes it), the search (its ×,
        // or the keys to it; a click elsewhere takes them back), the scrollbar's thumb.
        let open = self.picker.is_some();
        let pressed = self.with_controls(|c, parts| c.press(parts, p, 1));
        if open {
            // On "Days…" itself: only closed; on another chip: it goes on to it.
            if std::mem::take(&mut self.closed_outside) && self.chip_at(p) == Some(Chip::Pick) {
                return None;
            }
            if self.picker.is_some() || self.chip_at(p).is_none() {
                return None;
            }
            return self.click(p);
        }
        if pressed.is_some() {
            return None;
        }
        match self.chip_at(p) {
            Some(Chip::Quick(i)) => {
                self.choose(Span::QUICK[i]);
                return None;
            }
            Some(Chip::Pick) => {
                self.open_picker();
                return None;
            }
            None => {}
        }
        let i = self.row_at(p)?;
        let root = self.project.and_then(crate::session::session)?.saved.local.clone();
        // Browsed: the next row clicked takes its group's provisional tab; two clicks keep
        // it (plan 117).
        let path = root.join(&self.rows[i].path);
        let opening = workbench_model::Opening::of_clicks(self.clicks);
        Some(ViewerAction::Open(workbench_model::FileOpening::of(path).opening(opening)))
    }

    fn drag(&mut self, p: Point) -> bool {
        self.with_controls(|c, parts| c.drag(parts, p)).is_some_and(|(_, moved)| moved)
    }

    fn release(&mut self) -> bool {
        self.with_controls(|c, parts| c.release(parts)).is_some_and(|(_, changed)| changed)
    }

    fn hover(&mut self, p: Point) -> bool {
        let mut changed = self.with_controls(|c, parts| c.hover(parts, Some(p)));
        // Over the open calendar: nothing under it lights up.
        if self.picker.as_ref().is_some_and(|picker| picker.rect().contains(p)) {
            return changed;
        }
        let (chip, row) = (self.chip_at(p), self.row_at(p));
        changed |= chip != self.hover || row != self.hovered_row;
        (self.hover, self.hovered_row) = (chip, row);
        changed
    }

    fn context_menu(&mut self, p: Point) -> Option<Vec<ViewMenuEntry>> {
        let i = self.row_at(p)?;
        self.menu = Some(self.rows[i].path.clone());
        Some(vec![
            ViewMenuEntry::item(COPY_PATH, t("remote.changed_copy_path")).with_icon("copy"),
            ViewMenuEntry::item(COPY_ALL, t("remote.changed_copy_all")).with_icon("list"),
            ViewMenuEntry::Separator,
            ViewMenuEntry::item(PROPERTIES, t("remote.menu_properties")).with_icon("info"),
        ])
    }

    /// The row its menu was opened on, a file of the local copy: the other modules' menus for
    /// it follow (plan 108).
    fn menu_targets(&self) -> Vec<workbench_model::Target> {
        crate::views::local_targets(self.project, self.menu.iter())
    }

    /// The remote project's: its own menu isn't offered again under its rows.
    fn menu_domain(&self) -> Option<&'static str> {
        Some(crate::TOOL)
    }

    fn command(&mut self, id: &str) -> bool {
        // The part with the keys: the calendar's fields, the search.
        if self.with_controls(|c, parts| c.command(parts, id)).is_some() {
            return true;
        }
        // While the calendar is open, the commands are its only.
        if self.picker.is_some() {
            return false;
        }
        match id {
            COPY_PATH => {
                let Some(path) = self.menu.take() else { return false };
                self.action = Some(ViewerAction::Request(AppRequest::CopyText(path)));
            }
            COPY_ALL => {
                self.menu = None;
                let all = self.all_paths();
                self.action = Some(ViewerAction::Request(AppRequest::CopyText(all)));
            }
            PROPERTIES => {
                let (Some(project), Some(path)) = (self.project, self.menu.take()) else {
                    return false;
                };
                self.action = Some(crate::views::properties_view::action(project, vec![path]));
            }
            _ => return false,
        }
        true
    }

    fn take_action(&mut self) -> Option<ViewerAction> {
        self.action.take()
    }

    fn paint(&mut self, mut ctx: ViewerPaint<'_>) {
        self.paint_view(ctx.lend());
        ui_components::Frames { loading: self.walk.model().reading, ..Default::default() }
            .ask(ctx.scene, "remote-changes");
    }

    fn in_tab(&self) -> Option<&dyn ui_components::InTab> {
        Some(self)
    }

    fn in_tab_mut(&mut self) -> Option<&mut dyn ui_components::InTab> {
        Some(self)
    }

    fn upkeep(&self) -> Option<&dyn ui_components::Upkeep> {
        Some(self)
    }

    fn upkeep_mut(&mut self) -> Option<&mut dyn ui_components::Upkeep> {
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
}

/// Made-up files for a snapshot: over the last days, some still to upload, a search typed.
#[cfg(feature = "snapshot")]
struct Sample {
    query: String,
    /// Scrolled into the list (physical pixels): a day pinned at its top.
    scroll: f32,
}

#[cfg(feature = "snapshot")]
impl ChangedFiles {
    fn show_sample(&mut self, sample: &Sample) {
        let now = now();
        let paths = [
            "public/build/shop.css",
            "assets/components/ProductCard.tsx",
            "src/Pricing/PriceCalculator.php",
            "public/.htaccess",
            "src/Pricing/PercentOff.php",
            "docs/pricing.md",
            "src/Catalog/ProductRepository.php",
            "src/Order/OrderStatus.php",
            "src/Order/Checkout.php",
            "templates/checkout/summary.html",
            "public/index.php",
            "composer.json",
        ];
        let ages =
            [600, 640, 700, 1500, 1700, 86_400, 86_500, 87_000, 88_000, 92_000, 260_000, 262_000];
        self.rows = paths
            .iter()
            .zip(ages)
            .enumerate()
            .map(|(i, (path, age))| RecentFile {
                path: (*path).to_owned(),
                modified: now - age,
                size: 1,
                sent: i % 4 != 1,
            })
            .collect();
        self.stamps = self.rows.iter().map(Stamp::of).collect();
        self.span = Span::Hours(24 * 7);
        self.read_for = Some(self.span);
        self.generation += 1;
        // Scrolled: more files a day, so the days pass under the top.
        if sample.scroll > 0.0 {
            let more: Vec<RecentFile> = self
                .rows
                .iter()
                .flat_map(|r| {
                    (1..4).map(|k| RecentFile { modified: r.modified - k * 120, ..r.clone() })
                })
                .collect();
            self.rows.extend(more);
            self.rows.sort_by_key(|r| std::cmp::Reverse(r.modified));
            self.stamps = self.rows.iter().map(Stamp::of).collect();
        }
        self.scroll = sample.scroll;
        self.query.set_text(&sample.query);
        let typing = (!sample.query.is_empty()).then_some(SEARCH);
        self.with_controls(|c, parts| c.focus(parts, typing));
        self.sample = true;
    }
}

/// Opens the tab with made-up files (`search`: a search typed).
#[cfg(feature = "snapshot")]
pub fn snapshot(host: &mut dyn workbench_model::WorkbenchHost, which: &str) -> bool {
    let query = if which == "search" { "image php".to_owned() } else { String::new() };
    let scroll = which.strip_prefix("scrolled").map_or(0.0, |at| at.parse().unwrap_or(900.0));
    host.open_view(&t("remote.changed_tab"), EXTENSION, &Sample { query, scroll })
}

mod capabilities;
#[cfg(test)]
#[path = "../../tests/unit/views/changed_view.rs"]
mod tests;
