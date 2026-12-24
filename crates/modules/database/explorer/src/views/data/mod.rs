//! The data view: a file a driver opens by itself, shown as data — a SQLite database
//! instead of its bytes (the tables listed on the left, the chosen one's rows or structure
//! on the right), a CSV file beside its text (one table: the file). Its rows are read
//! through the file's own source (one per file and project, shared by the views showing
//! it, closed with the last of them), in the background; the grid is
//! `ui_components::data_grid`'s, over a [`TableSource`].
//!
//! Nothing starts until it's first drawn (it needs the app's waker); everything goes with
//! the view (its grid, its blocks of rows, its use of the source). A file changed on disk
//! by another program is read again; our own commit isn't taken for one. While a CSV's
//! text has unsaved changes the grid shows what's on disk and says the text must be saved
//! first (the two would write over each other).

mod process_wide;
mod starting;
#[cfg(feature = "snapshot")]
pub use process_wide::SNAPSHOT_POINT;
mod paint;
mod structure;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use database::diagram::FileTable;
use database::{DataFiles, DbError, RepositoryEvent, TableInfo, TableKind};
use kernel::{EventBus, Point, ProjectId, Subscription};
use ui_components::control::{Absent, Control, Controls, Divider, Scrolled, Shown, Thumb};
use ui_components::data_grid::{DataGrid, ExportFormat, GridAction, GridSource, MENU_PREFIX, Tool};
use ui_components::{
    AppRequest, KeyReach, PressMods, Restored, Splitter, ViewMemory, ViewMenuEntry, Viewer,
    ViewerAction, ViewerCursor, ViewerKey, ViewerPaint,
};

use crate::application::table_data::{Listed, OpenedAsk, TableData, TableMessage};
use crate::grid_source::{Abilities, TableSource, message};
use crate::repository::SessionRepository;
use crate::runtime::Runtime;
use crate::sessions::Sessions;
use crate::worker::SessionWorker;
use reactive::Handoff;
use workbench_model::Notification;

mod export;
mod panes;
mod schema;
mod viewer;

/// The view's kind (its viewer's id: where its keys work).
pub const VIEW: &str = "data";

/// What the right side shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Data,
    Structure,
}

/// A part of the view's own chrome (the grid has its own).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Hit {
    Table(usize),
    Tab(Tab),
    /// The export's Cancel.
    ExportCancel,
    /// A structure section's button adding one.
    Add(structure::Part),
    /// A row of a structure section.
    Row(structure::Part, usize),
    /// "Jump to Query Console…" (a configured source writing SQL).
    Console,
    /// A pane offered over the table's rows (by its place among the offered).
    Pane(usize),
}

/// The file's size and time when last seen: a change reported by the disk that leaves
/// them as our commit did isn't another program's.
/// What the "Database" window asks a view to open: configured source `source` of project
/// `project` (its name the tab's title), table `table` shown if given.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenSource {
    pub project: ProjectId,
    pub source: database::DataSourceId,
    pub name: String,
    pub table: Option<database::TableRef>,
    /// Its structure shown (not its rows).
    pub structure: bool,
    /// The column pointed at in its structure (a console's "Go to Definition" on it).
    pub column: Option<String>,
    /// Its rows filtered by this condition (a console's "Go to Referenced Row").
    pub filter: Option<String>,
}

impl OpenSource {
    /// As a table's opening, for what isn't a view of the explorer (a diagram, a console).
    pub fn into_opening(self) -> database::diagram::Opening {
        let title = self.name.clone();
        database::diagram::Opening::View(database::diagram::TableView {
            title,
            extension: crate::provider::SOURCE_EXTENSION,
            data: std::sync::Arc::new(self),
        })
    }
}

/// A file's view shows `table`'s rows, filtered by `filter` if any.
pub fn rows_of(table: database::TableRef, filter: Option<String>) -> FileTable {
    FileTable { table, structure: false, column: None, filter }
}

