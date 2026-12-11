//! The grid's state and what the mouse and the keys do to it (its drawing: `paint.rs`).

mod layout;
mod rows;
mod toolbar;
use std::ops::Range;
use std::time::Instant;

use icons::Icons;
use kernel::{Point, Rect};
use render_api::Scene;
use text_layout::TextSystem;
use ui_kit::TextInput;

use super::MENU_PREFIX;
use super::aggregate::Aggregates;
use super::copy::{Extractor, copy_text};
use super::filter::{
    self, GridFilter, cycle_sort, order_text, parse_order, parse_where, where_text,
};
use super::layout::{ColumnLayout, SavedLayout};
use super::paging::Paging;
use super::selection::{CellPos, Selection};
use super::source::{CellRef, GridQuery, GridSource, RowState, SortKey, SourceStatus};
use super::toolbar::{Tool, ToolbarLayout, ToolbarSpec};
use crate::palette::Palette;
use crate::scrollbar::{EdgeScrollbar, ScrollMetrics, Scrollbar, ScrollbarStyle};
use crate::splitter::Orientation;
use crate::tools::panel::KeyReach;
use crate::viewer::{PressMods, ViewMenuEntry, ViewerCursor, ViewerKey};
pub use picked::{MOST_PICKED_ROWS, Picked};

mod extractor_list;
mod find_copy;
mod keys;
mod menus;
mod picked;
mod pointer;

/// Heights and paddings (logical pixels).
pub(super) const TOOLBAR_H: f32 = 46.0;
pub(super) const FILTER_H: f32 = 44.0;
pub(super) const FIND_H: f32 = 42.0;
pub(super) const HEADER_H: f32 = crate::table::HEADER_H;
pub(super) const ROW_H: f32 = 28.0;
pub(super) const BOTTOM_H: f32 = 32.0;
pub(super) const CELL_PAD: f32 = 10.0;
/// How near a header's edge the mouse resizes it.
pub(super) const GRIP: f32 = 4.0;
/// A cell's text is cut to this many characters before it's shaped.
pub(super) const CELL_CHARS: usize = 240;
/// At most this many selected cells are added up (a column of millions isn't).
const AGGREGATE_LIMIT: usize = 100_000;
/// At most this many matches of ⌘F are kept.
const FIND_LIMIT: usize = 10_000;

/// What a part of the grid's chrome is (its rows and headers are found by place).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Hit {
    First,
    Back,
    Forward,
    Last,
    PageSize,
    Refresh,
    Cancel,
    Count,
    Transpose,
    FindToggle,
    Where,
    Order,
    ClearWhere,
    ClearOrder,
    Find,
    ClearFind,
    FindPrev,
    FindNext,
    FindClose,
    RecordPrev,
    RecordNext,
    Corner,
    AddRow,
    DeleteRows,
    Revert,
    Submit,
    /// The "…" holding the tools that didn't fit (its menu is the app's).
    More,
    /// The data extractor's pill ("CSV ▾"), and a row of its popover.
    Extractor,
    ExtractorRow(usize),
    /// The large editor's buttons, and its text.
    BigApply,
    BigCancel,
    BigArea,
}

/// The toolbar's button of `tool` (`None`: a text, the loader).
pub(super) fn tool_hit(tool: Tool) -> Option<Hit> {
    Some(match tool {
        Tool::First => Hit::First,
        Tool::Back => Hit::Back,
        Tool::Forward => Hit::Forward,
        Tool::Last => Hit::Last,
        Tool::PageSize => Hit::PageSize,
        Tool::Cancel => Hit::Cancel,
        Tool::Add => Hit::AddRow,
        Tool::Delete => Hit::DeleteRows,
        Tool::Revert => Hit::Revert,
        Tool::Submit => Hit::Submit,
        Tool::Refresh => Hit::Refresh,
        Tool::Find => Hit::FindToggle,
        Tool::Transpose => Hit::Transpose,
        Tool::More => Hit::More,
        Tool::Extractor => Hit::Extractor,
        Tool::Range | Tool::Of | Tool::Loader => return None,
    })
}

