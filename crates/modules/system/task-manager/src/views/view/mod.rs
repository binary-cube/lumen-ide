//! The Task Manager's tab: a page that recomposes itself for the room it has, as a
//! responsive web page — a toolbar (scope, grouping, filter, pause, interval; what doesn't
//! fit in its "…"), the whole app's metric cards (or a band of pills, or a line), the parts'
//! table grouped and virtualized (its columns by priority with their chooser, a part's
//! programs under it, or a list of two-line / one-line rows on a narrow page) and a part's
//! detail (on the right, below, or a page with "‹ Back"), resized by its separator. Where
//! each goes is [`crate::views::layout`]'s (pure, kept while nothing changes); what's listed is
//! the view model's ([`crate::model`], built once per look or change); the texts are
//! written once per look ([`texts`]); the graphs aggregated once per new value or width
//! (`spark::PlotCache`). A frame that draws the same allocates nothing.

mod columns;
mod pointer;
mod process_wide;
use kernel::sync::Locked;
use process_wide::ALL_PROJECTS;
use process_wide::PREFERENCES;
#[cfg(test)]
pub(crate) use process_wide::PREFERENCES_TESTS;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, Weak};
use std::time::Instant;

use kernel::{Point, Rect};
use ui_components::charts::spark::PlotCache;
use ui_components::columns::Choice;
use ui_components::control::Controls;
use ui_components::ds::{self, Ctx};
use ui_components::search_field::SearchField;
use ui_components::{EdgeScrollbar, Orientation, Splitter, SplitterStyle};
use workbench_model::ResourceSource;

use crate::application::{Listing, ListingMessage};
use crate::collector::{Frame, History, Hub, Line, Metric, Subscription, Tick};
use crate::model::{Column, GroupKey, Grouping, Item, ViewModel, ViewState};
use crate::views::layout::{COLUMNS, ColumnId, DetailPlace, LayoutCache, LayoutSpec, PageLayout};
use reactive::{Derived, Generation, Store};

mod actions;
mod commands;
mod detail;
mod filter;
mod keys;
mod menu;
mod summary;
mod table;
mod texts;
mod toolbar;
mod viewer;

pub(crate) use keys::{Focus, RowRef};
pub(crate) use summary::{color, reduce};
pub(crate) use texts::{Texts, floor};

/// The keys of the detail's shares (beside the list, below it) in the project's sizes
/// ([`workbench_model::LayoutSizes`]).
pub const DETAIL_RIGHT: &str = "task-manager.detail-right";
pub const DETAIL_BELOW: &str = "task-manager.detail-below";

/// What the user chose that's kept in the settings (the columns, the detail's share): read
/// at startup and after every change ([`set_preferences`]), written by the views through
/// the module's command ([`crate::SAVE`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Preferences {
    pub choices: [Choice; COLUMNS.len()],
    /// The widths the columns were dragged to (logical pixels, 0: as their specs say).
    pub widths: [f32; COLUMNS.len()],
    /// The detail's share of the page on the right (0.15–0.6).
    pub ratio: f32,
    /// How often it looks and how far its graphs reach back (seconds).
    pub interval: i64,
    pub history: i64,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            choices: [Choice::Auto; COLUMNS.len()],
            widths: [0.0; COLUMNS.len()],
            ratio: 0.30,
            interval: 1,
            history: 60,
        }
    }
}

/// The preferences as the settings have them (the views follow).
pub fn set_preferences(preferences: Preferences) {
    *PREFERENCES.locked() = Some(preferences);
}

/// The preferences now.
pub fn preferences() -> Preferences {
    PREFERENCES.locked().unwrap_or_default()
}

/// A metric card of the summary.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Card {
    Cpu,
    Memory,
    Gpu,
    /// Network and disk.
    Io,
}

