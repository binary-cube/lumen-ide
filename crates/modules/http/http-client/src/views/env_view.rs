//! A folder's environments as tables (plan 77l): a tab for `$shared` and each environment,
//! its variables as rows (name, value, private — a private one's value hidden, in the
//! private file, never committed), a new environment, the JSON files opened as text. An
//! environment is renamed in place (a double click on its tab, or its menu) and deleted from
//! its menu, after a question (its variables would be lost: the table has no undo). Read
//! and written on a worker ([`http_requests::env_edit`]), a moment after the last change: the
//! files are its model ([`EnvFiles`]), the tables being typed in its form.

use ui_components::Selecting;

use http_requests::env_edit::{self, Row, Table};
use i18n::t;
use kernel::{Point, Rect, Rgba};
use render_api::Quad;
use ui_components::control::{Control, Controls, Press, Thumb};
use ui_components::ds::{
    self, ButtonKind, ButtonSpec, Check, Ctx, Tone, ToolbarButton, button_size,
};
use ui_components::tab_strip::{self, UnderlineTab};
use ui_components::tools::panel::KeyReach;
use ui_components::{
    EdgeScrollbar, ViewMenuEntry, Viewer, ViewerAction, ViewerCursor, ViewerKey, ViewerKind,
    ViewerPaint, ViewerProvider, WithHost,
};
use ui_kit::{TextInput, draw_text};

pub use crate::application::env_files::EnvData;
use crate::application::env_files::{EnvFiles, EnvMessage};
use reactive::{Seen, Store};

mod painting;
mod pressing;
mod typing;

/// The extension its tab is opened by.
pub const EXTENSION: &str = "view-http-env";
const BAR: f32 = 44.0;
const ROW: f32 = 34.0;
/// A variable's remove button: its middle this far from the table's right (logical pixels).
const TRASH_RIGHT: f32 = 10.0;
/// The space between two environments' tabs (logical pixels).
const TAB_GAP: f32 = 4.0;

/// A row being typed in.
#[derive(Debug)]
struct Line {
    name: TextInput,
    value: TextInput,
    private: bool,
    json: bool,
}

impl Line {
    fn of(row: &Row) -> Self {
        let mut value = TextInput::new(&row.value);
        value.set_masked(row.private);
        Self { name: TextInput::new(&row.name), value, private: row.private, json: row.json }
    }

    fn empty() -> Self {
        Self { name: TextInput::new(""), value: TextInput::new(""), private: false, json: false }
    }

    fn row(&self) -> Row {
        Row {
            name: self.name.text().to_owned(),
            value: self.value.text().to_owned(),
            private: self.private,
            json: self.json,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Hit {
    Tab(usize),
    AddEnvironment,
    OpenPublic,
    OpenPrivate,
    Cell(usize, bool),
    Private(usize),
    Remove(usize),
}

#[derive(Default)]
pub struct EnvView {
    /// The files: their folder, what was read and written, why a save didn't go
    /// ([`EnvFiles`]); the tables read and the names written, last taken.
    files: Store<EnvFiles>,
    seen: (Seen, Seen),
    names: Vec<String>,
    lines: Vec<Vec<Line>>,
    tab: usize,
    focus: Option<(usize, bool)>,
    hits: Vec<(Rect, Hit)>,
    hover: Option<Hit>,
    /// The form changed since the files were last told.
    changed: bool,
    action: Option<ViewerAction>,
    error: Option<String>,
    /// How far its rows are scrolled (pixels), and the most they can be (as last drawn).
    scroll: f32,
    max_scroll: f32,
    /// A row's height and how many rows show (as last drawn): a row the keyboard moves to
    /// is scrolled into view.
    row_px: f32,
    visible_rows: usize,
    /// Each environment's name in the files (`None`: new), beside `names`: a renamed one's
    /// settings follow it.
    was: Vec<Option<String>>,
    /// The environment whose name is being typed on its tab.
    renaming: Option<(usize, TextInput)>,
    /// The tab a right click was on (its menu's rows act on it).
    menu_tab: Option<usize>,
    /// The question's answer, taken once.
    delete_seen: reactive::Seen,
    /// Its parts' state of use (see [`EnvView::with_controls`]).
    controls: Controls,
    /// The rows' scrollbar, along the view's right edge.
    bar: EdgeScrollbar,
}

impl std::fmt::Debug for EnvView {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let folder = self.files.model().folder.get();
        f.debug_struct("EnvView").field("folder", folder).finish_non_exhaustive()
    }
}

/// The name being typed on an environment's tab, as a control: a press puts its caret (a
/// drag selects nothing), ↵ and ⇥ take it if it can be one, Esc gives it up, ⌘A selects
/// it; what it has selected isn't copied.
struct Naming<'a> {
    renaming: &'a mut Option<(usize, TextInput)>,
    names: &'a mut Vec<String>,
    error: &'a mut Option<String>,
    changed: &'a mut bool,
    /// Where its field was drawn.
    area: Option<Rect>,
}

impl Naming<'_> {
    /// The typed name taken, if it can be one; else why not, and it stays typed.
    fn finish(&mut self) {
        let Some((i, input)) = &*self.renaming else { return };
        let (i, name) = (*i, input.text().trim().to_owned());
        let others =
            self.names.iter().enumerate().filter(|(j, _)| *j != i).map(|(_, n)| n.as_str());
        if let Some(why) = env_edit::valid_name(&name, others) {
            *self.error = Some(t(match why {
                env_edit::NameError::Empty => "http.env_name_empty",
                env_edit::NameError::Reserved => "http.env_name_reserved",
                env_edit::NameError::Taken => "http.env_name_taken",
            }));
            return;
        }
        *self.renaming = None;
        *self.error = None;
        if self.names.get(i).is_some_and(|n| *n != name) {
            self.names[i] = name;
            *self.changed = true;
        }
    }
}