/// The key of the tables list's width in the project's sizes
/// ([`workbench_model::LayoutSizes`]), and its bounds (logical pixels).
pub const LIST_SIZE: &str = "database.tables-list";
const LIST_MIN: f32 = 160.0;
const LIST_MAX: f32 = 520.0;

/// The view (see the module's doc).
pub struct DataView {
    path: PathBuf,
    files: DataFiles,
    /// A configured source's view (from the "Database" window), not a file's: its id and
    /// name (the title).
    source: Option<(database::DataSourceId, String)>,
    /// The table-asking generation last looked at.
    project: Option<ProjectId>,
    /// The app's waker, as last given to a paint (the background's replies wake it).
    waker: kernel::WakeSlot,
    /// Its source and tables (its model): the source opened, its tables listed and
    /// counted, why it couldn't be, the file's stamp and size read in the background.
    pub(crate) data: reactive::Store<TableData>,
    /// The listings and structure changes last followed.
    listed_seen: reactive::Seen,
    restructured_seen: reactive::Seen,
    pub(crate) selected: Option<usize>,
    /// The table its last right-click menu was opened on (plan 108).
    pub(crate) menu_on: Option<usize>,
    pub(crate) grid: Option<DataGrid<TableSource>>,
    pub(crate) tab: Tab,
    /// The editor's text of the file has unsaved changes (a CSV).
    pub(crate) unsaved: bool,
    /// The list's width (logical pixels), its scroll, the structure's scroll.
    pub(crate) list_width: f32,
    pub(crate) list_scroll: f32,
    /// How far the tables' list scrolls (measured at the last paint).
    pub(crate) list_max: f32,
    pub(crate) structure_scroll: f32,
    /// The tables' and the structure's scrollbars, hidden at rest.
    pub(crate) list_bar: ui_components::EdgeScrollbar,
    pub(crate) structure_bar: ui_components::EdgeScrollbar,
    /// The column pointed at in the structure (a console's "Go to Definition").
    pub(crate) structure_focus: Option<String>,
    /// It's still to be brought into view.
    pub(crate) structure_reveal: bool,
    pub(crate) splitter: Splitter,
    /// Where the held splitter's line goes (turned into the list's width).
    split_at: Option<f32>,
    /// Its parts' state of use (see `with_controls`).
    controls: Controls,
    /// The project's dragged sizes: the list's width is kept there ([`LIST_SIZE`]).
    sizes: Option<workbench_model::LayoutSizes>,
    hits: Vec<(kernel::Rect, Hit)>,
    /// Tooltips of what isn't clicked (a name cut, a key's mark, a button drawn as its
    /// icon only), from the last paint.
    tips: Vec<(kernel::Rect, String)>,
    hover: Option<Hit>,
    /// The page size taken from the settings (their generation).
    page_generation: u64,
    /// The grid's layout version last kept.
    kept_version: u64,
    /// The panes offered over the shown table's rows.
    panes: Option<panes::TablePanes>,
    /// The load's panes it may offer (the app gives them as it makes the view).
    offered_panes: Vec<Arc<dyn ui_components::result_pane::ResultPaneProvider>>,
    /// The load's drivers (the app gives them as it makes the view): a file opened outside
    /// a project is opened with them.
    drivers: database::Drivers,
    /// The load's value editors, given to each table's grid (the app gives them as it
    /// makes the view).
    value_editors: ui_components::data_grid::ValueEditors,
    /// A pane's "Save As" is open (its path goes to the pane, not to an export).
    pane_saving: bool,
    action: Option<ViewerAction>,
    /// Changes shown in the preview, waiting for its answer.
    asked: Option<(database::ChangeSet, kernel::Slot<bool>)>,
    /// The structure's modal open, its outcome to come here.
    schema_answer: Option<crate::schema::Answer>,
    /// The filter a key's cell led to, set once its table's grid knows its columns.
    pending_where: Option<String>,
    /// What it told the user (how a submit or an export went, why something couldn't be),
    /// waiting for the app to show it as notifications.
    pub(crate) told: Vec<Notification>,
    /// The export running (its progress shown over the grid).
    pub(crate) export: Option<crate::export::Export>,
    /// Its rows when last drawn.
    export_seen: u64,
    /// The format of an export waiting for its file to be chosen.
    export_format: Option<ExportFormat>,
    pub(crate) list_area: kernel::Rect,
    pub(crate) structure_area: kernel::Rect,
    /// The last paint's scale.
    pub(crate) last_scale: f32,
    /// Its source's color (its tab's), as last worked out.
    color: crate::catalog::ColorCache,
    /// Whether its source has query consoles, for the catalog's generation (its header's
    /// button, worked out again only when the sources change).
    pub(crate) console_cache: Option<(u64, bool)>,
}