impl Card {
    /// The column it sorts the table by.
    fn column(self) -> Column {
        match self {
            Card::Cpu => Column::Cpu,
            Card::Memory => Column::Memory,
            Card::Gpu => Column::Gpu,
            Card::Io => Column::Net,
        }
    }
}

/// A popover the view opens over itself (a press outside or Esc closes it).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Popover {
    /// The toolbar's "…": what didn't fit.
    More,
    /// How often it looks, how far back its graphs go.
    Interval,
    /// "Sort by…" (the lists).
    Sort,
    /// The columns' chooser.
    Columns,
}

/// A row of a popover: what a click on it does.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum MenuAction {
    /// A heading (not clickable): its label's index in [`texts::Labels::headings`].
    Heading(usize),
    Scope(bool),
    Grouping(Grouping),
    Pause,
    Interval(i64),
    History(i64),
    Sort(Column),
    Column(ColumnId),
    ResetColumns,
}

/// What's under the mouse (or was clicked): small, copied, nothing allocated.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Hit {
    Scope(bool),
    Grouping(Grouping),
    Filter,
    /// The magnifier of a narrow page's filter (it opens over the bar).
    FilterIcon,
    FilterClear,
    Pause,
    Open(Popover),
    /// A card (a click sorts by its metric), its value (min / avg / max), its chart (a
    /// reading).
    Card(Card),
    CardValue(Card),
    CardChart(Card),
    Header(ColumnId),
    /// The edge on a column's right (dragged to resize it, double-clicked to fit it).
    Edge(ColumnId),
    Group(GroupKey),
    /// A row of the list (by its item's place).
    Row(usize),
    /// A part's chevron: its programs listed or not.
    Expand(usize),
    ClearFilter,
    Resume,
    CloseDetail,
    Back,
    /// A chart of the detail (by its metric).
    DetailChart(Metric),
    Menu(MenuAction),
    /// The popover's own area (a press there isn't outside).
    PopoverArea,
    /// One of the selected part's actions (its button in the detail).
    Action(workbench_model::PartAction),
}

/// The graphs' aggregations: the cards' (the whole app's), the detail's (the selected
/// part's), the trend column's (a row each, for the rows shown).
#[derive(Debug, Default)]
pub(crate) struct Plots {
    pub cards: [PlotCache; 5],
    pub trend: Vec<PlotCache>,
    /// The detail's charts (the app's one chart: its axis, its tooltip of every series), by
    /// the first metric each shows; their data made again for each new history.
    pub detail_charts: [ui_components::charts::Chart; 5],
    /// The history their data was made from (its generation, the part's).
    pub detail_seen: Option<u64>,
}

impl kernel::Purge for Plots {
    fn purge(&mut self) {
        *self = Self::default();
    }
}

