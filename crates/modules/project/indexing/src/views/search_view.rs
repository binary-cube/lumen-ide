//! "Search in Project" as this module's view, over the window (a modal the app opens with
//! ⌘⇧F): the panel (`search_panel`), searched through the project's queries (its text and
//! its folders), with semantic search's model. A result opens at its line, a
//! folder shows in the tree; the searches after which something was opened are kept per
//! project (by its identity), for the next time. What it searched and found, and every
//! occurrence being found, is its model ([`Search`]); the view keeps the panel.

mod actions;
mod process_wide;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use kernel::sync::Locked;
use workbench_model::PerProject;

use kernel::Point;
use reactive::{Seen, Store};
use ui_components::control::{Control, Controls, NOWHERE};
use ui_components::tools::panel::KeyReach;
use ui_components::{
    AppRequest, Painter, Viewer, ViewerAction, ViewerCursor, ViewerKey, ViewerKind, ViewerPaint,
    ViewerProvider,
};
use workbench_model::ProjectQueries;

use crate::application::search::{Search, SearchMessage};
use crate::semantic::{SearchMode, SemanticSearch};
use crate::views::search_panel::{ProjectSearch, ProjectSearchAction, SUGGESTIONS, focus_line};
use indexing_domain::exact::Found;
use indexing_domain::patterns::{files_named, looks_like_glob, readable_error};
use indexing_domain::search::Asked;

mod panel_part;

use panel_part::{Ask, PanelPart};

/// The extension of the view (the app opens it over the window).
pub const SEARCH_VIEW: &str = "view-project-search";

/// What the view is opened with: the project (its identity), its queries, semantic search's
/// model, the editor's selection (on one line) to search for and the folder to search in
/// (relative to the project; a folder's "Find in Files…").
#[derive(Clone)]
pub struct SearchData {
    pub project: kernel::ProjectId,
    pub queries: Arc<dyn ProjectQueries>,
    pub semantic: Option<Arc<dyn SemanticSearch>>,
    pub selection: Option<String>,
    pub folder: Option<String>,
    /// Opened to replace (its row shown).
    pub replace: bool,
}

impl std::fmt::Debug for SearchData {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SearchData")
            .field("root", &self.queries.root())
            .field("selection", &self.selection)
            .field("folder", &self.folder)
            .finish_non_exhaustive()
    }
}

/// What a project's searches remember, for every window's search of it: its recent
/// searches, the files' mask last used (the search opens with it again), the folders
/// searched in last (newest first: the folder's field suggests them while it's empty).
/// Held by the project's index, gone with it; only the UI thread reads or writes it.
#[derive(Debug, Default)]
pub(crate) struct SearchMemory {
    recent: Mutex<Vec<String>>,
    mask: Mutex<String>,
    folders: Mutex<Vec<String>>,
}

/// Project `id`'s search memory, made as its index opens (the index holds it).
pub(crate) fn memory_for(id: kernel::ProjectId) -> Arc<SearchMemory> {
    let memory = Arc::new(SearchMemory::default());
    process_wide::MEMORY.insert(id, &memory);
    memory
}

/// Project `id`'s search memory, while it's open.
fn memory(id: kernel::ProjectId) -> Option<Arc<SearchMemory>> {
    process_wide::MEMORY.get(id)
}

/// The recent folders kept at most.
const RECENT_FOLDERS: usize = 6;

/// `folder` (relative, without the trailing `/`) first among `recent`, once, at most
/// [`RECENT_FOLDERS`].
fn keep_folder(recent: &mut Vec<String>, folder: &str) {
    recent.retain(|f| f != folder);
    recent.insert(0, folder.to_owned());
    recent.truncate(RECENT_FOLDERS);
}

/// What the folder's field suggests: with nothing typed, the recent folders first, then
/// the others (each once); at most `limit`.
fn with_recent(
    (typed, recent): (&str, &[String]),
    completed: Vec<String>,
    limit: usize,
) -> Vec<String> {
    if !typed.trim().trim_matches('/').is_empty() {
        return completed;
    }
    let mut out: Vec<String> = recent.iter().take(limit).cloned().collect();
    for folder in completed {
        if out.len() == limit {
            break;
        }
        if !out.contains(&folder) {
            out.push(folder);
        }
    }
    out
}

#[derive(Debug)]
pub(crate) struct SearchProvider;