/// The toolbar's tool behind `hit` (`None`: not a toolbar's button).
pub(super) fn hit_tool(hit: Hit) -> Option<Tool> {
    Some(match hit {
        Hit::First => Tool::First,
        Hit::Back => Tool::Back,
        Hit::Forward => Tool::Forward,
        Hit::Last => Tool::Last,
        Hit::PageSize => Tool::PageSize,
        Hit::Cancel => Tool::Cancel,
        Hit::AddRow => Tool::Add,
        Hit::DeleteRows => Tool::Delete,
        Hit::Revert => Tool::Revert,
        Hit::Submit => Tool::Submit,
        Hit::Refresh => Tool::Refresh,
        Hit::FindToggle => Tool::Find,
        Hit::Transpose => Tool::Transpose,
        Hit::More => Tool::More,
        Hit::Extractor => Tool::Extractor,
        _ => return None,
    })
}

/// The command a view runs a toolbar's action by (its keys shown in the tooltips and the
/// "…" menu): given by the view, which knows its commands.
pub type ToolCommands = fn(Tool) -> Option<&'static str>;

/// What a press is dragging.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Drag {
    /// A column's right edge (its source index), from where and how wide it was.
    Resize {
        col: usize,
        x: f32,
        width: f32,
    },
    /// A header pressed (its place among those shown): a click sorts, a drag moves it.
    Header {
        pos: usize,
        from: Point,
        shift: bool,
        moved: bool,
    },
    /// Cells being selected.
    Select,
    /// Row numbers being selected (rows).
    Rows,
    VBar,
    HBar,
    /// Text being selected in a field.
    Field(Field),
    /// Text being selected in the large editor (or its scrollbar's thumb dragged).
    Big,
}

/// What has a tooltip without being clicked: a header's marks, a button that can't be
/// used now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Mark {
    /// A toolbar's button disabled (the pages' arrows at an end).
    Disabled(Tool),
    /// The column is (part of) the primary key.
    Key,
    /// The rows are ordered by it: which way, its place among the order's columns, how
    /// many there are.
    Sort { descending: bool, place: usize, of: usize },
}

/// Which field has the keys.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Field {
    Where,
    Order,
    Find,
}

/// Where something was right-clicked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MenuTarget {
    Cell(CellPos),
    Header(usize),
}

/// What the grid asks of its view.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GridAction {
    /// This text on the clipboard.
    Copy(String),
    /// The clipboard's text pasted as ⌘V pastes it, into the grid's text having the keys
    /// (the large editor's Paste row): the view asks the app.
    Paste,
    /// The pending changes submitted: shown first, then run.
    Submit,
    /// Every row (the order and filter applied, not just the page) written in `format` (an
    /// extractor's id, or the workbook's: [`super::export::ExportFormat::find`]): to a file
    /// the view asks for, or on the clipboard (a small result).
    Export { format: String, clipboard: bool },
    /// A command run by its id (the extractors' module's: the choice saved, "Configure CSV
    /// Formats…").
    Command(String),
}

/// A row of the data extractors' popover.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum PopRow {
    /// A group's heading.
    Heading(String),
    /// An extractor (one with a problem can't be chosen: why, beside it).
    Choice { id: String, name: String, problem: Option<String> },
    /// "Skip Computed Columns" (`computed`) / "Skip Generated Columns".
    Toggle { computed: bool, label: String },
    /// A command of the extractors' module.
    Action { command: &'static str, label: String },
    /// A line of explanation.
    Note(String),
}

/// What the grid draws with.
pub struct GridPaint<'a> {
    pub bounds: Rect,
    pub scale: f32,
    pub text: &'a mut TextSystem,
    pub scene: &'a mut Scene,
    pub palette: &'a Palette,
    pub icons: &'a Icons,
}

impl std::fmt::Debug for GridPaint<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GridPaint").field("bounds", &self.bounds).finish_non_exhaustive()
    }
}

/// Where the last paint put things (physical pixels).
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Geometry {
    pub bounds: Rect,
    pub scale: f32,
    /// The headers' row.
    pub header: Rect,
    /// The rows' area (under the headers, the row numbers included).
    pub body: Rect,
    /// The row numbers' width.
    pub gutter: f32,
    pub row_h: f32,
    /// The rows shown on the page.
    pub rows: u64,
}

/// ⌘F in the rows.
#[derive(Debug, Default)]
pub(super) struct Find {
    /// Its field (the app's search field: × empties it; its caret while it has the keys).
    pub search: crate::search_field::SearchField,
    pub open: bool,
    pub matches: Vec<CellPos>,
    pub current: usize,
    /// The matches must be looked for again (the text or the rows changed).
    pub stale: bool,
}