impl std::fmt::Debug for DataView {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DataView").field("path", &self.path).finish_non_exhaustive()
    }
}

impl DataView {
    pub fn new(path: PathBuf, files: DataFiles) -> Self {
        Self {
            path,
            files,
            source: None,
            // Looked at once first: the table may have been asked before the view was made.
            project: None,
            waker: kernel::WakeSlot::default(),
            data: reactive::Store::new(TableData::loading()),
            listed_seen: reactive::Seen::new(),
            restructured_seen: reactive::Seen::new(),
            selected: None,
            menu_on: None,
            grid: None,
            tab: Tab::Data,
            unsaved: false,
            list_width: 240.0,
            list_scroll: 0.0,
            list_max: 0.0,
            structure_scroll: 0.0,
            list_bar: ui_components::EdgeScrollbar::auto_hiding(),
            structure_bar: ui_components::EdgeScrollbar::auto_hiding(),
            structure_focus: None,
            structure_reveal: false,
            splitter: Splitter::new(Default::default(), ui_components::Orientation::Vertical),
            split_at: None,
            // A press beside the grid leaves it the keys.
            controls: Controls::sticky(),
            sizes: None,
            hits: Vec::new(),
            tips: Vec::new(),
            hover: None,
            page_generation: crate::settings::page_generation(),
            kept_version: 0,
            action: None,
            asked: None,
            schema_answer: None,
            panes: None,
            offered_panes: Vec::new(),
            drivers: database::Drivers::default(),
            value_editors: ui_components::data_grid::ValueEditors::default(),
            pane_saving: false,
            pending_where: None,
            told: Vec::new(),
            export: None,
            export_seen: 0,
            export_format: None,
            list_area: kernel::Rect::default(),
            structure_area: kernel::Rect::default(),
            last_scale: 1.0,
            color: crate::catalog::ColorCache::default(),
            console_cache: None,
        }
    }

    /// A view of a configured source (its id given by [`OpenSource`] before it's drawn).
    pub fn for_source() -> Self {
        // A configured source's view has no file of its own.
        Self::new(PathBuf::new(), DataFiles::none())
    }

    /// The configured source shown, if it's one (not a file).
    pub fn source_id(&self) -> Option<database::DataSourceId> {
        self.source.as_ref().map(|(id, _)| *id)
    }

    /// Its title: the file's name, or the source's.
    pub(crate) fn title(&self) -> String {
        match &self.source {
            Some((_, name)) => name.clone(),
            None => {
                self.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
            }
        }
    }

    /// `table` shown: now if it's listed, else once the tables are.
    pub fn show_table(&mut self, table: database::TableRef) {
        self.tab = Tab::Data;
        self.structure_focus = None;
        let model = self.data.model();
        match model.tables.get().iter().position(|t| t.table == table) {
            Some(i) if !*model.loading.get() => self.select(i),
            _ => {
                self.data.send(TableMessage::Reselect(table));
                self.data.drain();
            }
        }
    }