impl Control for Naming<'_> {
    fn area(&self) -> Option<Rect> {
        self.area.filter(|_| self.renaming.is_some())
    }

    fn press(&mut self, p: Point, clicks: u32) -> Press {
        let Some((_, input)) = self.renaming else { return Press::Ignored };
        input.press(p.x, clicks);
        Press::Took
    }

    /// It has the keys while it's typed.
    fn focusable(&self) -> bool {
        self.renaming.is_some()
    }

    fn keeps_tab(&self) -> bool {
        true
    }

    fn key(&mut self, key: ViewerKey, reach: KeyReach) -> bool {
        match key {
            ViewerKey::Enter | ViewerKey::Tab => self.finish(),
            ViewerKey::Escape => {
                *self.renaming = None;
                *self.error = None;
            }
            _ => {
                let Some((_, input)) = self.renaming else { return false };
                return reach.edit(input, key);
            }
        }
        true
    }

    fn text(&mut self, typed: &str) -> bool {
        let Some((_, input)) = self.renaming else { return false };
        let one_line: String = typed.chars().filter(|c| !c.is_control()).collect();
        input.insert(&one_line);
        true
    }

    fn command(&mut self, id: &str) -> bool {
        let Some((_, input)) = self.renaming.as_mut().filter(|_| id == "select_all") else {
            return false;
        };
        input.select_all();
        true
    }
}

/// The shown environment's variables as a control: a press on a cell puts its caret there;
/// with the keys, ⇥ and ↵ go on to the next cell (the value after the name, the next row's
/// name after the value: scrolled into view), Esc leaves the table; what's typed goes in,
/// and the last row typed in gets an empty one after it.
struct Cells<'a> {
    lines: Option<&'a mut Vec<Line>>,
    focus: &'a mut Option<(usize, bool)>,
    changed: &'a mut bool,
    hits: &'a [(Rect, Hit)],
    rows: Rows<'a>,
}

/// How the rows are scrolled (as last drawn), for the row the keys move to.
struct Rows<'a> {
    scroll: &'a mut f32,
    row_px: f32,
    visible_rows: usize,
}

impl Rows<'_> {
    /// Row `row` scrolled into view (whole rows, as they're drawn).
    fn keep_visible(&mut self, row: usize) {
        if self.row_px <= 0.0 || self.visible_rows == 0 {
            return;
        }
        let first = (*self.scroll / self.row_px).round() as usize;
        if row < first {
            *self.scroll = row as f32 * self.row_px;
        } else if row >= first + self.visible_rows {
            *self.scroll = (row + 1 - self.visible_rows) as f32 * self.row_px;
        }
    }
}

impl Cells<'_> {
    /// The cell drawn topmost at `p`.
    fn cell_at(&self, p: Point) -> Option<(usize, bool)> {
        match top_hit(self.hits, p)? {
            Hit::Cell(row, value) => Some((row, value)),
            _ => None,
        }
    }

    fn input(&mut self, (row, value): (usize, bool)) -> Option<&mut TextInput> {
        let line = self.lines.as_deref_mut()?.get_mut(row)?;
        Some(if value { &mut line.value } else { &mut line.name })
    }

    /// A row typed in: the last one gets an empty one after it; written a moment after.
    fn typed(&mut self, (row, _): (usize, bool)) {
        if let Some(lines) = self.lines.as_deref_mut()
            && row + 1 == lines.len()
        {
            lines.push(Line::empty());
        }
        *self.changed = true;
    }
}