/// The grid (see the module's doc), over a source `S`.
pub struct DataGrid<S: GridSource> {
    /// The value editors it offers beyond the built-in ones (the load's, given by its view).
    pub(super) value_editors: super::value_editor::ValueEditors,
    /// The columns' edges as last drawn (physical pixels), a buffer kept from frame to frame.
    pub(super) edges: Vec<f32>,
    /// The columns shown as last drawn, a buffer kept from frame to frame.
    pub(super) shown_columns: Vec<usize>,
    /// A row's number as last written (a kept text).
    pub(super) row_label: String,
    /// A cell's text as last written (a kept text).
    pub(super) cell_text: String,
    /// The fields' usual hints, and the bottom bar's count, kept for the language (and the
    /// total).
    pub(super) hints: kernel::Memo<u64, std::sync::Arc<super::paint::Hints>>,
    pub(super) rows_line: kernel::Memo<(u64, super::Total), Option<std::sync::Arc<str>>>,
    /// The row numbers' width, for the digits and the scale it was measured at.
    pub(super) gutter: std::cell::Cell<Option<((usize, u32), f32)>>,
    /// The toolbar's texts about the page, kept for what they say.
    pub(super) bar_texts:
        kernel::Memo<super::paint::BarKey, std::sync::Arc<super::paint::BarTexts>>,
    pub(super) source: S,
    pub(super) paging: Paging,
    pub(super) query: GridQuery,
    pub(super) where_input: TextInput,
    pub(super) order_input: TextInput,
    pub(super) where_error: Option<String>,
    pub(super) order_error: Option<String>,
    pub(super) field: Option<Field>,
    pub(super) layout: ColumnLayout,
    /// A layout to put back once the columns are known.
    pending_layout: Option<SavedLayout>,
    pub(super) selection: Selection,
    /// Rows scrolled (physical pixels), and columns.
    pub(super) scroll_y: f32,
    pub(super) scroll_x: f32,
    pub(super) find: Find,
    /// The field having the keys and why its text isn't understood (drawn last).
    pub(super) field_tip: Option<(String, Rect)>,
    /// One row shown as column – value.
    pub(super) transpose: bool,
    /// The toolbar's layout for its last width and state.
    pub(super) toolbar: kernel::Memo<ToolbarSpec, std::sync::Arc<ToolbarLayout>>,
    /// The tools in the "…" menu now.
    pub(super) collapsed: Vec<Tool>,
    /// A menu its toolbar asked for under one of its buttons ("…", the page size): the
    /// app's menu shows it ([`Self::take_menu`]), its rows coming back as commands.
    pub(super) asked_menu: Option<crate::control::AskedMenu>,
    /// What has a tooltip besides the hits (the headers' marks, disabled buttons).
    pub(super) marks: Vec<(Rect, Mark)>,
    /// The commands behind the toolbar's actions (their keys shown).
    pub(super) commands: Option<ToolCommands>,
    pub(super) geometry: Geometry,
    pub(super) hits: Vec<(Rect, Hit)>,
    pub(super) hover: Option<Hit>,
    /// The mouse over a header (its place), for its hover.
    pub(super) hover_header: Option<usize>,
    drag: Option<Drag>,
    /// Where a header being moved would go (its place), drawn as a line.
    pub(super) drop_at: Option<usize>,
    /// What was asked of the source last (asked again only when it changes).
    requested: Option<(GridQuery, Range<u64>)>,
    /// The first row the source said isn't there (the page ends before it).
    pub(super) end: Option<u64>,
    /// The new rows' ids (shown after the page's).
    pub(super) new_rows: Vec<u64>,
    /// Columns not measured yet are, once rows came.
    pub(super) measure: bool,
    /// Which columns were keys when last looked at: one that becomes a key once its
    /// structure is read (after its width was fitted) is fitted again, its key's mark too.
    keyed: Vec<bool>,
    /// A column (its source index) to fit to its content at the next paint.
    pub(super) fit_pending: Option<usize>,
    action: Option<GridAction>,
    menu_target: Option<MenuTarget>,
    /// The press being handled: its clicks in a row and whether ⇧ was down (a field's
    /// word / all selected, its selection stretched).
    press_clicks: u32,
    press_shift: bool,
    pub(super) vbar: EdgeScrollbar,
    pub(super) hbar: Option<Scrollbar>,
    pub(super) hbar_metrics: ScrollMetrics,
    /// The cell edited in place, and the large editor.
    pub(super) editor: Option<super::edit::CellEditor>,
    pub(super) big: Option<super::edit::BigEditor>,
    /// A cell whose whole value was asked of the source (its place, its column): its large
    /// editor opens once it comes, if the cursor is still on it.
    pub(super) whole_wanted: Option<(u64, usize)>,
    /// Why the last edit wasn't made (shown in the bottom bar until the next change).
    pub(super) notice: Option<String>,
    /// The selection's figures, worked out once per change.
    aggregates: Option<Aggregates>,
    /// Since when the source has been loading (a cancel offered after a moment).
    pub(super) loading_since: Option<Instant>,
    /// Bumped whenever what [`Self::saved_layout`] gives may have changed (a view keeps
    /// it then, not every frame).
    layout_version: u64,
    /// The page size was chosen in the grid (kept with its layout), not given.
    page_chosen: bool,
    /// The project it's shown in (its data extractor is the project's choice).
    project: Option<kernel::ProjectId>,
    /// The extractors' popover: open, its rows, how far they're scrolled, where it was
    /// drawn.
    pub(super) extract_open: bool,
    pub(super) extract_rows: Vec<PopRow>,
    pub(super) extract_scroll: f32,
    pub(super) extract_area: Option<Rect>,
    /// The chosen extractor's name, for the catalog's generation it was read at.
    extract_label: Option<(u64, std::sync::Arc<str>)>,
}