impl ViewerProvider for SearchProvider {
    fn id(&self) -> &'static str {
        "indexing.search"
    }

    fn kind(&self, path: &Path) -> Option<ViewerKind> {
        path.extension().is_some_and(|e| e == SEARCH_VIEW).then_some(ViewerKind::Replace)
    }

    fn open(&self, _path: &Path) -> std::io::Result<Box<dyn Viewer>> {
        Ok(Box::new(SearchView::default()))
    }
}

#[derive(Default)]
pub(crate) struct SearchView {
    panel: ProjectSearch,
    /// Its controls' state of use (see [`SearchView::with_controls`]).
    controls: Controls,
    /// What the panel asked of the view at its last press, key or text.
    ask: Option<Ask>,
    data: Option<SearchData>,
    /// The mode shown last (a change redraws: the model downloading…).
    mode: SearchMode,
    action: Option<ViewerAction>,
    /// A result or a folder opened, or given up: the app closes it.
    done: bool,
    scale: f32,
    /// What was searched and found, every occurrence being found ([`Search`]).
    search: Store<Search>,
    /// What the panel shows of the model: its results, its state, how many lines found.
    seen: Shown,
}

/// What the panel was given of the model, by its stamps.
#[derive(Debug, Default)]
struct Shown {
    results: Seen,
    exact: Seen,
    found: Seen,
    lines: usize,
}

/// The drains a change takes at most: a job run at once (a runner of the caller's) has its
/// answer applied at the second.
const SETTLE_PASSES: usize = 2;

impl std::fmt::Debug for SearchView {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SearchView").field("data", &self.data).finish_non_exhaustive()
    }
}

/// A line found, as a result's row: the file, the line (and its text as what it shows).
fn hit_of(found: &Found) -> text_search::Hit {
    let line = found.line.line;
    text_search::Hit {
        path: found.path.clone(),
        start_line: line,
        end_line: line,
        preview: found.line.text.clone(),
        score: 0.0,
    }
}

impl SearchView {
    /// Its controls (the panel: its fields, its rows, its scrollbar), the topmost first,
    /// with their state of use; what the panel asked is answered after.
    fn with_controls<R>(
        &mut self,
        f: impl FnOnce(&mut Controls, &mut [&mut dyn Control]) -> R,
    ) -> R {
        let mut panel = PanelPart { panel: &mut self.panel, scale: self.scale, ask: &mut self.ask };
        let mut parts: [&mut dyn Control; 1] = [&mut panel];
        let answer = f(&mut self.controls, &mut parts);
        if let Some(ask) = self.ask.take() {
            self.answer(ask);
        }
        answer
    }

    /// What the panel asked: an action, a field's caret, a search again, the folders.
    fn answer(&mut self, ask: Ask) {
        match ask {
            Ask::Act(action) => self.act(action),
            Ask::Field(action, p) => {
                self.act(action);
                if self.panel.place_caret(p) {
                    self.typed();
                }
            }
            Ask::Typed => self.typed(),
            Ask::Suggest => self.suggest(),
        }
    }

    fn root(&self) -> Option<PathBuf> {
        self.data.as_ref().map(|d| d.queries.root())
    }

    fn mode(&self) -> SearchMode {
        self.data
            .as_ref()
            .and_then(|d| d.semantic.as_ref())
            .map_or(SearchMode::Lexical, |s| s.mode())
    }

    /// `message` to the model, applied now (and what it answered at once), shown.
    fn tell(&mut self, message: SearchMessage) {
        self.search.send(message);
        self.settle();
    }

    /// What came to the model applied, and shown by the panel: whether anything changed.
    fn settle(&mut self) -> bool {
        let mut changed = false;
        for _ in 0..SETTLE_PASSES {
            if !self.search.drain().changed {
                break;
            }
            changed = true;
        }
        self.show() | changed
    }

    /// What the model holds given to the panel, only what changed since it last was.
    fn show(&mut self) -> bool {
        let m = self.search.model();
        let mut changed = false;
        if self.seen.results.changed(m.results.stamp())
            && let Some(searched) = m.results.get()
        {
            self.panel.set_results(searched.results.clone());
            self.panel.set_named(searched.named.clone(), searched.folders.clone());
            changed = true;
        }
        if self.seen.found.changed(m.found.stamp()) {
            let found = m.found.get();
            if found.len() < self.seen.lines {
                self.seen.lines = 0;
            }
            if found.len() > self.seen.lines {
                self.panel.append_results(found[self.seen.lines..].iter().map(hit_of).collect());
                self.seen.lines = found.len();
            }
            changed = true;
        }
        if self.seen.exact.changed(m.exact.stamp()) {
            let state = *m.exact.get();
            self.panel.set_exact(state);
            // Replaced only once every occurrence is known (all of them, not the first).
            let can = state.is_some_and(|s| s.done && !s.capped) && !m.found.get().is_empty();
            self.panel.set_can_replace(can && self.panel.replace_open());
            changed = true;
        }
        changed
    }

