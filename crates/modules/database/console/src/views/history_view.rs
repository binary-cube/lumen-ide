//! The history window (plan 39i, the bar's 🕘, ⌥⌘E): a modal of the module's own
//! (`view-console-history`, `host.open_modal`: closed only by ×, Esc or its buttons) listing
//! the statements run on the console's source, newest first — each with how it ended, when,
//! how long, its rows and where it ran —, searched by the words typed (what matches lit),
//! the one chosen shown whole below. ↵ (or Insert) puts it into the console (after its
//! text, selected, never run), Run Again runs it as it is on the console's connection (its
//! parameters asked again: their values were never kept), Delete (or ⌦ at the field's end)
//! takes it out of the history. Clear History (its button, its menu) deletes the whole
//! source's history, its file too — asked first in the window's own footer ("Cancel" has
//! the keys: a stray ↵ loses nothing).
//!
//! The list is drawn only where it's seen (any number of entries); the entries are read
//! again only when the history changes (its generation), filtered only when the search or
//! they change.

mod modal;
mod painting;
mod typing;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use ui_components::ds::Pen;
use ui_components::ds::type_scale;

use database::DataSourceId;
use database::console::ConsoleId;
use database::history::{HistoryEntry, HistoryId, Outcome, Search};
use i18n::t;
use kernel::{Point, ProjectId, Rect};
use render_api::Quad;
use ui_components::control::{Control, Controls, Thumb};
use ui_components::ds::{self, Ctx, radius};
use ui_components::search_field::SearchField;
use ui_components::{
    EdgeScrollbar, KeyReach, Tip, ViewMenuEntry, Viewer, ViewerAction, ViewerCursor, ViewerKey,
    ViewerKind, ViewerPaint, ViewerProvider,
};
use ui_kit::{draw_icon, draw_text};
use workbench_model::WorkbenchHost;

use crate::history::Histories;
use crate::runtime::Runtime;
use crate::views::field::SearchPart;

use crate::views::source_line::BUTTON_GAP;

/// The room the "clear all?" question keeps before its buttons (logical pixels).
const QUESTION_GAP: f32 = 14.0;

/// The modal's virtual extension (its view's kind).
pub const EXTENSION: &str = "view-console-history";

/// What the window is opened for: the console, its source, its file.
#[derive(Debug, Clone, PartialEq)]
pub struct HistoryRequest {
    pub project: ProjectId,
    pub console: ConsoleId,
    pub console_name: String,
    pub source: DataSourceId,
    pub source_name: String,
    pub color: Option<database::SourceColor>,
    /// The console's file (a statement inserted goes there).
    pub file: PathBuf,
}

/// What's done with the statement chosen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Pick {
    /// Put into the console (after its text, selected).
    Insert,
    /// Run as it is, on the console's connection.
    Run,
}

/// A statement chosen, waiting for [`PICKED`].
#[derive(Debug, Clone, PartialEq)]
pub struct Picked {
    pub pick: Pick,
    pub request: HistoryRequest,
    pub text: String,
}

/// What the statement chosen asks: put into its console, or run again.
fn act_on(host: &mut dyn WorkbenchHost, picked: &Picked) -> bool {
    match picked.pick {
        Pick::Insert => crate::profile::insert_into(host, &picked.request.file, &picked.text),
        Pick::Run => crate::commands::run_text(host, picked.request.console, &picked.text),
    }
}

/// The modal's provider (its virtual extension).
#[derive(Debug, Default)]
pub struct HistoryProvider;

