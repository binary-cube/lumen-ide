//! "Query consoles of …" (⇧⌘F10, plan 39i): a popover of the module's own
//! (`view-console-jump`, `host.open_overlay`) listing a source's consoles under a filter
//! field that has the keyboard as it opens. What's typed is matched fuzzily — as the file
//! search does — against each console's name and its text: the first line of its text that
//! matches is shown under its name, what matched lit. "New Query Console" stays first;
//! ↵ opens the first match (or what's chosen with ↑ ↓). A console's row renames it or
//! deletes it ("Database Consoles": its pencil and its bin, its right-click menu).
//!
//! The texts are those of the open tabs (unsaved changes included) or read from their
//! files in the background (a little of each: [`TEXT_MAX`]); the list is drawn only where
//! it's seen (any number of consoles) and filtered only when the filter or the texts change.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::application::texts::{ConsoleTexts, TextsMessage};
use database::console::{ConsoleId, JumpRequest};
use i18n::t;
use kernel::{Point, ProjectId, Rect};
use reactive::Store;
use ui_components::control::{Control, Controls, Thumb};

use crate::views::field::SearchPart;
use ui_components::ds::{
    self, ButtonKind, ButtonSpec, Ctx, Elevation, Tone, button_size, radius, space,
};
use ui_components::search_field::SearchField;
use ui_components::{
    KeyReach, Tip, ViewMenuEntry, Viewer, ViewerAction, ViewerCursor, ViewerKey, ViewerKind,
    ViewerPaint, ViewerProvider,
};
use ui_kit::{KeyHint, draw_icon, draw_text};

mod painting;
mod typing;

/// The popover's virtual extension (its view's kind).
pub const EXTENSION: &str = "view-console-jump";

pub use database_console_domain::jump::TEXT_MAX;

/// A console as the popover lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JumpConsole {
    pub id: ConsoleId,
    pub name: String,
    /// Its last run (`ultima rulare 543 ms`), or that it never ran.
    pub detail: String,
    pub file: PathBuf,
    /// Its text when a tab has it open (else read from its file).
    pub text: Option<String>,
}

/// What the popover shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JumpData {
    pub project: ProjectId,
    pub request: JumpRequest,
    pub source_name: String,
    pub consoles: Vec<JumpConsole>,
}

/// What's done with the row chosen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JumpPick {
    New,
    Open(ConsoleId),
    Rename(ConsoleId),
    Delete(ConsoleId),
}

/// The popover's provider (its virtual extension).
#[derive(Debug)]
pub struct JumpProvider {
    /// How the consoles' files are read (the module's infrastructure).
    pub files: Arc<dyn database_console_domain::ConsoleFiles>,
}

impl ViewerProvider for JumpProvider {
    fn id(&self) -> &'static str {
        EXTENSION
    }

    fn kind(&self, path: &Path) -> Option<ViewerKind> {
        (path.extension().and_then(|e| e.to_str()) == Some(EXTENSION))
            .then_some(ViewerKind::Replace)
    }

    fn open(&self, _path: &Path) -> std::io::Result<Box<dyn Viewer>> {
        Ok(Box::new(JumpView {
            files: database_console_domain::Files(Arc::clone(&self.files)),
            ..JumpView::default()
        }))
    }
}

pub use database_console_domain::jump::{Found, filter};

// ─── The view ───

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Hit {
    Esc,
    /// A row (0: "New Query Console"; then the matches).
    Row(usize),
    Rename(usize),
    Delete(usize),
    Inside,
}

/// The filter's place among the popover's parts.
const FILTER: usize = 1;

/// A row (logical pixels).
pub const ROW_H: f32 = 56.0;
/// The rows shown at most before the list scrolls.
pub const VISIBLE: usize = 7;
const HEADER_H: f32 = 56.0;
const FIELD_H: f32 = 34.0;
const FOOTER_H: f32 = 38.0;
const WIDTH: f32 = 520.0;
/// A row: the chosen one's accent alpha, the hovered one's text alpha.
const ROW_CHOSEN: f32 = 0.12;
const ROW_HOVER: f32 = 0.04;