    /// Every occurrence of the field's text, as its options say: in the background (the
    /// lines come by `poll`); what isn't a pattern is said instead.
    fn refresh_exact(&mut self) {
        let Some(queries) = self.data.as_ref().map(|d| Arc::clone(&d.queries)) else { return };
        self.panel.set_can_replace(false);
        self.panel.set_named(Vec::new(), Vec::new());
        self.panel.set_results(Vec::new());
        let options = self.panel.options;
        let query = document::SearchQuery {
            pattern: self.panel.input.text().to_owned(),
            regex: options.regex,
            case_sensitive: options.case,
            whole_word: options.word,
        };
        match document::Matcher::new(&query) {
            // Not a pattern, but a file name's (`*.png`, `src/*.php`): the files named so.
            Err(_) if options.regex && looks_like_glob(&query.pattern) => {
                self.tell(SearchMessage::Clear);
                self.panel.set_error(None);
                let files = files_named(&queries.file_list(), query.pattern.trim());
                self.panel.set_listed(files);
            }
            Err(error) => {
                self.tell(SearchMessage::Clear);
                self.panel.set_error(Some(readable_error(&error.to_string())));
            }
            Ok(None) => {
                self.tell(SearchMessage::Clear);
                self.panel.set_error(None);
            }
            Ok(Some(matcher)) => {
                self.panel.set_error(None);
                let under = self.panel.scope_prefix().map(|s| s.trim_end_matches('/').to_owned());
                let files = indexing_domain::exact::Files {
                    under,
                    mask: workspace::FileMask::parse(self.panel.mask.text()),
                };
                self.tell(SearchMessage::Exact(matcher, files));
            }
        }
    }

    /// Searches again for the field's text: the files' text, the folders' names (with an
    /// option on, every occurrence instead).
    fn refresh(&mut self) {
        if self.panel.options.exact() || self.panel.replace_open() {
            self.refresh_exact();
            return;
        }
        self.panel.set_error(None);
        let Some(data) = self.data.clone() else { return };
        // A file name's pattern (`*.png`, one word with a `*` or `?`): the files named so.
        let typed = self.panel.input.text().trim().to_owned();
        if looks_like_glob(&typed) && !typed.contains(char::is_whitespace) {
            self.tell(SearchMessage::Clear);
            let files = files_named(&data.queries.file_list(), &typed);
            self.panel.set_listed(files);
            return;
        }
        // Searches keep the semantic model (loaded once, shared by every window).
        let semantic = data.semantic.as_ref();
        if let Some(semantic) = semantic {
            semantic.touch();
        }
        let asked = Asked {
            query: typed,
            // In a folder: only what's in it (the folder itself isn't among what it holds).
            scope: self.panel.scope_prefix(),
            mask: self.panel.mask.text().to_owned(),
            semantic: semantic.is_some_and(|s| s.enabled()),
        };
        // On a worker (the whole text index scored, the paths matched: never at each key on
        // the UI thread), the newest one wins.
        self.tell(SearchMessage::Search(asked));
    }

    /// The folders the one typed goes on to, while it's typed in.
    fn suggest(&mut self) {
        let Some(data) = &self.data else { return };
        if !self.panel.in_scope() {
            self.panel.clear_suggestions();
            return;
        }
        let typed = self.panel.scope.text();
        let completed = data.queries.complete_folder(typed, SUGGESTIONS);
        let recent = memory(data.project).map(|m| m.folders.locked().clone()).unwrap_or_default();
        self.panel.set_suggestions(with_recent((typed, &recent), completed, SUGGESTIONS));
    }

    /// What was typed changed: in the folder's field, its suggestions too; the search again
    /// (not for the replacement: what's found stays). The mask is kept for the project.
    fn typed(&mut self) {
        if self.panel.in_replace() {
            return;
        }
        if let Some(memory) = self.data.as_ref().and_then(|d| memory(d.project)) {
            *memory.mask.locked() = self.panel.mask.text().to_owned();
        }
        if self.panel.in_scope() {
            self.suggest();
        }
        self.refresh();
    }