impl ViewerProvider for HistoryProvider {
    fn id(&self) -> &'static str {
        EXTENSION
    }

    fn kind(&self, path: &Path) -> Option<ViewerKind> {
        (path.extension().and_then(|e| e.to_str()) == Some(EXTENSION))
            .then_some(ViewerKind::Replace)
    }

    fn open(&self, _path: &Path) -> std::io::Result<Box<dyn Viewer>> {
        Ok(Box::new(HistoryView::default()))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Hit {
    Row(usize),
    Insert,
    Run,
    Delete,
    /// Clear History…: asked first.
    Clear,
    /// The question's answers.
    ClearYes,
    ClearNo,
}

/// A row of the list (logical pixels).
pub const ROW_H: f32 = 50.0;
const FIELD_H: f32 = 36.0;
/// How far the count of what's found ends from the search's right edge (logical pixels):
/// with text, clear of its ×.
const COUNT_INSET: f32 = 14.0;
const COUNT_INSET_CLEAR: f32 = 34.0;
/// The search's place among the window's parts.
const SEARCH: usize = 1;
const FOOTER_H: f32 = 64.0;
/// A statement's row: the chosen one's accent alpha, the hovered one's text alpha.
const ROW_CHOSEN: f32 = 0.12;
const ROW_HOVER: f32 = 0.04;
/// The statement's box under the list: its lines at most, their height.
const PREVIEW_LINES: usize = 6;
const PREVIEW_ROW: f32 = 20.0;
/// The window's content (logical pixels).
pub const HEIGHT: f32 = 600.0;

/// The window's view.
#[derive(Default)]
pub struct HistoryView {
    request: Option<HistoryRequest>,
    histories: Option<Arc<Histories>>,
    runtime: Option<Runtime>,
    /// The source's entries, newest first (`None`: being read).
    entries: Option<Vec<HistoryEntry>>,
    /// The history's generation they were read at.
    seen: Option<u64>,
    /// The search (the app's search field: ×, ⌘A; it has the keys the whole time).
    query: SearchField,
    /// The entries shown (their indices), for the search and generation they were made for.
    shown: Vec<usize>,
    shown_for: Option<(String, u64)>,
    /// The entry chosen (in `shown`).
    selected: usize,
    scroll: f32,
    max_scroll: f32,
    list: Rect,
    bar: EdgeScrollbar,
    hits: Vec<(Rect, Hit)>,
    hover: Option<Hit>,
    action: Option<ViewerAction>,
    done: bool,
    woken: bool,
    /// The scale it was last drawn at (its keys move the list by rows).
    scale: f32,
    /// Clear History asked: the footer asks first (`Some(yes)`: whether the action's button
    /// has the keys — "Cancel" by default).
    clearing: Option<bool>,
    /// Its parts' state of use (see [`Self::with_controls`]).
    controls: Controls,
}

impl std::fmt::Debug for HistoryView {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HistoryView").field("request", &self.request).finish_non_exhaustive()
    }
}

impl HistoryView {
    /// Its entries, as shown now (newest first, the search applied).
    pub fn shown(&self) -> Vec<&HistoryEntry> {
        let Some(entries) = &self.entries else { return Vec::new() };
        self.shown.iter().filter_map(|i| entries.get(*i)).collect()
    }

    /// The entry chosen.
    pub fn chosen(&self) -> Option<&HistoryEntry> {
        let i = *self.shown.get(self.selected)?;
        self.entries.as_ref()?.get(i)
    }

    /// The history is being read.
    pub fn loading(&self) -> bool {
        self.entries.is_none()
    }

    /// What's searched for.
    pub fn query(&self) -> &str {
        self.query.text()
    }

    /// The search typed (as if by the keyboard).
    pub fn set_query(&mut self, query: &str) {
        self.query.set_text(query);
        self.refilter();
    }

    /// Reads the entries again when the history changed, and filters them again when they
    /// or the search did. `true` if anything did.
    pub fn refresh(&mut self) -> bool {
        let (Some(histories), Some(request)) = (&self.histories, &self.request) else {
            return false;
        };
        let source = request.source;
        let (generation, published) = histories
            .with_shown(|s| (s.entries.stamp().get(), s.entries.get().get(&source).cloned()));
        let mut changed = false;
        if self.seen != Some(generation) || self.entries.is_none() {
            let entries = match published {
                Some(entries) => Some((*entries).clone()),
                // Not read yet: read in the background (published once it is).
                None => histories.entries(source),
            };
            if entries.is_some() {
                self.seen = Some(generation);
            }
            changed = entries != self.entries;
            self.entries = entries;
        }
        self.refilter() || changed
    }

