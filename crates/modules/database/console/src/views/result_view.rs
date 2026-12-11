//! A result's tab in the Services window: the grid (`ui_components::data_grid`) over a
//! [`ResultSource`] — its pages, sorting, filter, find, transposing, copying and, for a
//! result of one table's rows, editing the grid's own (submitted through [`crate::edit`]; its
//! menu adds "Open Table" and, on a key's cell, "Go to Referenced Row") — under a thin bar of
//! its own: Commit and Rollback while the console's
//! transaction is open, how long the statement took (execution and fetching apart in its
//! tooltip), what to know of its rows (sorted by the engine, more left that a write won't
//! bring, rows let go for memory, big cells cut) and the export (every row, through the
//! project's data extractor or the one asked, or an Excel workbook:
//! [`ui_components::data_grid::export`]).
//!
//! An export of rows that are all here is written from them in the background (in the order
//! shown); one of a pure query whose rest isn't here runs it again, the rows written as they
//! come (the runner's); a write's result exports only what it brought, as said.

mod export;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use ui_components::Pointing;
use ui_components::TextEditing as _;

use kernel::{Point, Rect};
use render_api::Quad;
use text_layout::Font;
use ui_components::control::{Control, Controls};
use ui_components::data_grid::export::{
    CLIPBOARD_ROWS, ExportFormat, ExportOutcome, ExportSink, ExportWriter, Target,
};
use ui_components::data_grid::{
    DataGrid, GridAction, GridColumn, GridPaint, GridSource, MENU_PREFIX,
};
use ui_components::ds::{self, ButtonKind, ButtonSpec, Ctx, Tone, button_size};
use ui_components::{
    AppRequest, KeyReach, PressMods, Tip, ViewMemory, ViewMenuEntry, Viewer, ViewerAction,
    ViewerCursor, ViewerKey, ViewerPaint,
};
use ui_kit::{draw_icon, draw_text};
use workbench_model::Notification;

use crate::application::result_export::{ExportMessage, ResultExport};
use crate::results::cell_ref;
use crate::runner::{ExportRequest, Runner, millis};
use crate::runtime::Runtime;
use crate::views::result_source::{ResultSource, rows_in_order};

/// The bar's height over the grid (logical pixels).
pub const BAR_H: f32 = 30.0;

/// The grid's place in the view's parts.
const GRID: usize = 0;

/// A part of the bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Hit {
    Commit,
    Rollback,
    Export,
    /// The run's time (its tooltip says execution and fetching).
    Time,
    /// What to know of the rows (its tooltip says it all).
    Note,
    /// A pane offered over the rows (by its place among the offered).
    Pane(usize),
}

/// A result's tab (see the module's doc).
pub struct ResultView {
    grid: DataGrid<ResultSource>,
    runner: Runner,
    runtime: Runtime,
    /// The console's file's folder (where an export is first offered).
    folder: Option<PathBuf>,
    hits: Vec<(Rect, Hit)>,
    hover: Option<Hit>,
    action: Option<ViewerAction>,
    told: Vec<Notification>,
    /// The export going and how the last ended (its model), the end taken once.
    export: reactive::Store<ResultExport>,
    export_seen: reactive::Seen,
    export_format: Option<ExportFormat>,
    /// The runner's generation last drawn (Commit / Rollback shown or not).
    seen: u64,
    /// What its source allows was read once (again with each change of the runner).
    rights_read: bool,
    /// Its parts' state of use (see [`Self::with_controls`]).
    controls: Controls,
    /// The panes offered over its rows, made once its result is known.
    panes: Option<crate::views::result_panes::Panes>,
    /// The load's panes it may offer (the app gives them as it makes the view).
    offered_panes: Vec<Arc<dyn ui_components::result_pane::ResultPaneProvider>>,
    /// A pane's "Save As" is open (its path goes to the pane, not to an export).
    pane_saving: bool,
    /// The room under its bar, drawn last.
    body: Rect,
}

impl std::fmt::Debug for ResultView {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ResultView").field("result", &self.grid.source().id()).finish()
    }
}

impl ResultView {
    /// Result `source`'s tab, `page` rows a page; an export first offered in `folder`.
    pub fn new(source: ResultSource, page: Option<u32>, folder: Option<PathBuf>) -> Self {
        let runner = source.runner().clone();
        let runtime = runner_runtime(&runner);
        let mut grid = DataGrid::new(source, page);
        grid.set_project(runner.project());
        let export = reactive::Store::run_by(ResultExport::default(), Arc::new(runtime.clone()));
        Self {
            grid,
            runner,
            runtime,
            export,
            folder,
            hits: Vec::new(),
            hover: None,
            action: None,
            told: Vec::new(),
            export_seen: reactive::Seen::new(),
            export_format: None,
            seen: 0,
            rights_read: false,
            // A press on the bar leaves the keys with the grid.
            controls: Controls::sticky(),
            panes: None,
            offered_panes: Vec::new(),
            pane_saving: false,
            body: Rect::default(),
        }
        .with_grid_focused()
    }