pub struct TaskManager {
    /// Its hold on the window's collector (the hub: one thread however many views).
    subscription: Option<Subscription>,
    /// Its window's resources, held weakly (the hub holds them while a view shows): given
    /// to its mirror when its tab is split.
    source: Option<Weak<dyn ResourceSource>>,
    /// Its tab is visible: the hub looks for it.
    shown: bool,
    /// The app's waker was given to the hub.
    waker_given: bool,
    /// What it lists from: the look shown, what it chose, whether it's paused (plan 104t).
    listing: Store<Listing>,
    /// What it lists, for the look and the choice it was made from (their stamps).
    built: Derived<(Generation, Generation), Arc<ViewModel>>,
    /// The values over time (the copy the last look brought, or made up).
    history: Option<Arc<History>>,
    /// Its clock stopped at this (a made-up Task Manager's: the same picture every run).
    clock: Option<Instant>,
    /// Its texts, written once per look.
    texts: Texts,
    /// The filter (the app's search field: ×, ⌘A; its focus the parts').
    filter: SearchField,
    /// A narrow page's filter, opened over the bar, and its own × while it's empty (from
    /// the last paint).
    filter_open: bool,
    filter_close: Option<Rect>,
    /// The selected part (by its key), its last row (kept when it's gone), its detail open.
    selected: Option<String>,
    /// The part its last right-click menu was opened on, by its key (plan 108).
    menu_on: Option<String>,
    last_selected: Option<Arc<Line>>,
    detail_open: bool,
    /// Bumped by each selection (the detail's graphs are another part's).
    selection_epoch: u64,
    /// Every open project shown (else this window's).
    all: bool,
    /// The columns chosen and the detail's shares: the project's as dragged in it
    /// ([`DETAIL_RIGHT`], [`DETAIL_BELOW`]), else the settings' on the right.
    choices: [Choice; COLUMNS.len()],
    /// The widths the columns were dragged to (logical pixels, 0: as their specs say).
    widths: [f32; COLUMNS.len()],
    /// A column's edge held: the column, where it was pressed and how wide it was then
    /// (physical pixels).
    resizing: Option<(ColumnId, f32, f32)>,
    /// A column's edge double-clicked: fitted to its content at the next paint (its texts
    /// are measured there).
    fit_pending: Option<ColumnId>,
    /// How many clicks in a row the last press was.
    clicks: u32,
    ratio_right: f32,
    ratio_below: f32,
    /// The project's dragged sizes (the detail's shares are kept there).
    sizes: Option<workbench_model::LayoutSizes>,
    /// The settings' preferences seen last (another view or the settings window changed
    /// them: followed).
    preferences: Preferences,
    popover: Option<(Popover, Rect)>,
    /// The open popover's rows (reused).
    menu: Vec<MenuAction>,
    scroll: f32,
    max_scroll: f32,
    bar: EdgeScrollbar,
    detail_scroll: f32,
    detail_max: f32,
    detail_bar: EdgeScrollbar,
    /// The list's scroll when its detail opened on a page ("‹ Back" returns to it).
    back_to: Option<f32>,
    splitter: Splitter,
    /// Where the held separator's line was dragged to (physical pixels on its axis).
    split_at: Option<f32>,
    /// Its parts' state of use (see [`TaskManager::with_controls`]): a press on none of
    /// them leaves their focus as it was, since the view's own ring ([`Focus`]) gives it.
    controls: Controls,
    layouts: LayoutCache,
    plots: Plots,
    hits: Vec<(Rect, Hit)>,
    /// Texts drawn cut (their whole in a tooltip): where, and which row.
    cut: Vec<(Rect, usize)>,
    hover: Option<Hit>,
    mouse: Option<Point>,
    /// It has the keyboard (its filter's caret solid, its focus ring drawn).
    focused: bool,
    /// What has its keys (a control, a card, the table, the detail), and whether the ring
    /// shows it (after a key, not after a click).
    focus: Focus,
    ring: bool,
    /// The row the table's keys are on (else the selected part's), its number (bumped by
    /// each move) and its place found for a model.
    cursor: Option<RowRef>,
    cursor_epoch: u64,
    cursor_cache: Option<(CursorStamp, Option<usize>)>,
    /// The cursor's row as drawn last (its ring).
    cursor_rect: Option<Rect>,
    /// The row the keys are on this frame, to be drawn with their ring as its edge (no ring
    /// drawn over it: one outline, not two).
    ringed_row: Option<usize>,
    /// The keys' ring: drawn only around a part that shows nothing of its own (a button, a
    /// card); a row (its edge) and the filter (its border) show it themselves.
    keys_ring: ds::KeysRing,
    /// What Tab goes through, in the order drawn (reused).
    stops: Vec<(Rect, Focus)>,
    /// The open popover's row the keys are on.
    menu_at: Option<usize>,
    /// An action asked first (in the module's modal): the question's identity, the part's
    /// key, the action.
    asking: Option<(crate::views::confirm::Question, String, workbench_model::PartAction)>,
    /// What it tells the user (how an action went), taken by the app as toasts.
    notifications: Vec<workbench_model::Notification>,
    /// What it asks the app to do (save the preferences).
    action: Option<ui_components::ViewerAction>,
    /// The theme as it draws it (its muted text readable on a card), made once a theme.
    themed: Option<(ThemeKey, Arc<ui_components::Palette>)>,
}