    fn refilter(&mut self) -> bool {
        let generation = self.seen.unwrap_or(u64::MAX);
        let key = (self.query.text().to_owned(), generation);
        if self.shown_for.as_ref() == Some(&key) {
            return false;
        }
        let chosen = self.chosen().map(|e| e.id);
        let search = Search::new(self.query.text());
        self.shown = self
            .entries
            .iter()
            .flatten()
            .enumerate()
            .filter(|(_, e)| search.matches(e))
            .map(|(i, _)| i)
            .collect();
        // The one chosen stays chosen while it's shown; a new search starts at the top.
        let same_search = self.shown_for.as_ref().is_some_and(|(q, _)| *q == key.0);
        self.selected = if same_search {
            chosen
                .and_then(|id| self.shown().iter().position(|e| e.id == id))
                .unwrap_or(self.selected.min(self.shown.len().saturating_sub(1)))
        } else {
            0
        };
        if !same_search {
            self.scroll = 0.0;
        }
        self.shown_for = Some(key);
        true
    }

    fn step(&mut self, delta: isize) {
        if !self.shown.is_empty() {
            self.selected = ui_kit::step_index(self.selected, delta, self.shown.len());
            self.keep_in_view();
        }
    }

    fn keep_in_view(&mut self) {
        let row = ROW_H * self.scale_hint();
        let top = self.selected as f32 * row;
        let height = self.list.size.height;
        if top < self.scroll {
            self.scroll = top;
        } else if height > 0.0 && top + row > self.scroll + height {
            self.scroll = top + row - height;
        }
    }

    /// The scale the list was last drawn at (rows' pixels).
    fn scale_hint(&self) -> f32 {
        if self.scale > 0.0 { self.scale } else { 1.0 }
    }

    /// The statement chosen put into the console (↵, Insert) or run (Run Again): the
    /// window closes.
    pub fn choose(&mut self, pick: Pick) -> bool {
        let (Some(request), Some(entry)) = (self.request.clone(), self.chosen().cloned()) else {
            return false;
        };
        let picked = Picked { pick, request, text: entry.text };
        self.done = true;
        self.action = Some(ViewerAction::WithHost(ui_components::WithHost::once(move |host| {
            act_on(host, &picked);
        })));
        true
    }

    /// The statement chosen taken out of the history.
    pub fn delete(&mut self) -> bool {
        let (Some(histories), Some(request)) = (self.histories.clone(), self.request.clone())
        else {
            return false;
        };
        let Some(id) = self.chosen().map(|e| e.id) else { return false };
        let removed = histories.remove(request.source, id);
        self.refresh();
        removed
    }

    /// Clear History asked: the footer asks first (nothing to clear: nothing asked).
    pub fn ask_clear(&mut self) -> bool {
        if self.entries.as_ref().is_none_or(Vec::is_empty) {
            return false;
        }
        self.clearing = Some(false);
        true
    }

    /// The footer asks whether to clear the history.
    pub fn asking_clear(&self) -> bool {
        self.clearing.is_some()
    }

    /// The question answered: the source's whole history deleted (`yes`, its file too) or
    /// kept.
    pub fn answer_clear(&mut self, yes: bool) -> bool {
        if self.clearing.take().is_none() {
            return false;
        }
        if !yes {
            return true;
        }
        let (Some(histories), Some(request)) = (self.histories.clone(), self.request.clone())
        else {
            return false;
        };
        let cleared = histories.clear(request.source);
        self.refresh();
        cleared
    }

    /// Entry `id` chosen (the tests', the snapshots').
    pub fn choose_entry(&mut self, id: HistoryId) -> bool {
        match self.shown().iter().position(|e| e.id == id) {
            Some(at) => {
                self.selected = at;
                self.keep_in_view();
                true
            }
            None => false,
        }
    }

    /// Its parts (the list's scrollbar, the search), the topmost first, with their state of
    /// use. The search has the keys the whole time (while Clear History asks, the question
    /// takes them first), its editing ones its own, the list's (↑ ↓, ↵, ⌦ at its end) the
    /// view's; what's shown follows what it changed.
    fn with_controls<R>(
        &mut self,
        f: impl FnOnce(&mut Controls, &mut [&mut dyn Control]) -> R,
    ) -> R {
        let mut edited = false;
        let mut list = Thumb { bar: &mut self.bar, offset: &mut self.scroll };
        let mut query = SearchPart { field: &mut self.query, edited: &mut edited };
        let mut parts: [&mut dyn Control; 2] = [&mut list, &mut query];
        self.controls.focus(&mut parts, Some(SEARCH));
        let answer = f(&mut self.controls, &mut parts);
        if edited {
            self.refilter();
        }
        answer
    }