    /// The grid has the keys, the text and the wheel without a press (the tab is the grid):
    /// it's focused from the start, and a press elsewhere keeps it so.
    fn with_grid_focused(mut self) -> Self {
        self.with_controls(|c, parts| c.focus(parts, Some(GRID)));
        self
    }

    /// Its part at `i`, read-only (the copy's selection asked from `&self`).
    fn part(&self, i: usize) -> Option<&dyn Control> {
        (i == GRID).then_some(&self.grid as &dyn Control)
    }

    /// Its parts (the grid, under the bar), with their state of use.
    fn with_controls<R>(
        &mut self,
        f: impl FnOnce(&mut Controls, &mut [&mut dyn Control]) -> R,
    ) -> R {
        let mut parts: [&mut dyn Control; 1] = [&mut self.grid];
        f(&mut self.controls, &mut parts)
    }

    pub fn grid(&self) -> &DataGrid<ResultSource> {
        &self.grid
    }

    pub fn grid_mut(&mut self) -> &mut DataGrid<ResultSource> {
        &mut self.grid
    }

    /// Whether an export runs.
    pub fn exporting(&self) -> bool {
        self.export.model().going.is_some()
    }

    fn hit(&self, p: Point) -> Option<Hit> {
        self.hits.iter().rev().find(|(r, _)| r.contains(p)).map(|(_, h)| *h)
    }

    fn take_grid_action(&mut self) {
        match self.grid.take_action() {
            Some(GridAction::Copy(text)) => {
                self.action = Some(ViewerAction::Request(AppRequest::CopyText(text)));
            }
            Some(GridAction::Paste) => {
                self.action = Some(ViewerAction::Request(AppRequest::Paste));
            }
            Some(GridAction::Export { format, clipboard }) => {
                let Some(format) = ExportFormat::find(self.grid.project(), &format) else {
                    return;
                };
                if clipboard {
                    self.start_export(format, Target::Clipboard);
                } else {
                    self.ask_export(format);
                }
            }
            Some(GridAction::Command(command)) => {
                self.action = Some(ViewerAction::RunCommand(command));
            }
            Some(GridAction::Submit) => self.ask_submit(),
            None => {}
        }
    }

    /// The snapshots' edits of the sample's customers: a name changed, a row added, the
    /// third marked for deletion, a cell chosen.
    #[cfg(feature = "snapshot")]
    fn snapshot_edit(&mut self) -> bool {
        use ui_components::data_grid::CellValue;
        let source = self.grid.source_mut();
        if source.editable().is_none() {
            return false;
        }
        let _ = source.set(0, 1, CellValue::Text("Ana-Maria Ionescu".into()));
        let _ = source.set(1, 3, CellValue::Text("MD".into()));
        if let Some(new) = source.insert(None) {
            let _ = source.set(new, 1, CellValue::Text("Dan Rusu".into()));
            let _ = source.set(new, 2, CellValue::Text("dan@example.com".into()));
            let _ = source.set(new, 3, CellValue::Text("RO".into()));
        }
        source.delete(&[2]);
        self.grid.command("select:0,1")
    }

    /// The pending changes shown first and, confirmed, submitted ([`crate::edit`]).
    fn ask_submit(&mut self) {
        let source = self.grid.source();
        let (Some(set), Some(editable)) = (source.change_set(), source.editable().cloned()) else {
            return;
        };
        let asked = crate::edit::SubmitAsk {
            runner: self.runner.clone(),
            result: source.id(),
            set,
            editable,
        };
        self.action = Some(ViewerAction::WithHost(ui_components::WithHost::once(move |host| {
            crate::edit::submit(host, asked);
        })));
    }

    /// How a submit ended, told (refused: every change kept).
    fn take_submitted(&mut self) -> bool {
        let Some(outcome) = self.grid.source_mut().take_submitted() else { return false };
        let told = match outcome {
            Ok(applied) => {
                let key = if self.runner.in_transaction() {
                    "console.edits_pending"
                } else {
                    "console.edits_committed"
                };
                Notification::success(i18n::tr!(key, count = applied.affected))
            }
            Err(database::DbError::Conflict(why)) => {
                Notification::error(i18n::tr!("database.conflict", why = why.as_str()))
            }
            Err(e) => Notification::error(i18n::tr!(
                "database.submit_failed",
                why = crate::runner::message(&e)
            )),
        };
        self.told.push(told);
        true
    }