/// The popover's view.
#[derive(Default)]
pub struct JumpView {
    data: Option<JumpData>,
    /// Each console's text (`None`: not read yet) ([`ConsoleTexts`]), and how they're read.
    texts: Store<ConsoleTexts>,
    files: database_console_domain::Files,
    /// Changes as texts come in (what's found is worked out again).
    texts_seen: usize,
    /// The filter (the app's search field: ×, ⌘A; it has the keys the whole time).
    filter: SearchField,
    found: Vec<Found>,
    found_for: Option<(String, usize)>,
    /// The row chosen (0: "New Query Console").
    selected: usize,
    /// The first row shown.
    first: usize,
    panel: Rect,
    hits: Vec<(Rect, Hit)>,
    hover: Option<Hit>,
    action: Option<ViewerAction>,
    done: bool,
    /// The list's scrollbar (more rows than shown): the app's, a row at a time.
    bar: ui_components::EdgeScrollbar,
    /// A row's height, as last painted (physical pixels: the scrollbar's unit).
    unit: f32,
    /// Its parts' state of use (see [`Self::with_controls`]).
    controls: Controls,
}

impl std::fmt::Debug for JumpView {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("JumpView").field("data", &self.data).finish_non_exhaustive()
    }
}

impl JumpView {
    /// The consoles found, in their order (their names).
    pub fn found_names(&mut self) -> Vec<String> {
        self.refilter();
        let Some(data) = &self.data else { return Vec::new() };
        self.found
            .iter()
            .filter_map(|f| data.consoles.get(f.index))
            .map(|c| c.name.clone())
            .collect()
    }

    /// What's found (the tests').
    pub fn found(&mut self) -> &[Found] {
        self.refilter();
        &self.found
    }

    /// The row chosen (0: "New Query Console").
    pub fn selected(&self) -> usize {
        self.selected
    }

    /// The filter typed (as if by the keyboard).
    pub fn set_filter(&mut self, text: &str) {
        self.filter.set_text(text);
        self.refilter();
    }

    /// Every console's text is known.
    pub fn texts_read(&self) -> bool {
        self.texts.model().all_read()
    }

    fn texts_known(&self) -> usize {
        self.texts.model().known()
    }

    /// What's found worked out again when the filter or the texts changed. `true` if it was.
    fn refilter(&mut self) -> bool {
        let known = self.texts_known();
        let key = (self.filter.text().to_owned(), known);
        if self.found_for.as_ref() == Some(&key) {
            return false;
        }
        let Some(data) = &self.data else { return false };
        self.texts.drain();
        let texts = self.texts.model().texts.get().clone();
        let items: Vec<(&str, Option<&str>)> = data
            .consoles
            .iter()
            .zip(&texts)
            .map(|(c, t)| (c.name.as_str(), t.as_deref()))
            .collect();
        let typed_changed = self.found_for.as_ref().is_none_or(|(q, _)| *q != key.0);
        self.found = filter(self.filter.text(), &items);
        self.texts_seen = known;
        // Typed: the first match chosen (none: "New Query Console"); texts coming in keep it.
        if typed_changed {
            let typed = !self.filter.text().trim().is_empty();
            self.selected = if typed && !self.found.is_empty() { 1 } else { 0 };
            self.first = 0;
        } else {
            self.selected = self.selected.min(self.found.len());
        }
        self.found_for = Some(key);
        true
    }

    /// The rows: "New Query Console", then the consoles found.
    fn rows(&self) -> usize {
        self.found.len() + 1
    }

    fn step(&mut self, delta: isize) {
        self.selected = ui_kit::step_index(self.selected, delta, self.rows());
        self.keep_in_view();
    }

    fn keep_in_view(&mut self) {
        if self.selected < self.first {
            self.first = self.selected;
        } else if self.selected >= self.first + VISIBLE {
            self.first = self.selected + 1 - VISIBLE;
        }
    }

    /// Row `row` chosen (↵, a click): its console opened, or a new one made.
    pub fn choose(&mut self, row: usize) -> bool {
        self.refilter();
        let pick = if row == 0 {
            JumpPick::New
        } else {
            let Some(id) = self.console_at(row) else { return false };
            JumpPick::Open(id)
        };
        self.finish(pick)
    }

    fn console_at(&self, row: usize) -> Option<ConsoleId> {
        let found = self.found.get(row.checked_sub(1)?)?;
        Some(self.data.as_ref()?.consoles.get(found.index)?.id)
    }