/// What the cursor's place was found for: the model's stamp, the cursor's and the
/// selection's numbers.
type CursorStamp = ((u64, u64), u64, u64);

/// The colors a theme's copy is made from.
type ThemeKey = [u32; 32];

fn theme_key(p: &ui_components::Palette) -> ThemeKey {
    let mut key = [0; 32];
    let colors = [
        p.editor_background,
        p.text,
        p.text_muted,
        p.accent,
        p.border,
        p.card_border,
        p.warning,
        p.danger,
    ];
    for (i, c) in colors.iter().enumerate() {
        key[i * 4..i * 4 + 4].copy_from_slice(&[
            c.r.to_bits(),
            c.g.to_bits(),
            c.b.to_bits(),
            c.a.to_bits(),
        ]);
    }
    key
}

impl Default for TaskManager {
    fn default() -> Self {
        let all = ALL_PROJECTS.load(Ordering::Relaxed);
        let state = ViewState { grouping: grouping(all), ..ViewState::default() };
        let preferences = preferences();
        Self {
            subscription: None,
            menu_on: None,
            source: None,
            shown: false,
            waker_given: false,
            listing: Store::new(Listing::new(state)),
            built: Derived::default(),
            history: None,
            clock: None,
            texts: Texts::default(),
            filter: SearchField::new(),
            filter_open: false,
            filter_close: None,
            selected: None,
            last_selected: None,
            detail_open: false,
            selection_epoch: 0,
            all,
            choices: preferences.choices,
            widths: preferences.widths,
            resizing: None,
            fit_pending: None,
            clicks: 1,
            ratio_right: preferences.ratio,
            ratio_below: 0.45,
            sizes: None,
            preferences,
            popover: None,
            menu: Vec::new(),
            scroll: 0.0,
            max_scroll: 0.0,
            bar: EdgeScrollbar::default(),
            detail_scroll: 0.0,
            detail_max: 0.0,
            detail_bar: EdgeScrollbar::default(),
            back_to: None,
            splitter: Splitter::new(SplitterStyle::default(), Orientation::Vertical),
            split_at: None,
            controls: Controls::sticky(),
            layouts: LayoutCache::default(),
            plots: Plots::default(),
            hits: Vec::new(),
            cut: Vec::new(),
            hover: None,
            mouse: None,
            focused: false,
            focus: Focus::Table,
            ring: false,
            cursor: None,
            cursor_epoch: 0,
            cursor_cache: None,
            cursor_rect: None,
            ringed_row: None,
            keys_ring: ds::KeysRing::default(),
            stops: Vec::new(),
            menu_at: None,
            asking: None,
            notifications: Vec::new(),
            action: None,
            themed: None,
        }
    }
}

impl std::fmt::Debug for TaskManager {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TaskManager")
            .field("lines", &self.frame().lines.len())
            .finish_non_exhaustive()
    }
}

/// How a view groups first: by project in the view of every project, else by kind.
fn grouping(all: bool) -> Grouping {
    if all { Grouping::Project } else { Grouping::Kind }
}

/// The sorting column of a table's column (the trend, the project and the details sort
/// nothing).
pub(crate) fn sort_column(column: ColumnId) -> Option<Column> {
    Some(match column {
        ColumnId::Name => Column::Name,
        ColumnId::Cpu => Column::Cpu,
        ColumnId::Memory => Column::Memory,
        ColumnId::Network => Column::Net,
        ColumnId::Disk => Column::Disk,
        ColumnId::Gpu => Column::Gpu,
        ColumnId::Threads => Column::Threads,
        ColumnId::Project | ColumnId::Trend | ColumnId::Detail => return None,
    })
}