    fn hit(&self, p: Point) -> Option<Hit> {
        self.hits.iter().rev().find(|(r, _)| r.contains(p)).map(|(_, h)| *h)
    }

    /// An entry's second line: when, how long, its rows, where.
    fn detail(&self, e: &HistoryEntry) -> String {
        let mut parts = Vec::new();
        if let Some(runtime) = &self.runtime {
            parts.push(runtime.time_text(e.at_ms));
        }
        if let Some(ms) = e.duration_ms {
            parts.push(crate::runner::millis(std::time::Duration::from_millis(ms)));
        }
        match (e.outcome, e.rows) {
            (Outcome::Ok, Some(rows)) => {
                parts.push(i18n::tr!("console.history_rows", count = rows))
            }
            (Outcome::Failed, _) => parts.push(t("console.history_failed")),
            (Outcome::Cancelled, _) => parts.push(t("console.history_cancelled")),
            _ => {}
        }
        if let Some(place) = e.place() {
            parts.push(place);
        }
        parts.join(" · ")
    }
}

impl HistoryView {
    /// The footer asking whether to clear the history: what's lost on the left, "Cancel"
    /// and "Clear History" (in the danger color) on the right, the keys' button ringed.
    fn paint_clear_question(&mut self, pen: &mut Pen<'_, '_>, row: Rect, on_yes: bool) {
        let ds = pen.ds;
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        let cancel = t("dialog.cancel");
        let yes = t("console.history_clear_yes");
        let bw = ds::primary_width(pen.text, ds, &[&cancel, &yes]);
        let y = Rect::new((row.max_x() - bw, row.min_y()), (bw, row.size.height));
        let n = Rect::new((y.min_x() - px(BUTTON_GAP) - bw, row.min_y()), (bw, row.size.height));
        ds::secondary_button(pen, (n, &cancel), (true, self.hover == Some(Hit::ClearNo)));
        ds::danger_button(pen, (y, &yes), (true, self.hover == Some(Hit::ClearYes)));
        self.hits.push((n, Hit::ClearNo));
        self.hits.push((y, Hit::ClearYes));
        ds::focus_ring((pen.layer, ds), if on_yes { y } else { n }, px(radius::MD));
        let count = self.entries.as_ref().map_or(0, Vec::len);
        let source = self.request.as_ref().map_or("", |r| r.source_name.as_str());
        let message = i18n::tr!("console.history_clear_ask", count = count, source = source);
        let font = ds.ui_font(type_scale::FIELD);
        let shown = ds::ellipsize(
            pen.text,
            (&message, &font),
            (n.min_x() - px(QUESTION_GAP) - row.min_x()).max(0.0),
        );
        let shaped = pen.text.shape_line(&shown, &font);
        draw_text(
            pen.layer,
            (
                &shaped,
                (row.min_x().round(), ds::optical_baseline(row.min_y(), row.size.height, &font)),
                p.text,
            ),
        );
    }
}

/// The icon and color of how a run ended.
fn outcome_icon(outcome: Outcome, p: &ui_components::Palette) -> (&'static str, kernel::Rgba) {
    match outcome {
        Outcome::Ok => ("check", p.vcs_added),
        Outcome::Failed => ("circle-alert", p.danger),
        Outcome::Cancelled => ("stop", p.warning),
    }
}

impl Viewer for HistoryView {
    fn text_editing(&self) -> Option<&dyn ui_components::TextEditing> {
        Some(self)
    }

    fn text_editing_mut(&mut self) -> Option<&mut dyn ui_components::TextEditing> {
        Some(self)
    }

    fn modal(&self) -> Option<&dyn ui_components::ModalView> {
        Some(self)
    }

    fn set_data(&mut self, data: &dyn std::any::Any) {
        let Some(request) = data.downcast_ref::<HistoryRequest>() else { return };
        let consoles = crate::consoles::consoles(request.project);
        self.histories = consoles.as_ref().map(|c| c.history());
        self.runtime = consoles.as_ref().map(|c| c.runtime());
        self.request = Some(request.clone());
        self.entries = None;
        self.seen = None;
        self.shown_for = None;
        self.refresh();
        // The search has the keys from now (its selection the copy's).
        self.controls = Controls::sticky();
        self.with_controls(|_, _| ());
    }