    fn finish(&mut self, pick: JumpPick) -> bool {
        let Some(data) = &self.data else { return false };
        let request = data.request.clone();
        self.done = true;
        self.action = Some(ViewerAction::WithHost(ui_components::WithHost::once(move |host| {
            crate::commands::jump_picked(host, request, pick);
        })));
        true
    }

    /// Row `row`'s console renamed / deleted (its buttons, its menu).
    /// The list scrolled to `offset` (the scrollbar's, a row being [`Self::unit`]): the
    /// nearest row first, within the ends. `true` if it moved.
    fn scroll_to(&mut self, offset: f32) -> bool {
        let max = self.rows().saturating_sub(VISIBLE);
        let first =
            if self.unit > 0.0 { (offset / self.unit).round().max(0.0) as usize } else { 0 };
        let first = first.min(max);
        let moved = first != self.first;
        self.first = first;
        moved
    }

    pub fn rename(&mut self, row: usize) -> bool {
        self.console_at(row).is_some_and(|id| self.finish(JumpPick::Rename(id)))
    }

    pub fn delete(&mut self, row: usize) -> bool {
        self.console_at(row).is_some_and(|id| self.finish(JumpPick::Delete(id)))
    }

    /// Its parts (the list's scrollbar, the filter), the topmost first, with their state of
    /// use. The thumb moves an offset in pixels; the list follows it to the nearest row. The
    /// filter has the keys the whole time; what's found follows what it changed.
    fn with_controls<R>(
        &mut self,
        f: impl FnOnce(&mut Controls, &mut [&mut dyn Control]) -> R,
    ) -> R {
        let before = self.unit * self.first as f32;
        let mut offset = before;
        let mut edited = false;
        let mut list = Thumb { bar: &mut self.bar, offset: &mut offset };
        let mut filter = SearchPart { field: &mut self.filter, edited: &mut edited };
        let mut parts: [&mut dyn Control; 2] = [&mut list, &mut filter];
        self.controls.focus(&mut parts, Some(FILTER));
        let answer = f(&mut self.controls, &mut parts);
        if offset != before {
            self.scroll_to(offset);
        }
        if edited {
            self.refilter();
        }
        answer
    }

    fn hit(&self, p: Point) -> Option<Hit> {
        if !self.panel.contains(p) {
            return None;
        }
        // On the list's scrollbar: no row under it.
        if self.bar.contains(p) {
            return Some(Hit::Inside);
        }
        Some(self.hits.iter().rev().find(|(r, _)| r.contains(p)).map_or(Hit::Inside, |(_, h)| *h))
    }

    /// The texts not known yet read from their files, in the background (once).
    fn read_texts(&mut self, wake: Option<Arc<dyn Fn() + Send + Sync>>) {
        if self.texts.model().reading || self.texts_read() {
            return;
        }
        let Some(data) = &self.data else { return };
        let known = self.texts.model().texts.get();
        let files: Vec<(usize, PathBuf)> = data
            .consoles
            .iter()
            .enumerate()
            .filter(|(i, _)| known.get(*i).is_some_and(Option::is_none))
            .map(|(i, c)| (i, c.file.clone()))
            .collect();
        self.texts.set_waker(&wake);
        let inbox = self.texts.inbox();
        self.texts.send(TextsMessage::Read(files, inbox));
        self.texts.drain();
    }
}

impl Viewer for JumpView {
    fn text_editing(&self) -> Option<&dyn ui_components::TextEditing> {
        Some(self)
    }

    fn text_editing_mut(&mut self) -> Option<&mut dyn ui_components::TextEditing> {
        Some(self)
    }

    fn set_data(&mut self, data: &dyn std::any::Any) {
        let Some(data) = data.downcast_ref::<JumpData>() else { return };
        // On the project's console pool (by hand in the tests).
        if let Some(consoles) = crate::consoles::consoles(data.project) {
            let texts = ConsoleTexts::new(Arc::clone(&self.files.0));
            self.texts = Store::run_by(texts, Arc::new(consoles.runtime()));
        }
        self.texts.send(TextsMessage::Open(data.consoles.iter().map(|c| c.text.clone()).collect()));
        self.texts.drain();
        self.data = Some(data.clone());
        self.found_for = None;
        self.selected = 0;
        self.refilter();
        // The filter has the keys from now (its selection the copy's).
        self.controls = Controls::sticky();
        self.with_controls(|_, _| ());
    }

