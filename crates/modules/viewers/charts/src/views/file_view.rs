//! A chart of any data (plan 94h): "Open as Chart" on a file (or its selection) — JSON,
//! YAML, XML, HTML, CSV, TSV — opens a tab whose tables are found by `data-tables` on a
//! worker (the text as the editor has it: nothing read from the disk), the first one drawn
//! with the same chart and series settings as a query's result, a choice of the others
//! above it when the document holds several.

use crate::application::tables::{ChartTables, TablesMessage};
use reactive::{Seen, Store};
use std::sync::Arc;
use ui_components::Pointing;
use ui_components::TextEditing as _;

use charts_model::Tabular;
use data_tables::DataTable;
use kernel::{Point, Rect};
use render_api::Quad;
use ui_components::control::{Control, Press};
use ui_components::ds::{self, Ctx, DropdownSpec};
use ui_components::picker::{Picker, PickerEvent, PickerItem};
use ui_components::result_pane::{Held, PaneRequest, ResultPane};
use ui_components::{
    KeyReach, PressMods, Tip, Viewer, ViewerAction, ViewerCursor, ViewerKey, ViewerKind,
    ViewerPaint, ViewerProvider,
};
use workbench_model::{CommandHandler, WorkbenchHost};

use crate::views::pane::ChartPane;

/// The tab's virtual extension.
pub const EXTENSION: &str = "view-chart";
/// The command opening it.
pub const OPEN_COMMAND: &str = "charts.open_data";
/// The bar over the chart (logical pixels).
const BAR_H: f32 = 36.0;

pub use crate::application::tables::ChartOf;

/// "Open as Chart": the active file (its selection, when there is one) in a chart tab.
#[derive(Debug)]
pub struct OpenAsChart;

impl CommandHandler for OpenAsChart {
    /// On a data file, or on a selection that looks like data (a JSON pasted in a note, a
    /// table copied in): never on code selected.
    fn enabled(&self, host: &dyn WorkbenchHost) -> bool {
        // A data file's path first (in memory): only another file's selection is asked.
        use crate::application::data_shape::{holds_a_table, looks_like_data};
        if host.active_path().is_some_and(|p| is_data(&p)) {
            return true;
        }
        host.active_file().is_some_and(|f| match f.selection.and_then(|r| f.text.get(r)) {
            Some(selected) if !selected.trim().is_empty() => looks_like_data(selected),
            // Nothing selected in a Markdown text: its tables, when it holds one.
            _ => is_markdown(&f.path) && holds_a_table(&f.text),
        })
    }

    fn run(&self, host: &mut dyn WorkbenchHost) -> bool {
        let Some(file) = host.active_file() else { return false };
        let name = kernel::paths::file_name(&file.path);
        let text: Arc<str> = match file.selection.and_then(|r| file.text.get(r)) {
            Some(selected) if !selected.trim().is_empty() => Arc::from(selected),
            _ => Arc::clone(&file.text),
        };
        let title = i18n::tr!("charts.tab_title", name = name.as_str());
        host.open_view(&title, EXTENSION, &ChartOf { name, text })
    }
}

/// The extensions of the files data is read from as they are.
const DATA_EXTENSIONS: [&str; 11] =
    ["json", "jsonl", "geojson", "yaml", "yml", "xml", "html", "htm", "csv", "tsv", "tab"];

/// `path` is a Markdown text (its tables can be charted).
fn is_markdown(path: &std::path::Path) -> bool {
    let ext = path.extension().and_then(|e| e.to_str());
    ext.is_some_and(|e| e.eq_ignore_ascii_case("md") || e.eq_ignore_ascii_case("markdown"))
}

/// `path` is a data file (by its extension).
fn is_data(path: &std::path::Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| DATA_EXTENSIONS.iter().any(|d| d.eq_ignore_ascii_case(e)))
}

/// The chart tab's kind, its charts saved through `files` (given by the module's wiring).
pub struct ChartFileProvider {
    pub files: Arc<dyn data_tables::files::ChartFiles>,
}

impl std::fmt::Debug for ChartFileProvider {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ChartFileProvider").finish_non_exhaustive()
    }
}

impl ViewerProvider for ChartFileProvider {
    fn id(&self) -> &'static str {
        EXTENSION
    }

    fn kind(&self, path: &std::path::Path) -> Option<ViewerKind> {
        (path.extension().and_then(|e| e.to_str()) == Some(EXTENSION))
            .then_some(ViewerKind::Replace)
    }

    fn open(&self, _path: &std::path::Path) -> std::io::Result<Box<dyn Viewer>> {
        Ok(Box::new(ChartFileView::new(Arc::clone(&self.files))))
    }
}