/// The table's column of a sorting column.
pub(crate) fn column_of(column: Column) -> ColumnId {
    match column {
        Column::Name => ColumnId::Name,
        Column::Cpu => ColumnId::Cpu,
        Column::Memory => ColumnId::Memory,
        Column::Net => ColumnId::Network,
        Column::Disk => ColumnId::Disk,
        Column::Gpu => ColumnId::Gpu,
        Column::Threads => ColumnId::Threads,
    }
}

impl TaskManager {
    /// Where the numbers come from (the app's resources).
    pub fn set_source(&mut self, source: Arc<dyn ResourceSource>) {
        let labels = crate::collector::FrameLabels::translated();
        let subscription = Hub::subscribe(&source, labels, self.all);
        self.source = Some(Arc::downgrade(&source));
        subscription.set_shown(self.shown);
        self.subscription = Some(subscription);
        self.waker_given = false;
    }

    /// Its tab shown or hidden: the hub looks while one of its views is shown.
    pub fn show(&mut self, shown: bool) {
        self.shown = shown;
        if let Some(subscription) = &self.subscription {
            subscription.set_shown(shown);
        }
    }

    /// `message` to its list, taken at once (what it reads next sees it).
    fn tell(&mut self, message: ListingMessage) {
        self.listing.send(message);
        let before = self.listing.model().look.stamp();
        self.listing.drain();
        // A new look shown: the selected part's last row kept (gone, its detail says so).
        if self.listing.model().look.stamp() != before
            && let Some(selected) = &self.selected
            && let Some(line) = self.listing.model().look.get().frame.line(selected)
        {
            self.last_selected = Some(Arc::new(line.clone()));
        }
    }

    /// What it listed last (empty before the first).
    fn last_model(&self) -> Arc<ViewModel> {
        self.built.last().cloned().unwrap_or_default()
    }

    /// The look shown.
    fn frame(&self) -> &Arc<Frame> {
        &self.listing.model().look.get().frame
    }

    /// What it chose (sorting, filter, folded groups, grouping, opened parts).
    fn state(&self) -> &ViewState {
        self.listing.model().state.get()
    }

    /// What it lists now (made again only when the look or its choice changed).
    pub fn model(&mut self) -> Arc<ViewModel> {
        let listing = self.listing.model();
        let stamps = (listing.look.stamp(), listing.state.stamp());
        let clock = self.clock;
        let built = self.built.get(stamps, || {
            let now = clock.unwrap_or_else(Instant::now);
            let stamp = (stamps.0.get(), stamps.1.get());
            Arc::new(ViewModel::build(
                Arc::clone(&listing.look.get().frame),
                listing.state.get(),
                (stamp, now),
            ))
        });
        Arc::clone(built)
    }

    /// The parts shown: those matching the filter, sorted.
    pub fn shown_names(&mut self) -> Vec<String> {
        self.model().shown_lines().map(|l| l.name.clone()).collect()
    }

    /// Every open project shown (else this window's).
    pub fn set_all(&mut self, all: bool) {
        self.all = all;
        ALL_PROJECTS.store(all, Ordering::Relaxed);
        self.tell(ListingMessage::Group(grouping(all)));
        if let Some(subscription) = &self.subscription {
            subscription.set_all(all);
        }
        self.scroll = 0.0;
    }

    pub fn shows_all(&self) -> bool {
        self.all
    }

    /// Grouped by `grouping` (by project only in the view of every project).
    pub fn set_grouping(&mut self, grouping: Grouping) {
        if self.state().grouping != grouping {
            self.tell(ListingMessage::Group(grouping));
            self.scroll = 0.0;
        }
    }

    pub fn grouping(&self) -> Grouping {
        self.state().grouping
    }

    /// The parts' keys in the order shown (folded groups' left out).
    pub fn visible_keys(&mut self) -> Vec<String> {
        self.model().keys.clone()
    }