    fn poll(&mut self) -> bool {
        // The texts come in first: what's found follows them.
        self.texts.drain();
        self.refilter()
    }

    fn paint(&mut self, ctx: ViewerPaint<'_>) {
        self.paint_view(ctx)
    }

    /// A press on the list's scrollbar takes its thumb (a drag follows), on the filter puts
    /// its caret; elsewhere a row's or the popover's own.
    fn press(&mut self, p: Point, clicks: u32) -> Option<ViewerAction> {
        if self.with_controls(|c, parts| c.press(parts, p, clicks)).is_some() {
            return None;
        }
        match self.hit(p) {
            // Outside it (a popover: nothing is lost) or on `esc`: it closes.
            None | Some(Hit::Esc) => return Some(ViewerAction::Close),
            Some(Hit::Row(row)) => {
                self.choose(row);
            }
            Some(Hit::Rename(row)) => {
                self.rename(row);
            }
            Some(Hit::Delete(row)) => {
                self.delete(row);
            }
            Some(Hit::Inside) => {}
        }
        self.action.take()
    }

    fn drag(&mut self, p: Point) -> bool {
        let first = self.first;
        self.with_controls(|c, parts| c.drag(parts, p));
        self.first != first
    }

    fn release(&mut self) -> bool {
        self.with_controls(|c, parts| c.release(parts)).is_some_and(|(_, changed)| changed)
    }

    fn click(&mut self, p: Point) -> Option<ViewerAction> {
        self.press(p, 1)
    }

    /// The console its menu was opened on (plan 108; "New Query Console": none).
    fn menu_targets(&self) -> Vec<workbench_model::Target> {
        let console = self.console_at(self.selected);
        let target =
            |id: ConsoleId| crate::targets::target(crate::targets::CONSOLE, id.to_string());
        console.map(target).into_iter().collect()
    }

    fn context_menu(&mut self, p: Point) -> Option<Vec<ViewMenuEntry>> {
        let Some(Hit::Row(row) | Hit::Rename(row) | Hit::Delete(row)) = self.hit(p) else {
            return None;
        };
        if row == 0 {
            return None;
        }
        self.selected = row;
        Some(vec![
            ViewMenuEntry::item("open", t("console.choose_open")).with_icon("console"),
            ViewMenuEntry::Separator,
            ViewMenuEntry::item("rename", t("console.rename")).with_icon("file-pen"),
            ViewMenuEntry::item("delete", t("console.delete")).with_icon("trash"),
        ])
    }

    fn hover(&mut self, p: Point) -> bool {
        let hover = self.hit(p);
        let parts = self.with_controls(|c, parts| c.hover(parts, Some(p)));
        let changed = hover != self.hover || parts;
        self.hover = hover;
        changed
    }

    fn scroll(&mut self, _dx: f32, dy: f32) -> bool {
        let rows = (dy / (ROW_H * 0.8)).round() as isize;
        let max = self.rows().saturating_sub(VISIBLE) as isize;
        let first = (self.first as isize + rows).clamp(0, max) as usize;
        let moved = first != self.first;
        self.first = first;
        moved
    }

    fn command(&mut self, id: &str) -> bool {
        let row = self.selected;
        match id {
            "open" => self.choose(row),
            "rename" => self.rename(row),
            "delete" => self.delete(row),
            id if id.starts_with("filter:") => {
                self.set_filter(&id["filter:".len()..]);
                true
            }
            // The filter's edit commands (⌘A, ⌘Z, ⇧⌘Z, ⌘X).
            id => self.with_controls(|c, parts| c.command(parts, id)).is_some(),
        }
    }

    fn take_action(&mut self) -> Option<ViewerAction> {
        self.action.take()
    }

    fn in_tab(&self) -> Option<&dyn ui_components::InTab> {
        Some(self)
    }

    fn in_tab_mut(&mut self) -> Option<&mut dyn ui_components::InTab> {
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

mod capabilities;
#[cfg(test)]
#[path = "../../tests/unit/views/jump.rs"]
mod tests;