    /// A source's table asked for (a tab opened on it): started again when it's another
    /// source than the one shown.
    fn open_source(&mut self, asked: &OpenSource) {
        // Another source than the one shown (a tab of the same name): started again.
        if self.source_id().is_some_and(|id| id != asked.source) {
            self.keep_layout();
            self.data.send(TableMessage::Close);
            self.data.drain();
            self.grid = None;
            self.selected = None;
        }
        self.project = Some(asked.project);
        self.source = Some((asked.source, asked.name.clone()));
        if let Some(table) = &asked.table {
            self.show_table(table.clone());
        }
        if asked.structure {
            self.tab = Tab::Structure;
            self.point_at(asked.column.clone());
        }
        self.filter_to(asked.filter.clone());
    }

    /// A table asked for this file's view.
    fn show_asked(&mut self, asked: &FileTable) {
        self.show_table(asked.table.clone());
        if asked.structure {
            self.tab = Tab::Structure;
            self.point_at(asked.column.clone());
        }
        self.filter_to(asked.filter.clone());
    }

    /// Column `column` pointed at in the structure (lit, brought into view once drawn).
    pub fn point_at(&mut self, column: Option<String>) {
        self.structure_reveal = column.is_some();
        self.structure_focus = column;
    }

    /// The column pointed at in the structure.
    pub fn pointed_column(&self) -> Option<&str> {
        self.structure_focus.as_deref()
    }