impl Control for Cells<'_> {
    fn hit(&self, p: Point) -> bool {
        self.cell_at(p).is_some()
    }

    fn press(&mut self, p: Point, clicks: u32) -> Press {
        let Some(cell) = self.cell_at(p) else { return Press::Ignored };
        *self.focus = Some(cell);
        if let Some(input) = self.input(cell) {
            input.press(p.x, clicks);
        }
        Press::Took
    }

    fn cursor(&self, _p: Point) -> Option<ViewerCursor> {
        Some(ViewerCursor::Text)
    }

    fn focusable(&self) -> bool {
        true
    }

    fn keeps_tab(&self) -> bool {
        true
    }

    fn key(&mut self, key: ViewerKey, reach: KeyReach) -> bool {
        let Some(focus) = *self.focus else { return false };
        match key {
            ViewerKey::Escape => {
                *self.focus = None;
                true
            }
            ViewerKey::Tab | ViewerKey::Enter => {
                let (row, value) = focus;
                let len = self.lines.as_deref().map_or(0, Vec::len);
                let next = if !value {
                    (row, true)
                } else if row + 1 < len {
                    (row + 1, false)
                } else {
                    focus
                };
                *self.focus = Some(next);
                self.rows.keep_visible(next.0);
                true
            }
            _ => {
                let edits = matches!(key, ViewerKey::Backspace | ViewerKey::Delete);
                let Some(input) = self.input(focus) else { return false };
                let used = reach.edit(input, key);
                if used && edits {
                    self.typed(focus);
                }
                used
            }
        }
    }

    fn text(&mut self, typed: &str) -> bool {
        let Some(focus) = *self.focus else { return false };
        let one_line: String = typed.chars().filter(|c| !c.is_control()).collect();
        let Some(input) = self.input(focus) else { return false };
        input.insert(&one_line);
        self.typed(focus);
        true
    }

    fn command(&mut self, id: &str) -> bool {
        let Some(focus) = (*self.focus).filter(|_| id == "select_all") else { return false };
        self.input(focus).map(TextInput::select_all).is_some()
    }
}

/// What's drawn topmost at `p`.
fn top_hit(hits: &[(Rect, Hit)], p: Point) -> Option<Hit> {
    hits.iter().rev().find(|(r, _)| r.contains(p)).map(|(_, h)| *h)
}

/// The shown environment's cells' place among the view's parts (after the name being typed).
const CELLS: usize = 1;

impl EnvView {
    /// The cell typed in, read-only (what it has selected): a private value is never lent
    /// (it isn't copied out).
    fn typed_cell(&self) -> Option<&dyn Control> {
        let (row, value) = self.focus?;
        let line = self.lines.get(self.tab)?.get(row)?;
        if value && line.private {
            return None;
        }
        Some(if value { &line.value } else { &line.name })
    }

    /// Its parts (the name being typed on a tab, the shown environment's cells), with their
    /// state of use. The keys are the first's that takes them: the name's while it's typed
    /// (a cell pressed meanwhile doesn't take them from it), else the table's.
    fn with_controls<R>(
        &mut self,
        f: impl FnOnce(&mut Controls, &mut [&mut dyn Control]) -> R,
    ) -> R {
        let named = self.renaming.as_ref().map(|(i, _)| Hit::Tab(*i));
        let area = self.hits.iter().rev().find(|(_, h)| Some(*h) == named).map(|(r, _)| *r);
        let mut naming = Naming {
            renaming: &mut self.renaming,
            names: &mut self.names,
            error: &mut self.error,
            changed: &mut self.changed,
            area,
        };
        let mut typed = false;
        // The thumb moves its own copy (the cells hold the offset for the keys' moves).
        let before = self.scroll;
        let mut dragged = before;
        let mut cells = Cells {
            lines: self.lines.get_mut(self.tab),
            focus: &mut self.focus,
            changed: &mut typed,
            hits: &self.hits,
            rows: Rows {
                scroll: &mut self.scroll,
                row_px: self.row_px,
                visible_rows: self.visible_rows,
            },
        };
        let mut thumb = Thumb { bar: &mut self.bar, offset: &mut dragged };
        let mut parts: [&mut dyn Control; 3] = [&mut naming, &mut cells, &mut thumb];
        let controls = &mut self.controls;
        crate::views::parts::keys_to_first(controls, &mut parts);
        let answer = f(controls, &mut parts);
        crate::views::parts::keys_to_first(controls, &mut parts);
        if dragged != before {
            self.scroll = dragged.clamp(0.0, self.max_scroll);
        }
        self.changed |= typed;
        answer
    }