    /// The panel's recent searches kept as the project's (every window's search).
    fn keep_recent(&self) {
        let Some(memory) = self.data.as_ref().and_then(|d| memory(d.project)) else { return };
        *memory.recent.locked() = self.panel.recent_searches().to_vec();
    }

    /// Keeps the search among the project's recent ones, and its folder among the recent
    /// folders.
    fn remember(&mut self) {
        self.panel.remember();
        self.keep_recent();
        let Some(memory) = self.data.as_ref().and_then(|d| memory(d.project)) else { return };
        if let Some(folder) = self.panel.scope_prefix() {
            keep_folder(&mut memory.folders.locked(), folder.trim_end_matches('/'));
        }
    }
}

impl Viewer for SearchView {
    fn text_editing(&self) -> Option<&dyn ui_components::TextEditing> {
        Some(self)
    }

    fn text_editing_mut(&mut self) -> Option<&mut dyn ui_components::TextEditing> {
        Some(self)
    }

    fn set_data(&mut self, data: &dyn std::any::Any) {
        let Some(data) = data.downcast_ref::<SearchData>() else { return };
        let memory = memory(data.project);
        let kept = memory.as_ref().map(|m| m.recent.locked().clone());
        self.panel.set_recent_searches(kept.unwrap_or_default());
        if let Some(selection) = &data.selection {
            self.panel.input.set_text(selection);
        }
        if let Some(folder) = &data.folder {
            self.panel.set_scope(folder);
        }
        // The mask used last in the project.
        if let Some(mask) = memory.map(|m| m.mask.locked().clone()) {
            self.panel.set_mask(&mask);
        }
        if data.replace {
            // Its row shown; the keyboard stays in the search (what to replace comes first).
            self.panel.set_replace_open(true);
            self.panel.focus_replace(false);
        }
        self.data = Some(data.clone());
        let inbox = self.search.inbox();
        self.tell(SearchMessage::Open(Arc::clone(&data.queries), inbox));
        self.panel.open();
        // The keyboard in the panel from the start (its search's field).
        self.with_controls(|c, parts| c.focus(parts, Some(PANEL)));
        self.mode = self.mode();
        self.refresh();
    }

    /// Over the whole window (it centers itself).
    fn paint(&mut self, mut ctx: ViewerPaint<'_>) {
        self.paint_view(ctx.lend());
        self.frames().ask(ctx.scene, "search");
    }

    /// Outside the panel: nothing (it closes only with esc). A click anywhere but on the
    /// folders suggested or the folder's field closes their list (what it hit still acts).
    fn click(&mut self, p: Point) -> Option<ViewerAction> {
        self.with_controls(|c, parts| c.press(parts, p, 1));
        self.action.take()
    }

    fn hover(&mut self, p: Point) -> bool {
        self.with_controls(|c, parts| c.hover(parts, Some(p)))
    }

    fn drag(&mut self, p: Point) -> bool {
        self.with_controls(|c, parts| c.drag(parts, p)).is_some_and(|(_, moved)| moved)
    }

    fn release(&mut self) -> bool {
        self.with_controls(|c, parts| c.release(parts)).is_some_and(|(_, changed)| changed)
    }

    /// The panel's, over the whole window: with the mouse not moved over it yet (it opened
    /// under a still mouse), the wheel is still its.
    fn scroll(&mut self, dx: f32, dy: f32) -> bool {
        self.with_controls(|c, parts| {
            c.scroll_hovered(parts, (dx, dy)).or_else(|| c.scroll(parts, NOWHERE, (dx, dy)))
        })
        .is_some()
    }

    /// ⌘A in its field; `refresh`: searched again (the index or the model got ready).
    fn command(&mut self, id: &str) -> bool {
        if id == "refresh" {
            self.refresh();
            return true;
        }
        self.with_controls(|c, parts| c.command(parts, id)).is_some()
    }

    /// The model's state changed (downloading, loaded), lines found arrived: a redraw (and
    /// frames while they're being found).
    fn poll(&mut self) -> bool {
        let mode = self.mode();
        let changed = mode != self.mode;
        self.mode = mode;
        // The newest search's results, lines found as they come.
        changed | self.settle()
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

/// The panel's place among the view's controls.
const PANEL: usize = 0;

mod capabilities;
mod paint;
#[cfg(test)]
#[path = "../../tests/unit/views/search_view.rs"]
mod tests;