    /// A text file (a CSV): one table, shown beside the text.
    pub fn is_text(&self) -> bool {
        self.files.text
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Its file (none for a configured source's view).
    fn file(&self) -> Option<&Path> {
        (self.source.is_none() && !self.path.as_os_str().is_empty()).then_some(self.path.as_path())
    }

    /// The table shown.
    pub fn table(&self) -> Option<&TableInfo> {
        self.selected.and_then(|i| self.data.model().tables.get().get(i))
    }

    /// Why it couldn't be opened or listed.
    pub(crate) fn error(&self) -> Option<&str> {
        self.data.model().error.get().as_deref()
    }

    /// Its tables are being listed.
    pub(crate) fn tables_loading(&self) -> bool {
        *self.data.model().loading.get()
    }

    /// Table `i` shown (its grid made, its layout as it was left).
    pub(crate) fn select(&mut self, i: usize) {
        if self.selected == Some(i) && self.grid.is_some() {
            return;
        }
        self.keep_layout();
        let Some(info) = self.data.model().tables.get().get(i).cloned() else { return };
        let Some(open) = self.data.model().opened() else { return };
        let (sessions, worker) = (Arc::clone(&open.sessions), open.worker.clone());
        let file_bytes = *self.data.model().file_bytes.get();
        self.selected = Some(i);
        self.structure_scroll = 0.0;
        let wake = self.wake();
        let repo = SessionRepository::new(
            (&worker, info.table.clone()),
            (wake, Some(sessions.events())),
            crate::cache::DEFAULT_LIMIT,
        );
        let capabilities = worker.source().capabilities;
        let abilities = Abilities {
            sorting: capabilities.sorting,
            edit_rows: capabilities.edit_rows,
            read_only: worker.source().read_only,
            view: info.kind == TableKind::View,
            bytes: file_bytes,
            cancel: capabilities.cancel,
        };
        let saved = match &self.source {
            Some((id, _)) => sessions.source_layout(*id, &info.table),
            None => sessions.layout(&self.path, &info.table),
        };
        let saved = saved.map(crate::layout::to_grid);
        // A page size chosen in this table's grid before, else the setting's.
        let page = saved.as_ref().and_then(|s| s.page).unwrap_or_else(crate::settings::page_size);
        let source =
            TableSource::new(Box::new(repo), (info.table.clone(), abilities), (page, info.rows))
                .with_dialect(worker.source().dialect.clone());
        let mut grid = DataGrid::new(source, page);
        grid.set_value_editors(self.value_editors.clone());
        grid.set_commands(tool_command);
        grid.set_project(self.project);
        if let Some(layout) = saved {
            grid.restore_layout(layout);
        }
        self.kept_version = grid.layout_version();
        self.grid = Some(grid);
        self.make_panes();
    }

    /// The shown table's layout kept (it comes back when the table is shown again, also
    /// after the project is opened again).
    fn keep_layout(&mut self) {
        // Kept under the table the grid shows (the list may have been read again since).
        if let (Some(grid), Some(open)) = (&self.grid, self.data.model().opened()) {
            let layout = crate::layout::from_grid(&grid.saved_layout());
            let table = grid.source().table();
            match &self.source {
                Some((id, _)) => open.sessions.keep_source_layout(*id, table, layout),
                None => open.sessions.keep_layout(&self.path, table, layout),
            }
            self.kept_version = grid.layout_version();
        }
    }

    /// The layout kept again if it changed (a column resized, moved, hidden; another
    /// order, filter, page size).
    fn follow_layout(&mut self) {
        if self.grid.as_ref().is_some_and(|g| g.layout_version() != self.kept_version) {
            self.keep_layout();
        }
    }

    /// The worker's replies (the tables, their counts), and what the model says came: the
    /// tables listed (one shown), the structure changed (the grid made again).
    fn take_replies(&mut self) -> bool {
        self.data.send(TableMessage::Take);
        self.follow_data()
    }

    /// What the model says came, followed: the structure changed (the grid made again), the
    /// tables listed (one shown). `true` if anything changed.
    fn follow_data(&mut self) -> bool {
        let changed = self.data.drain().changed;
        if self.restructured_seen.changed(self.data.model().restructured.stamp()) {
            self.grid = None;
        }
        if self.listed_seen.changed(self.data.model().listed.stamp()) {
            let listed = self.data.model().listed.get().as_ref().and_then(Handoff::take);
            if let Some(listed) = listed {
                self.take_tables(listed);
            }
        }
        changed
    }

    /// The tables listed: the one asked for (created, renamed) shown, else the one shown
    /// stays shown (a refresh), else the first.
    fn take_tables(&mut self, listed: Listed) {
        let current = self.selected.and_then(|i| listed.before.get(i)).map(|t| t.table.clone());
        let shown = listed.reselect.or(current);
        let tables = self.data.model().tables.get();
        let at = shown.and_then(|t| tables.iter().position(|i| i.table == t)).unwrap_or(0);
        if let Some(info) = tables.get(at) {
            let same = self.grid.as_ref().is_some_and(|g| g.source().table() == &info.table);
            if self.selected != Some(at) || !same {
                self.keep_layout();
                self.grid = None;
            }
            self.select(at);
        } else {
            self.selected = None;
            self.grid = None;
        }
    }

    /// Our own write noted (a commit, an export, a schema change): the file as it left it.
    pub(crate) fn note_own(&mut self) {
        self.data.send(TableMessage::NoteOwn);
        self.data.drain();
    }

    /// The shown table's exact rows, once its grid counted them (no filter): the list's
    /// too.
    fn follow_grid_total(&mut self) -> bool {
        let (Some(i), Some(grid)) = (self.selected, &self.grid) else { return false };
        let source = grid.source();
        if self.data.model().tables.get().get(i).is_none_or(|t| t.table != *source.table())
            || source.query().1.is_some()
        {
            return false;
        }
        let Some(n) = source.total().known() else { return false };
        self.data.send(TableMessage::Exact(i, n));
        self.data.drain().changed
    }

    /// The tables listed again and the grid read again.
    pub fn reload(&mut self) {
        self.data.send(TableMessage::Reload);
        self.data.drain();
        if let Some(grid) = &mut self.grid {
            grid.refresh();
        }
    }

    /// What the grid's source said happened (a commit: the file as it left it noted).
    fn take_source_events(&mut self) {
        let Some(grid) = &mut self.grid else { return };
        for event in grid.source_mut().take_events() {
            if let RepositoryEvent::Applied(Ok(_)) = event {
                self.note_own();
            }
        }
    }

    /// The settings' page size, when it changed.
    fn follow_settings(&mut self) -> bool {
        let generation = crate::settings::page_generation();
        if generation == self.page_generation {
            return false;
        }
        self.page_generation = generation;
        let page = crate::settings::page_size();
        if let Some(grid) = &mut self.grid {
            grid.source_mut().set_page_size(page);
            grid.set_page_size(page);
        }
        true
    }

    fn take_grid_action(&mut self) {
        match self.grid.as_mut().and_then(DataGrid::take_action) {
            Some(GridAction::Copy(text)) => {
                self.action = Some(ViewerAction::Request(AppRequest::CopyText(text)));
            }
            Some(GridAction::Paste) => {
                self.action = Some(ViewerAction::Request(AppRequest::Paste));
            }
            Some(GridAction::Submit) => self.ask_submit(),
            Some(GridAction::Export { format, clipboard }) => {
                let Some(format) = ExportFormat::find(self.project, &format) else { return };
                if clipboard {
                    self.start_export(format, crate::export::Target::Clipboard);
                } else {
                    self.ask_export(format);
                }
            }
            Some(GridAction::Command(command)) => {
                self.action = Some(ViewerAction::RunCommand(command));
            }
            None => {}
        }
    }

    fn hit(&self, p: Point) -> Option<Hit> {
        self.hits.iter().rev().find(|(r, _)| r.contains(p)).map(|(_, h)| *h)
    }

    /// Tells the user `notification` (the app shows it as a toast).
    fn notify(&mut self, notification: Notification) {
        self.told.push(notification);
    }
}

/// The command behind a grid toolbar's action (its keys shown in its tooltip and the "…"
/// menu): the module's own (crate::ACTIONS), and the app's Find, which a grid answers.
pub(crate) fn tool_command(tool: Tool) -> Option<&'static str> {
    Some(match tool {
        Tool::Refresh => "database.refresh",
        Tool::Transpose => "database.transpose",
        Tool::Submit => "database.submit",
        Tool::Add => "database.add_row",
        Tool::Delete => "database.delete_rows",
        Tool::Revert => "database.revert",
        // The app's Find (⌘F), sent to the view with the keys as `find`.
        Tool::Find => "find.open",
        _ => return None,
    })
}

/// The CSV driver's sample option's name (the explorer never names the driver's crate).
fn db_option_sample() -> &'static str {
    "sample_rows"
}