impl<S: GridSource> std::fmt::Debug for DataGrid<S> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DataGrid").field("paging", &self.paging).finish_non_exhaustive()
    }
}

impl<S: GridSource> DataGrid<S> {
    /// A grid over `source`, `page` rows a page (`None`: all of them).
    pub fn new(source: S, page: Option<u32>) -> Self {
        Self {
            value_editors: super::value_editor::ValueEditors::default(),
            edges: Vec::new(),
            shown_columns: Vec::new(),
            row_label: String::new(),
            cell_text: String::new(),
            hints: kernel::Memo::default(),
            rows_line: kernel::Memo::default(),
            gutter: std::cell::Cell::new(None),
            bar_texts: kernel::Memo::default(),
            source,
            paging: Paging::new(page),
            query: GridQuery::default(),
            where_input: TextInput::default(),
            order_input: TextInput::default(),
            where_error: None,
            order_error: None,
            field: None,
            layout: ColumnLayout::default(),
            pending_layout: None,
            selection: Selection::default(),
            scroll_y: 0.0,
            scroll_x: 0.0,
            find: Find::default(),
            field_tip: None,
            transpose: false,
            toolbar: kernel::Memo::default(),
            collapsed: Vec::new(),
            asked_menu: None,
            marks: Vec::new(),
            commands: None,
            geometry: Geometry::default(),
            hits: Vec::new(),
            hover: None,
            hover_header: None,
            drag: None,
            drop_at: None,
            requested: None,
            end: None,
            new_rows: Vec::new(),
            measure: true,
            keyed: Vec::new(),
            fit_pending: None,
            action: None,
            menu_target: None,
            press_clicks: 1,
            press_shift: false,
            vbar: EdgeScrollbar::default(),
            hbar: None,
            hbar_metrics: ScrollMetrics::default(),
            editor: None,
            big: None,
            whole_wanted: None,
            notice: None,
            aggregates: None,
            loading_since: None,
            layout_version: 0,
            page_chosen: false,
            project: None,
            extract_open: false,
            extract_rows: Vec::new(),
            extract_scroll: 0.0,
            extract_area: None,
            extract_label: None,
        }
    }

    // ─── Data extractors ───

    /// The project it's shown in: ⌘C, "Copy As" and the export use its data extractor.
    /// The value editors it offers beyond the built-in ones (the load's, its view says).
    pub fn set_value_editors(&mut self, editors: super::value_editor::ValueEditors) {
        self.value_editors = editors;
    }

    pub fn set_project(&mut self, project: Option<kernel::ProjectId>) {
        if self.project != project {
            self.project = project;
            self.extract_label = None;
        }
    }

    pub fn project(&self) -> Option<kernel::ProjectId> {
        self.project
    }

    pub fn source(&self) -> &S {
        &self.source
    }

    pub fn source_mut(&mut self) -> &mut S {
        &mut self.source
    }

    pub fn paging(&self) -> Paging {
        self.paging
    }

    pub fn query(&self) -> &GridQuery {
        &self.query
    }