/// A chart tab (see the module's doc).
#[derive(Debug, Default)]
pub struct ChartFileView {
    /// The document's tables and the one drawn ([`ChartTables`]), as the pane last took them.
    tables: Store<ChartTables>,
    seen: (Seen, Seen),
    pane: ChartPane,
    /// The tables' choice, open.
    picker: Picker,
    choice: Rect,
    choice_hover: bool,
    pane_area: Rect,
    /// What it asks of the app (the chart's "Save As"), what it tells the user.
    action: Option<ViewerAction>,
    told: Vec<workbench_model::Notification>,
}

impl ChartFileView {
    /// A tab whose chart is saved through `files` (the module's infrastructure).
    pub fn new(files: Arc<dyn data_tables::files::ChartFiles>) -> Self {
        Self { pane: ChartPane::new(files), ..Self::default() }
    }

    /// Table `i` drawn (its series settings as they were: a column it lacks says so).
    fn show(&mut self, i: usize) {
        self.tables.send(TablesMessage::Show(i));
        self.tables.drain();
        self.give_shown();
    }

    /// The table drawn given to the pane, when it or the tables changed.
    fn give_shown(&mut self) -> bool {
        self.tables.drain();
        let m = self.tables.model();
        let changed = self.seen.0.changed(m.tables.stamp()) | self.seen.1.changed(m.shown.stamp());
        if !changed {
            return false;
        }
        let i = *m.shown.get();
        let Some(table) = m.found().get(i).cloned() else { return true };
        let held = Held { rows: table.rows(), more: table.left_out > 0, ..Held::default() };
        self.pane.set_rows(table as ui_components::result_pane::Lent, i as u64, held);
        true
    }

    /// The tables found (none while reading), the one drawn, whether they're read.
    fn found(&self) -> &[Arc<DataTable>] {
        self.tables.model().found()
    }

    fn shown(&self) -> usize {
        *self.tables.model().shown.get()
    }

    fn read(&self) -> bool {
        self.tables.model().tables.get().is_some()
    }

    fn label(t: &DataTable) -> String {
        i18n::tr!("charts.table_choice", path = t.path.as_str(), count = t.rows())
    }
}

impl Viewer for ChartFileView {
    fn text_editing(&self) -> Option<&dyn ui_components::TextEditing> {
        Some(self)
    }

    fn text_editing_mut(&mut self) -> Option<&mut dyn ui_components::TextEditing> {
        Some(self)
    }

    fn set_data(&mut self, data: &dyn std::any::Any) {
        let Some(of) = data.downcast_ref::<ChartOf>() else { return };
        self.tables.send(TablesMessage::Read(of.clone()));
        self.tables.drain();
    }

    fn paint(&mut self, mut ctx: ViewerPaint<'_>) {
        self.paint_view(ctx.lend());
        self.frames().ask(ctx.scene, "chart-file");
    }

    fn poll(&mut self) -> bool {
        let mut changed = self.pane.poll();
        match self.pane.take_request() {
            Some(PaneRequest::SaveAs { name }) => {
                self.action =
                    Some(ViewerAction::Request(ui_components::AppRequest::PickSavePath {
                        start: None,
                        name,
                    }));
                changed = true;
            }
            Some(PaneRequest::Tell { text, ok }) => {
                use workbench_model::Notification;
                self.told.push(if ok {
                    Notification::success(text)
                } else {
                    Notification::error(text)
                });
            }
            // Every row is here already.
            Some(PaneRequest::AllRows { .. } | PaneRequest::WholeRows) | None => {}
        }
        changed |= self.give_shown();
        changed
    }

    fn take_action(&mut self) -> Option<ViewerAction> {
        self.action.take()
    }

    fn take_notifications(&mut self) -> Vec<workbench_model::Notification> {
        std::mem::take(&mut self.told)
    }

    /// The path the chart's "Save As" chose.
    fn command(&mut self, id: &str) -> bool {
        self.pane.command(id)
    }

    fn click(&mut self, p: Point) -> Option<ViewerAction> {
        self.pointer_down(p, 1, PressMods::default())
    }

    fn drag(&mut self, p: Point) -> bool {
        if self.picker.dragging() {
            return self.picker.drag(p);
        }
        self.pane.drag(p)
    }

    fn release(&mut self) -> bool {
        if self.picker.dragging() {
            return self.picker.release();
        }
        self.pane.release()
    }

    fn hover(&mut self, p: Point) -> bool {
        if self.picker.is_open() && self.picker.contains(p) {
            return self.picker.hover(p);
        }
        let over = self.choice.contains(p);
        let changed = over != self.choice_hover;
        self.choice_hover = over;
        changed | self.pane.hover(self.pane_area.contains(p).then_some(p))
    }

    fn scroll(&mut self, dx: f32, dy: f32) -> bool {
        if self.picker.is_open() {
            self.picker.scroll(dy);
            return true;
        }
        self.pane.scroll(dx, dy)
    }

    fn key(&mut self, c: char) -> bool {
        self.wants_text() && self.text_input(&c.to_string())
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
#[path = "../../tests/unit/views/file_view.rs"]
mod tests;