    /// `message` to the files' model, applied now.
    fn tell(&mut self, message: EnvMessage) {
        self.files.send(message);
        self.files.drain();
    }

    fn tables(&self) -> Vec<Table> {
        self.names
            .iter()
            .zip(&self.lines)
            .enumerate()
            .map(|(i, (name, lines))| Table {
                name: name.clone(),
                rows: lines.iter().map(Line::row).collect(),
                was: self.was.get(i).cloned().flatten(),
            })
            .collect()
    }

    /// The form's tables given to the files' model, if they changed (written a moment
    /// after the last change).
    fn save(&mut self) {
        if std::mem::take(&mut self.changed) {
            let tables = self.tables();
            self.tell(EnvMessage::Edited(tables));
        }
    }

    /// What the files' model brought, taken: the tables read (the form filled from them),
    /// the names written (the files' now). Whether anything changed.
    fn take_work(&mut self) -> bool {
        let drained = self.files.drain().changed;
        let m = self.files.model();
        if self.seen.0.changed(m.loaded.stamp()) && m.folder.get().is_some() {
            let tables = m.loaded.get().clone();
            self.renaming = None;
            if tables.is_empty() {
                self.names = vec![http_requests::env::SHARED.to_owned(), "dev".to_owned()];
                self.lines = vec![vec![Line::empty()], vec![Line::empty()]];
                self.was = vec![None, None];
            } else {
                self.names = tables.iter().map(|t| t.name.clone()).collect();
                self.was = tables.iter().map(|t| t.was.clone()).collect();
                self.lines = tables
                    .iter()
                    .map(|t| {
                        t.rows.iter().map(Line::of).chain(std::iter::once(Line::empty())).collect()
                    })
                    .collect();
            }
            self.tab = self.tab.min(self.names.len().saturating_sub(1));
        }
        let m = self.files.model();
        if self.seen.1.changed(m.written.stamp()) {
            let written = m.written.get().clone();
            for (was, name) in self.was.iter_mut().zip(written) {
                *was = Some(name);
            }
        }
        drained
    }

    /// Row `row` scrolled into view (whole rows, as they're drawn).
    #[cfg(test)]
    fn keep_visible(&mut self, row: usize) {
        let (row_px, visible_rows) = (self.row_px, self.visible_rows);
        Rows { scroll: &mut self.scroll, row_px, visible_rows }.keep_visible(row);
    }

    /// Environment `i`'s name typed on its tab (`$shared` keeps its own).
    fn start_rename(&mut self, i: usize) {
        let Some(name) = self.names.get(i).filter(|n| *n != http_requests::env::SHARED) else {
            return;
        };
        let mut input = TextInput::new(name);
        input.select_all();
        self.tab = i;
        self.focus = None;
        self.renaming = Some((i, input));
    }

    /// The typed name taken (Enter), if it can be one; else why not, and it stays typed.
    fn finish_rename(&mut self) {
        Naming {
            renaming: &mut self.renaming,
            names: &mut self.names,
            error: &mut self.error,
            changed: &mut self.changed,
            area: None,
        }
        .finish();
    }

    /// Environment `i` deleted once the user says so (its variables go from both files).
    fn ask_delete(&mut self, i: usize) {
        let Some(name) = self.names.get(i).filter(|n| *n != http_requests::env::SHARED).cloned()
        else {
            return;
        };
        let answer = self.files.inbox();
        let question = workbench_model::Question {
            title: i18n::tr!("http.env_delete_title", name = name.as_str()),
            message: t("http.env_delete_message"),
            icon: "trash",
            yes: t("http.env_delete_yes"),
            danger: true,
            list: Vec::new(),
        };
        self.action = Some(ViewerAction::WithHost(WithHost::once(move |host| {
            host.confirm(
                question,
                Box::new(move |_| {
                    answer.send(EnvMessage::Delete(name));
                }),
            );
        })));
    }

    /// The environment the user said to delete, deleted.
    fn take_deleted(&mut self) -> bool {
        if !self.delete_seen.changed(self.files.model().delete.stamp()) {
            return false;
        }
        let asked = self.files.model().delete.get().as_ref().and_then(reactive::Handoff::take);
        let Some(name) = asked else { return false };
        let Some(i) = self.names.iter().position(|n| *n == name) else { return false };
        self.names.remove(i);
        self.lines.remove(i);
        if i < self.was.len() {
            self.was.remove(i);
        }
        self.renaming = None;
        self.focus = None;
        self.tab = self.tab.min(self.names.len().saturating_sub(1));
        self.changed = true;
        true
    }