    pub fn selection(&self) -> &Selection {
        &self.selection
    }

    pub fn transposed(&self) -> bool {
        self.transpose
    }

    /// The commands the view runs the toolbar's actions by: their keys are shown in the
    /// tooltips and the "…" menu.
    pub fn set_commands(&mut self, commands: ToolCommands) {
        self.commands = Some(commands);
    }

    /// An order from outside (a header's menu).
    pub fn set_sort(&mut self, keys: Vec<SortKey>) {
        self.query.sort = keys;
        self.order_input.set_text(&order_text(&self.query.sort));
        self.order_error = None;
        self.query_changed();
    }

    /// A filter from outside.
    pub fn set_filter(&mut self, filter: Option<GridFilter>) {
        self.where_input.set_text(&filter.as_ref().map(where_text).unwrap_or_default());
        self.query.filter = filter;
        self.where_error = None;
        self.query_changed();
    }

    /// The source's columns shown, in their order (what an export writes).
    pub fn shown_columns(&self) -> Vec<usize> {
        self.layout.visible()
    }

    /// What the grid asks of its view (picked up after a key, a command).
    pub fn take_action(&mut self) -> Option<GridAction> {
        self.action.take()
    }

    // ─── Keys and text ───

    pub(super) fn set_action(&mut self, action: GridAction) {
        self.action = Some(action);
    }

    /// The cursor's cell scrolled into view.
    pub(super) fn reveal(&mut self) {
        self.reveal_cursor();
    }

    /// The cursor's cell scrolled into view.
    fn reveal_cursor(&mut self) {
        let Some(cursor) = self.selection.cursor() else { return };
        let g = self.geometry;
        if g.row_h <= 0.0 {
            return;
        }
        let i = cursor.row as f32;
        let top = i * g.row_h;
        let view = g.body.size.height - g.row_h;
        if top < self.scroll_y {
            self.scroll_y = top;
        } else if top + g.row_h > self.scroll_y + view.max(g.row_h) {
            self.scroll_y = top + g.row_h - view.max(g.row_h);
        }
        let edges = self.layout.edges();
        if let (Some(&left), Some(&right)) = (edges.get(cursor.col), edges.get(cursor.col + 1)) {
            let (left, right) = (left * g.scale, right * g.scale);
            let room = g.body.size.width - g.gutter;
            if left < self.scroll_x {
                self.scroll_x = left;
            } else if right > self.scroll_x + room {
                self.scroll_x = (right - room).max(0.0);
            }
        }
    }

    /// ⌘A: the text being edited (a cell, a field) all selected, else every cell of the
    /// page. `false`: no rows.
    pub fn select_all(&mut self) -> bool {
        // The text being edited first: never the cells under it.
        if let Some(big) = &mut self.big {
            big.area.select_all();
            return true;
        }
        if let Some(editor) = &mut self.editor {
            editor.input.select_all();
            return true;
        }
        if let Some(field) = self.field {
            self.input_mut(field).select_all();
            return true;
        }
        let Some((first, last)) = self.rows_span() else { return false };
        self.selection.all(first, last, self.layout.visible().len());
        self.aggregates = None;
        true
    }

    // ─── Find ───

    // ─── Transposed ───

    fn toggle_transpose(&mut self) -> bool {
        self.transpose = !self.transpose;
        if self.transpose && self.selection.cursor().is_none() && self.page_rows() > 0 {
            self.selection.set(CellPos::new(0, 0));
        }
        self.scroll_y = 0.0;
        true
    }

    /// The place of the row shown transposed (the cursor's, else the first).
    pub(super) fn record_row(&self) -> Option<u64> {
        let rows = self.shown_rows();
        (rows > 0).then(|| self.selection.cursor().map_or(0, |c| c.row).min(rows - 1))
    }

    // ─── Copy, figures ───

    // ─── The mouse ───

    // ─── Menus and commands ───
}

/// The rows of a menu of extractors, a group after the other (separated): `command:<id>`
/// each; `ask` labels them as asking for a file (`CSV…`); `workbook` adds Excel's last.
fn extractor_entries(
    project: Option<kernel::ProjectId>,
    command: &str,
    (ask, workbook): (bool, bool),
) -> Vec<ViewMenuEntry> {
    let mut entries = Vec::new();
    let mut last = None;
    for format in super::export::ExportFormat::offered(project, !workbook) {
        let group = match &format {
            super::export::ExportFormat::Text(e) => Some(e.group()),
            super::export::ExportFormat::Xlsx => None,
        };
        if !entries.is_empty() && last != group {
            entries.push(ViewMenuEntry::Separator);
        }
        last = group;
        let label = if ask { format!("{}…", format.name()) } else { format.name() };
        entries.push(ViewMenuEntry::item(format!("{MENU_PREFIX}{command}:{}", format.id()), label));
    }
    entries
}