    /// Sorted by `column`: again on the same one, the other way.
    pub fn sort_by(&mut self, column: Column) {
        self.tell(ListingMessage::Sort(column));
    }

    pub fn sorted_by(&self) -> (Column, bool) {
        self.state().sort
    }

    /// The part `key` selected and its detail opened (again: unselected, closed).
    pub fn select(&mut self, key: &str) {
        if self.selected.as_deref() == Some(key) {
            self.close_detail();
            self.selected = None;
            self.selection_epoch += 1;
            return;
        }
        self.selected = Some(key.to_owned());
        self.last_selected = self.frame().line(key).cloned().map(Arc::new);
        self.selection_epoch += 1;
        self.set_cursor(Some(RowRef::Part(key.to_owned())));
        self.open_detail();
    }

    /// The selected part's detail shown (on a page: the list's scroll kept for "‹ Back").
    pub fn open_detail(&mut self) {
        if self.selected.is_none() {
            return;
        }
        if !self.detail_open && self.place() == DetailPlace::Page {
            self.back_to = Some(self.scroll);
        }
        self.detail_open = true;
        self.detail_scroll = 0.0;
    }

    /// The detail closed (a page: back to the list, its row and scroll as they were).
    pub fn close_detail(&mut self) {
        self.detail_open = false;
        if let Some(scroll) = self.back_to.take() {
            self.scroll = scroll;
        }
    }

    pub fn detail_open(&self) -> bool {
        self.detail_open && self.selected.is_some()
    }

    /// Where its detail opens on the page as it was last laid out.
    pub fn place(&self) -> DetailPlace {
        self.layouts.last().map_or(DetailPlace::Right, |l| l.place)
    }

    /// The page as it was last laid out.
    pub fn page(&self) -> Option<&PageLayout> {
        self.layouts.last()
    }

    /// Group `key` folded / opened.
    pub fn toggle_group(&mut self, key: GroupKey) {
        self.tell(ListingMessage::Fold(key));
    }

    /// Part `key`'s programs listed under it, or not.
    pub fn toggle_expanded(&mut self, key: &str) {
        self.tell(ListingMessage::Expand(key.to_owned()));
    }

    /// The filter's text changed.
    fn filtered(&mut self) {
        if self.state().filter != self.filter.text() {
            self.tell(ListingMessage::Filter(self.filter.text().to_owned()));
            self.scroll = 0.0;
        }
    }

    /// The filter emptied.
    pub fn clear_filter(&mut self) {
        self.filter.set_text("");
        self.filtered();
    }

    /// Paused (what's shown stays, the looks wait) or going on (the last look shown).
    pub fn set_paused(&mut self, paused: bool) {
        self.tell(ListingMessage::Pause(paused));
    }

    pub fn is_paused(&self) -> bool {
        self.paused()
    }

    fn paused(&self) -> bool {
        *self.listing.model().paused.get()
    }

    /// A new look from the hub (kept aside while paused).
    pub fn take(&mut self, tick: Tick) {
        // The values over time as they were with it (live while paused too, as the hub's).
        if let Some(history) = &tick.history {
            self.history = Some(Arc::clone(history));
        }
        self.tell(ListingMessage::Look(tick));
    }

    /// A frame taken as the next look (the tests').
    pub fn take_frame(&mut self, frame: Frame) {
        let listing = self.listing.model();
        let waiting = listing.waiting().map_or(0, |t| t.generation);
        let generation = listing.look.get().number.max(waiting) + 1;
        self.take(Tick { generation, now: Arc::new(frame), history: None });
    }

    pub fn selected(&self) -> Option<&str> {
        self.selected.as_deref()
    }

    /// The selected part as it stands (its last row when gone).
    pub fn selection(&self) -> Option<crate::model::Selected> {
        let key = self.selected.as_deref()?;
        crate::model::selection(self.frame(), key, self.last_selected.as_deref())
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/views/view.rs"]
mod tests;