    fn poll(&mut self) -> bool {
        self.refresh()
    }

    fn paint(&mut self, mut ctx: ViewerPaint<'_>) {
        self.paint_view(ctx.lend());
        ui_components::Frames {
            loading: ui_components::Upkeep::working(self),
            ..ui_components::Frames::default()
        }
        .ask(ctx.scene, "query-history");
    }

    fn click(&mut self, p: Point) -> Option<ViewerAction> {
        // The question in the footer: only its buttons answer.
        if self.clearing.is_some() {
            match self.hit(p) {
                Some(Hit::ClearYes) => {
                    self.answer_clear(true);
                }
                Some(Hit::ClearNo) => {
                    self.answer_clear(false);
                }
                _ => {}
            }
            return None;
        }
        if self.with_controls(|c, parts| c.press(parts, p, 1)).is_some() {
            return None;
        }
        match self.hit(p) {
            Some(Hit::Row(k)) => self.selected = k,
            Some(Hit::Insert) => {
                self.choose(Pick::Insert);
            }
            Some(Hit::Run) => {
                self.choose(Pick::Run);
            }
            Some(Hit::Delete) => {
                self.delete();
            }
            Some(Hit::Clear) => {
                self.ask_clear();
            }
            Some(Hit::ClearYes | Hit::ClearNo) | None => {}
        }
        self.action.take()
    }

    /// The statement its menu was opened on (the one chosen: plan 108).
    fn menu_targets(&self) -> Vec<workbench_model::Target> {
        let query =
            |e: &HistoryEntry| crate::targets::target(crate::targets::QUERY, e.id.to_string());
        self.chosen().map(query).into_iter().collect()
    }

    fn context_menu(&mut self, p: Point) -> Option<Vec<ViewMenuEntry>> {
        if self.clearing.is_some() {
            return None;
        }
        let Some(Hit::Row(k)) = self.hit(p) else { return None };
        self.selected = k;
        Some(vec![
            ViewMenuEntry::item("insert", t("console.history_insert")).with_icon("file-pen"),
            ViewMenuEntry::item("run", t("console.history_run")).with_icon("play"),
            ViewMenuEntry::item("copy", t("console.history_copy")).with_icon("copy"),
            ViewMenuEntry::Separator,
            ViewMenuEntry::item("delete", t("console.history_delete")).with_icon("trash"),
            ViewMenuEntry::item("clear", t("console.history_clear")),
        ])
    }

    fn drag(&mut self, p: Point) -> bool {
        self.with_controls(|c, parts| c.drag(parts, p)).is_some()
    }

    fn release(&mut self) -> bool {
        self.with_controls(|c, parts| c.release(parts)).is_some_and(|(_, changed)| changed)
    }

    fn hover(&mut self, p: Point) -> bool {
        let hover = self
            .hit(p)
            .filter(|h| self.clearing.is_none() || matches!(h, Hit::ClearYes | Hit::ClearNo));
        let changed = hover != self.hover;
        self.hover = hover;
        changed | self.with_controls(|c, parts| c.hover(parts, Some(p)))
    }

    fn scroll(&mut self, _dx: f32, dy: f32) -> bool {
        if self.clearing.is_some() {
            return false;
        }
        let before = self.scroll;
        self.scroll = (self.scroll + dy).clamp(0.0, self.max_scroll);
        before != self.scroll
    }

    fn command(&mut self, id: &str) -> bool {
        match id {
            "insert" => self.choose(Pick::Insert),
            "run" => self.choose(Pick::Run),
            "delete" => self.delete(),
            "clear" => self.ask_clear(),
            "copy" => {
                let Some(text) = self.chosen().map(|e| e.text.clone()) else { return false };
                self.action =
                    Some(ViewerAction::Request(ui_components::AppRequest::CopyText(text)));
                true
            }
            id if id.starts_with("search:") => {
                self.set_query(&id["search:".len()..]);
                true
            }
            // The search's edit commands (⌘A, ⌘Z, ⇧⌘Z, ⌘X).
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

mod capabilities;
#[cfg(test)]
#[path = "../../tests/unit/views/history_view.rs"]
mod tests;