    /// What the result's source allows now (read-only, its driver editing rows).
    fn follow_rights(&mut self) {
        let brief = self
            .runner
            .project()
            .and_then(crate::consoles::consoles)
            .and_then(|c| c.access())
            .and_then(|a| a.source(self.runner.source()));
        if let Some(brief) = brief {
            self.grid.source_mut().set_rights(crate::views::result_source::Rights {
                read_only: brief.read_only,
                edit_rows: brief.capabilities.edit_rows,
            });
        }
    }

    /// The result's table opened (its data), in the Database window's view.
    fn open_table(&mut self, filter: Option<String>) -> bool {
        let source = self.grid.source();
        let Some(table) = source.editable().map(|e| e.table.clone()) else { return false };
        self.open_rows(table, filter)
    }

    /// `table` of the console's source opened (`filter`: its rows filtered).
    fn open_rows(&mut self, table: database::TableRef, filter: Option<String>) -> bool {
        let Some(access) =
            self.runner.project().and_then(crate::consoles::consoles).and_then(|c| c.access())
        else {
            return false;
        };
        let id = self.runner.place_source(access.as_ref());
        let opening = match &filter {
            Some(filter) => access.open_rows(id, &table, filter),
            None => access.open_table(id, &table),
        };
        self.action = match opening {
            Some(database::diagram::Opening::File(path, asked)) => {
                Some(ViewerAction::WithHost(ui_components::WithHost::once(move |host| {
                    host.open_file_with(&path, &asked);
                })))
            }
            Some(database::diagram::Opening::View(v)) => Some(ViewerAction::OpenView(
                ui_components::OpenView::shared(v.title, v.extension, v.data),
            )),
            None => return false,
        };
        true
    }

    /// The row the cell at the grid's cursor points to by a foreign key: its table shown,
    /// filtered to it.
    fn go_to_reference(&mut self) -> bool {
        let Some((table, column, filter)) = self.reference() else { return false };
        let _ = column;
        self.open_rows(table, Some(filter))
    }

    /// The table, the column and the condition of the row the cell at the grid's cursor
    /// points to by a foreign key of the result's table (`None`: not a key's cell).
    pub fn reference(&self) -> Option<(database::TableRef, String, String)> {
        let cell = self.grid.selection().cursor()?;
        let column = self.grid.source_column(cell.col)?;
        let row = self.grid.row_of(cell.row);
        let (table, target, value) = self.grid.source().reference(row, column)?;
        let literal = match value {
            database::Value::Int(i) => i.to_string(),
            database::Value::Float(f) => f.to_string(),
            database::Value::Bool(b) => i64::from(b).to_string(),
            database::Value::Text(t) | database::Value::Other(t) => {
                format!("'{}'", t.replace('\'', "''"))
            }
            _ => return None,
        };
        let simple = target.chars().next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
            && target.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
        let name =
            if simple { target.clone() } else { format!("\"{}\"", target.replace('"', "\"\"")) };
        Some((table, target, format!("{name} = {literal}")))
    }
}

/// The room under which the rows' note isn't shown at all (logical pixels): less would
/// leave only its icon and an ellipsis.
const NOTE_MIN_ROOM: f32 = 60.0;

/// The runner's pool (an export of rows here is written there too).
fn runner_runtime(runner: &Runner) -> Runtime {
    runner.runtime()
}

/// What an export of rows here writes with: the format, the source's SQL, the columns its
/// SQL skips.
#[derive(Debug)]
pub struct Writing<'a> {
    pub format: &'a ExportFormat,
    pub sql: Option<Arc<dyn extractors::SqlStyle>>,
    pub options: extractors::Options,
}