    fn tab_at(&self, p: Point) -> Option<usize> {
        match top_hit(&self.hits, p)? {
            Hit::Tab(i) => Some(i),
            _ => None,
        }
    }

    fn open(&mut self, name: &str) {
        let Some(folder) = self.files.model().folder.get() else { return };
        let path = folder.join(name);
        self.action = Some(ViewerAction::Open(workbench_model::FileOpening::of(path)));
    }
}

impl Viewer for EnvView {
    fn text_editing(&self) -> Option<&dyn ui_components::TextEditing> {
        Some(self)
    }

    fn text_editing_mut(&mut self) -> Option<&mut dyn ui_components::TextEditing> {
        Some(self)
    }

    fn set_data(&mut self, data: &dyn std::any::Any) {
        let Some(data) = data.downcast_ref::<EnvData>() else { return };
        // Its files on the module's disk (once: a later open keeps what it read).
        if self.files.model().folder.get().is_none() {
            self.files = Store::new(EnvFiles::new(crate::files()));
        }
        self.tell(EnvMessage::Open(data.clone()));
    }

    fn paint(&mut self, mut ctx: ViewerPaint<'_>) {
        self.paint_view(ctx.lend());
        self.frames().ask(ctx.scene, "http-environments");
    }

    fn poll(&mut self) -> bool {
        let changed = self.take_work() | self.take_deleted();
        self.save();
        changed
    }

    fn scroll(&mut self, _dx: f32, dy: f32) -> bool {
        let before = self.scroll;
        self.scroll = (self.scroll + dy).clamp(0.0, self.max_scroll);
        self.scroll != before
    }

    /// The part pressed (the rows' thumb) follows the mouse.
    fn drag(&mut self, p: Point) -> bool {
        self.with_controls(|c, parts| c.drag(parts, p)).is_some_and(|(_, changed)| changed)
    }

    fn release(&mut self) -> bool {
        self.with_controls(|c, parts| c.release(parts)).is_some_and(|(_, changed)| changed)
    }

    fn hover(&mut self, p: Point) -> bool {
        let parts = self.with_controls(|c, parts| c.hover(parts, Some(p)));
        let hover = top_hit(&self.hits, p);
        (std::mem::replace(&mut self.hover, hover) != hover) | parts
    }

    /// The environment its menu was opened on (plan 108).
    fn menu_targets(&self) -> Vec<workbench_model::Target> {
        let name = self.menu_tab.and_then(|i| self.names.get(i));
        name.map(|n| crate::targets::environment(n.clone())).into_iter().collect()
    }

    fn context_menu(&mut self, p: Point) -> Option<Vec<ViewMenuEntry>> {
        let i = self.tab_at(p).filter(|i| self.names[*i] != http_requests::env::SHARED)?;
        self.menu_tab = Some(i);
        Some(vec![
            ViewMenuEntry::item("env-rename", t("http.env_rename")).with_icon("pencil"),
            ViewMenuEntry::item("env-delete", t("http.env_delete")).with_icon("trash"),
        ])
    }

    fn command(&mut self, id: &str) -> bool {
        match (id, self.menu_tab.take()) {
            ("env-rename", Some(i)) => self.start_rename(i),
            ("env-delete", Some(i)) => self.ask_delete(i),
            _ => return matches!(id, "select_all" | "select-all") && self.select_all(),
        }
        true
    }

    fn take_action(&mut self) -> Option<ViewerAction> {
        self.action.take()
    }

    fn modal(&self) -> Option<&dyn ui_components::ModalView> {
        Some(self)
    }

    fn modal_mut(&mut self) -> Option<&mut dyn ui_components::ModalView> {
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

/// The environments' tab.
#[derive(Debug, Default)]
pub struct EnvProvider;

impl ViewerProvider for EnvProvider {
    fn id(&self) -> &'static str {
        "http-environments"
    }

    fn kind(&self, path: &std::path::Path) -> Option<ViewerKind> {
        path.extension().is_some_and(|e| e == EXTENSION).then_some(ViewerKind::Replace)
    }

    fn open(&self, _path: &std::path::Path) -> std::io::Result<Box<dyn Viewer>> {
        Ok(Box::new(EnvView::default()))
    }
}

mod capabilities;
#[cfg(test)]
#[path = "../../tests/unit/views/env_view.rs"]
mod tests;