/// "Export All Rows ›" (to a file, a format each: every data extractor, and an Excel
/// workbook) and "Copy All Rows as ›" (the clipboard, for a small result: the extractors).
pub fn export_menu(project: Option<kernel::ProjectId>) -> Vec<ViewMenuEntry> {
    vec![
        ViewMenuEntry::Submenu {
            label: i18n::t("grid.export"),
            icon: Some("download"),
            entries: extractor_entries(project, "export", (true, true)),
        },
        ViewMenuEntry::Submenu {
            label: i18n::t("grid.export_copy"),
            icon: Some("copy"),
            entries: extractor_entries(project, "export-copy", (false, false)),
        },
    ]
}

/// A value as a filter's menu row names it (`None`: one that can't be filtered on: bytes).
fn filter_value_label(value: &super::source::CellValue) -> Option<String> {
    use super::source::CellValue;
    let text = match value {
        CellValue::Null => return None,
        CellValue::Bytes(_) => return None,
        CellValue::Text(t) | CellValue::Json(t) | CellValue::Other(t) => format!("'{t}'"),
        other => other.as_ref().display(),
    };
    let short: String = text.chars().take(40).collect();
    Some(if short.len() < text.len() { format!("{short}…") } else { short })
}

/// A scrollbar for the columns (along the rows' bottom).
pub(super) fn horizontal_bar(palette: &Palette) -> Scrollbar {
    Scrollbar::new(ScrollbarStyle::from_palette(palette), Orientation::Horizontal)
}

/// A data grid as a form's control: a press on a cell, a header, a column's edge or a tool
/// (⇧ / ⌘ extend the choice), held while a selection, a column or its scrollbars are dragged;
/// with the focus its keys, its cell's editing and its commands. What a press decided is
/// taken from it by its view ([`DataGrid::take_action`]).
impl<S: GridSource> crate::control::Control for DataGrid<S> {
    fn area(&self) -> Option<Rect> {
        Some(self.geometry.bounds).filter(|b| b.size.width > 0.0)
    }

    fn press_with(
        &mut self,
        p: Point,
        clicks: u32,
        mods: crate::PressMods,
    ) -> crate::control::Press {
        DataGrid::press(self, p, clicks, mods);
        crate::control::Press::Held
    }

    fn drag(&mut self, p: Point) -> bool {
        DataGrid::drag(self, p)
    }

    fn release(&mut self) -> bool {
        DataGrid::release(self)
    }

    fn hover(&mut self, p: Option<Point>) -> bool {
        DataGrid::hover(self, p.unwrap_or(crate::control::NOWHERE))
    }

    fn cursor(&self, p: Point) -> Option<crate::ViewerCursor> {
        self.cursor_at(p)
    }

    fn scroll(&mut self, dx: f32, dy: f32) -> bool {
        DataGrid::scroll(self, dx, dy)
    }

    fn focusable(&self) -> bool {
        true
    }

    /// Tab moves between its cells.
    fn keeps_tab(&self) -> bool {
        true
    }

    fn key(&mut self, key: crate::ViewerKey, reach: crate::KeyReach) -> bool {
        self.edit_key(key, reach)
    }

    fn text(&mut self, typed: &str) -> bool {
        self.text_input(typed)
    }

    /// A character over the selected cell with no field open: its editor starts with it.
    fn char_key(&mut self, key: char) -> bool {
        self.type_char(key)
    }

    fn selected_text(&self) -> Option<String> {
        DataGrid::selected_text(self)
    }

    /// Its commands, and ⌘A: all its cells chosen.
    fn command(&mut self, id: &str) -> bool {
        match id {
            "select_all" => self.select_all(),
            _ => DataGrid::command(self, id),
        }
    }

    fn tooltip(&self, p: Point) -> Option<crate::tooltip::Tip> {
        self.tooltip_at(p)
    }

    fn menu(&mut self, p: Point) -> Option<Vec<crate::ViewMenuEntry>> {
        self.context_menu(p)
    }
}