/// The rows of `view` (in `order`, if given), the `columns` asked, written as `writing` says
/// to `target`: never more than a block of text at a time in memory.
pub fn write_rows(
    (view, order, columns): (&crate::runner::ResultView, Option<&[u32]>, &[GridColumn]),
    (table, writing, target): (&str, &Writing<'_>, &Target),
    (cancel, rows): (&database::Cancel, &std::sync::atomic::AtomicU64),
) -> ExportOutcome {
    let mut sink = match ExportSink::open(target) {
        Ok(sink) => sink,
        Err(e) => return ExportOutcome::Failed(e.to_string()),
    };
    let mut stream =
        ExportWriter::new((writing.format, writing.sql.clone(), writing.options), (table, columns));
    let at: Vec<Option<usize>> =
        columns.iter().map(|w| view.columns.iter().position(|c| c.name == w.name)).collect();
    let write = |sink: &mut ExportSink, bytes: Result<Vec<u8>, String>| {
        bytes.and_then(|b| sink.write_bytes(&b).map_err(|e| e.to_string()))
    };
    if let Err(why) = write(&mut sink, stream.begin()) {
        sink.discard();
        return ExportOutcome::Failed(why);
    }
    let mut block = Vec::with_capacity(1000);
    let flush = |sink: &mut ExportSink, stream: &mut ExportWriter, block: &mut Vec<Vec<_>>| {
        if block.is_empty() {
            return Ok(());
        }
        let bytes = stream.rows(block);
        rows.fetch_add(block.len() as u64, Ordering::Relaxed);
        block.clear();
        bytes.and_then(|b| sink.write_bytes(&b).map_err(|e| e.to_string()))
    };
    for row in rows_in_order(view, order) {
        if cancel.is_cancelled() {
            sink.discard();
            return ExportOutcome::Cancelled;
        }
        block.push(
            at.iter()
                .map(|i| {
                    i.and_then(|i| row.get(i))
                        .map_or(ui_components::data_grid::CellRef::Null, cell_ref)
                })
                .collect(),
        );
        if block.len() >= 1000
            && let Err(why) = flush(&mut sink, &mut stream, &mut block)
        {
            sink.discard();
            return ExportOutcome::Failed(why);
        }
    }
    if let Err(why) = flush(&mut sink, &mut stream, &mut block) {
        sink.discard();
        return ExportOutcome::Failed(why);
    }
    let written = stream.written();
    let text = stream.is_text();
    match stream.finish() {
        Ok(finish) => sink.complete(&finish, written, text),
        Err(why) => {
            sink.discard();
            ExportOutcome::Failed(why)
        }
    }
}

impl Viewer for ResultView {
    fn text_editing(&self) -> Option<&dyn ui_components::TextEditing> {
        Some(self)
    }

    fn set_data(&mut self, data: &dyn std::any::Any) {
        if let Some(workbench_model::LoadedData(loaded)) = data.downcast_ref() {
            self.offered_panes = ui_components::result_pane::by_id(loaded.all());
            self.grid.set_value_editors(ui_components::data_grid::ValueEditors::of(loaded));
        }
    }

    fn text_editing_mut(&mut self) -> Option<&mut dyn ui_components::TextEditing> {
        Some(self)
    }

    fn paint(&mut self, mut ctx: ViewerPaint<'_>) {
        self.paint_view(ctx.lend());
        ui_components::Frames { loading: self.loading(), ..ui_components::Frames::default() }
            .ask(ctx.scene, "query-result");
    }

    fn poll(&mut self) -> bool {
        let generation = self.runner.with_shown(|s| s.snapshot.stamp().get());
        let seen = std::mem::replace(&mut self.seen, generation) != generation;
        if seen || !self.rights_read {
            self.rights_read = true;
            self.follow_rights();
        }
        let mut changed = self.grid.poll();
        if let Some(notice) = self.grid.source_mut().take_notice() {
            self.told.push(Notification::info(notice));
        }
        changed |= self.take_submitted();
        changed |= self.follow_export();
        changed |= self.follow_panes();
        changed || seen
    }

    fn click(&mut self, p: Point) -> Option<ViewerAction> {
        self.pointer_down(p, 1, PressMods::default())
    }

    fn drag(&mut self, p: Point) -> bool {
        let body = self.body;
        if let Some(moved) = self.panes.as_mut().and_then(|panes| panes.host.drag(p, body)) {
            return moved;
        }
        self.with_controls(|c, parts| c.drag(parts, p)).is_some_and(|(_, moved)| moved)
    }

    fn release(&mut self) -> bool {
        if let Some(changed) = self.panes.as_mut().and_then(|panes| panes.host.release()) {
            return changed;
        }
        self.with_controls(|c, parts| c.release(parts)).is_some_and(|(_, changed)| changed)
    }

    fn hover(&mut self, p: Point) -> bool {
        let hover = self.hit(p);
        let changed = hover != self.hover;
        self.hover = hover;
        let pane = self.panes.as_mut().is_some_and(|panes| panes.host.hover(p));
        changed | pane | self.with_controls(|c, parts| c.hover(parts, Some(p)))
    }

    fn scroll(&mut self, dx: f32, dy: f32) -> bool {
        if self.panes.as_mut().is_some_and(|panes| panes.host.scroll(dx, dy)) {
            return true;
        }
        self.with_controls(|c, parts| c.scroll_focused(parts, (dx, dy))).is_some()
    }

    fn key(&mut self, c: char) -> bool {
        // A pane's open list takes what's typed (its search), as text.
        if self.pane_captures() {
            return self.text_input(&c.to_string());
        }
        // The grid's control has no `char_key`: its typing starts here.
        self.grid.type_char(c)
    }

    fn context_menu(&mut self, p: Point) -> Option<Vec<ViewMenuEntry>> {
        if self.hit(p) == Some(Hit::Export) {
            return Some(ui_components::data_grid::export_menu(self.grid.project()));
        }
        let (_, mut entries) = self.with_controls(|c, parts| c.menu(parts, p))?;
        // On the rows: a pane drawn from the selection, from all of them again, closed.
        if let Some(panes) = &self.panes
            && !panes.host.over(p)
        {
            entries.extend(panes.host.menu(self.grid.has_picked()));
        }
        // Its table's data, and the row a key's cell points to (as the data view's).
        if self.grid.source().editable().is_some() {
            entries.push(ViewMenuEntry::Separator);
            entries.push(
                ViewMenuEntry::item("open-table", i18n::t("console.open_table")).with_icon("table"),
            );
            if self.reference().is_some() {
                entries.push(
                    ViewMenuEntry::item("goto-ref", i18n::t("database.goto_reference"))
                        .with_icon("link"),
                );
            }
        }
        Some(entries)
    }

    /// The menu its grid's toolbar asked for ("…", the page sizes): the app shows it.
    fn take_menu(&mut self) -> Option<(kernel::Rect, Vec<ViewMenuEntry>)> {
        self.grid.take_menu()
    }

    fn command(&mut self, id: &str) -> bool {
        // A pane's row of the right-click menu (the selection taken only when it's asked).
        if id.starts_with(ui_components::result_pane::PANE_MENU)
            && let Some(panes) = &mut self.panes
        {
            let grid = &self.grid;
            let picked = || {
                grid.picked().map(|p| std::sync::Arc::new(p) as ui_components::result_pane::Lent)
            };
            return panes.host.menu_command(id, picked);
        }
        let used = match id {
            "find" => {
                self.grid.open_find();
                true
            }
            "refresh" => {
                self.grid.refresh();
                true
            }
            "select_all" => self.grid.select_all(),
            "submit" => self.grid.submit(),
            // A snapshot: the sample's rows edited (nothing submitted).
            #[cfg(feature = "snapshot")]
            "snapshot-edit" => self.snapshot_edit(),
            "open-table" => self.open_table(None),
            "goto-ref" => self.go_to_reference(),
            "export-cancel" => {
                let going = self.export.model().going.is_some();
                self.export.send(ExportMessage::Stop);
                self.export.drain();
                going
            }
            id if id.starts_with("picked-save:") && self.pane_saving => {
                self.pane_saving = false;
                if matches!(
                    self.action,
                    Some(ViewerAction::Request(AppRequest::PickSavePath { .. }))
                ) {
                    self.action = None;
                }
                self.panes.as_mut().is_some_and(|panes| panes.host.command(id))
            }
            id if id.starts_with("picked-save:") => match self.export_format.take() {
                Some(chosen) => {
                    if matches!(
                        self.action,
                        Some(ViewerAction::Request(AppRequest::PickSavePath { .. }))
                    ) {
                        self.action = None;
                    }
                    let path = PathBuf::from(&id["picked-save:".len()..]);
                    let format = ui_components::data_grid::export::format_of(
                        &path,
                        self.grid.project(),
                        &chosen,
                    )
                    .unwrap_or(chosen);
                    self.start_export(format, Target::File(path));
                    true
                }
                None => false,
            },
            id if id.starts_with(MENU_PREFIX) || id == "transpose" => self.grid.command(id),
            _ => false,
        };
        self.take_grid_action();
        used
    }

    fn take_action(&mut self) -> Option<ViewerAction> {
        self.action.take()
    }

    fn take_notifications(&mut self) -> Vec<Notification> {
        std::mem::take(&mut self.told)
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

    fn in_tab(&self) -> Option<&dyn ui_components::InTab> {
        Some(self)
    }
}

mod capabilities;
mod paint;
#[cfg(test)]
#[path = "../../tests/unit/views/result_view.rs"]
mod tests;