/// A new row's key as the engine gave it back (`id = 41`, `rowid 41`).
fn key_text(key: &database::RowKey) -> String {
    match key {
        database::RowKey::Primary(columns) => columns
            .iter()
            .map(|(c, v)| format!("{c} = {}", v.display()))
            .collect::<Vec<_>>()
            .join(", "),
        database::RowKey::RowId(id) => format!("rowid {id}"),
        database::RowKey::Line { line, .. } => i18n::tr!("database.summary_line", line = line + 1),
    }
}

/// What the disk says of file `path` (written, or its SQLite journal): told to the model's
/// `inbox`, the view woken.
fn watch_file(
    (sessions, path): (&Sessions, &Path),
    (inbox, wake): (reactive::Inbox<TableMessage>, &Arc<dyn Fn() + Send + Sync>),
) -> Subscription {
    let (wake, path) = (Arc::clone(wake), path.to_path_buf());
    sessions.events().subscribe(move |e: &workspace::events::FilesWritten| {
        if e.paths.iter().any(|p| touches(p, &path)) {
            let _ = inbox.send(TableMessage::DiskChanged);
            wake();
        }
    })
}

/// A path the disk reported is the file, or its SQLite journal beside it.
fn touches(reported: &Path, file: &Path) -> bool {
    if reported == file {
        return true;
    }
    let (Some(name), Some(file_name)) = (reported.file_name(), file.file_name()) else {
        return false;
    };
    let (name, file_name) = (name.to_string_lossy(), file_name.to_string_lossy());
    reported.parent() == file.parent()
        && ["-wal", "-journal"].iter().any(|s| name == format!("{file_name}{s}"))
}

impl Drop for DataView {
    fn drop(&mut self) {
        self.keep_layout();
    }
}

impl DataView {
    /// The scale of the last paint.
    fn scale(&self) -> f32 {
        self.last_scale
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/views/data.rs"]
mod tests;
