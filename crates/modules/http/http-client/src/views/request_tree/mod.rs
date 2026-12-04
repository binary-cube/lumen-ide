//! The tree of collections and requests (plan 77l), as the HTTP window shows the whole
//! project's and a collection's tab shows its own: folders (collections, sub-collections:
//! only organization, as the database window's) and their requests, searched, walked with
//! the keys, its footer telling which.
//!
//! As in the project's tree, a new collection is named on a row of its own where it goes,
//! a rename on the folder's row: Enter (or the keyboard going elsewhere, a click away) keeps
//! the name, Esc gives it up. Nothing opens by itself: a collection made is just there, a
//! request made is selected (and, where the tree asks for it, opened beside it). Renames go
//! through the app (its tabs follow); what's made, copied, moved or removed is written on a
//! worker, then the list read again at once (not only when the disk's watch tells).

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::Arc;

use i18n::t;
use kernel::{Point, Rect, Rgba};
use render_api::Quad;
use text_layout::Font;
use ui_components::control::{Control, Press};
use ui_components::ds::{self, ButtonKind, ButtonSpec, Ctx};
use ui_components::row_keys;
use ui_components::search_field::SearchField;
use ui_components::tools::panel::KeyReach;
use ui_components::tree::{self as tree_row, TreeList};
use ui_components::{
    EdgeScrollbar, ViewMenuEntry, ViewerAction, ViewerCursor, ViewerKey, ViewerPaint, WithHost,
};
use ui_kit::{TextInput, centered_baseline, draw_icon, draw_text};
use workbench_model::{ProjectQueries, WorkbenchHost};

use crate::application::request_listing::{ListingMessage, Made, RequestListing};
use crate::collections::{self, Listing, NameFor, Row, Slot};
use reactive::Handoff;

mod changes;
mod input;
mod menus;
mod paint;

/// The worker the list is read on.
pub use crate::application::request_listing::POOL as THREAD;
const ROW_HEIGHT: f32 = 26.0;
const INDENT: f32 = 16.0;
const PADDING: f32 = 12.0;
const FIELD_TOP: f32 = 8.0;
const FIELD_HEIGHT: f32 = 30.0;
const LIST_TOP: f32 = FIELD_TOP + FIELD_HEIGHT + 6.0;
const FOOTER: f32 = 36.0;
/// A button beside the search (a new request, a new collection).
const BUTTON: f32 = ds::button_size::ROOMY;
/// The edit command choosing a whole field (it changes nothing found).
const SELECT_ALL: &str = "select_all";

/// A new request, as written at a file's end.
pub const TEMPLATE: &str = "### A request\nGET https://example.com\nAccept: application/json\n";

/// A request chosen in the tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Opened {
    /// Its file (absolute) and its place in it.
    pub file: PathBuf,
    pub index: usize,
    pub label: String,
    /// The collection it's in (relative: see [`collections::collection_of`]).
    pub collection: String,
}

/// What the tree asks of whoever shows it.
#[derive(Debug)]
pub enum TreeAction {
    /// What a view asks (a file opened, work for the host).
    View(ViewerAction),
    /// A request chosen (a click, ↵).
    Open(Opened),
    /// A collection opened (a double click, its menu): its folder, relative.
    OpenCollection(String),
    /// Another client's collection to import (its file picked), one from a cURL command on
    /// the clipboard.
    Import,
    ImportCurl,
}

/// A button beside the search.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Button {
    NewRequest,
    NewCollection,
    Environments,
    Import,
}

impl Button {
    const ALL: [Self; 4] =
        [Self::NewRequest, Self::NewCollection, Self::Environments, Self::Import];

    fn icon(self) -> &'static str {
        match self {
            Self::NewRequest => "plus",
            Self::NewCollection => "folder-plus",
            Self::Environments => "file-json",
            Self::Import => "download",
        }
    }

    fn tooltip(self) -> String {
        t(match self {
            Self::NewRequest => "http.new_request",
            Self::NewCollection => "http.new_collection",
            Self::Environments => "http.edit_environments",
            Self::Import => "http.import_collection",
        })
    }
}

/// What a name typed on a row is for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Naming {
    /// A new collection in folder `parent` (relative).
    NewCollection { parent: String },
    /// Collection `path` renamed.
    Rename { path: String },
}

#[derive(Default)]
pub struct RequestTree {
    /// The folder it shows (`""`: the whole project).
    within: String,
    /// Buttons beside the search (a collection's tab has no header of its own).
    buttons: bool,
    /// A request made is opened too (the tab opens it beside the tree).
    open_made: bool,
    project: Option<kernel::ProjectId>,
    /// What it lists (its model): read again when the project's files changed or it wrote
    /// something; what it made, found once read.
    work: reactive::Store<RequestListing>,
    listed_seen: reactive::Seen,
    found_seen: reactive::Seen,
    wrote_seen: reactive::Seen,
    switched_seen: reactive::Seen,
    collapsed: BTreeSet<String>,
    /// The search (the app's search field: ×, ⌘A, a drag selecting), typed in while
    /// `typing` (its caret only then, and only while the tree has the keys).
    filter: SearchField,
    typing: bool,
    /// A press in the search holds the pointer: the moves select.
    selecting: bool,
    rows: Vec<Row>,
    slots: Vec<Slot>,
    scroll: f32,
    scale: f32,
    field: Rect,
    list: Rect,
    buttons_at: Vec<(Rect, Button)>,
    hover: Option<usize>,
    hover_button: Option<Button>,
    bar: EdgeScrollbar,
    action: Option<TreeAction>,
    /// The row pressed (where, on its arrow, a double click); dragged once it moved: where.
    pressed: Option<(usize, Point, bool, bool)>,
    dragged_to: Option<Point>,
    pub(crate) naming: Option<(Naming, TextInput)>,
    pub(crate) naming_error: bool,
    naming_field: Rect,
    /// The row the keys are on, and the request open beside it (lit).
    selected: Option<usize>,
    current: Option<(PathBuf, usize)>,
    /// The row its menu is for (`None`: the empty area's).
    menu_row: Option<usize>,
}

impl std::fmt::Debug for RequestTree {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RequestTree")
            .field("within", &self.within)
            .field("rows", &self.rows.len())
            .finish_non_exhaustive()
    }
}

impl RequestTree {
    /// The whole project's tree.
    pub fn project() -> Self {
        Self { scale: 1.0, ..Self::default() }
    }

    /// Collection `within`'s tree: its own buttons, a request made opened beside it.
    pub fn collection(within: &str) -> Self {
        Self { within: within.to_owned(), buttons: true, open_made: true, ..Self::project() }
    }

    pub fn within(&self) -> &str {
        &self.within
    }

    /// The project shown (another: read again from nothing).
    pub fn set_project(
        &mut self,
        queries: Option<Arc<dyn ProjectQueries>>,
        project: Option<kernel::ProjectId>,
    ) {
        self.work.send(ListingMessage::Project(queries));
        self.work.drain();
        self.follow_switch();
        self.project = project;
    }

    pub fn root(&self) -> Option<PathBuf> {
        self.work.model().queries().map(|q| q.root())
    }

    /// Where the project's queries asked again go (its listing's model: read from any
    /// thread, followed at the next poll).
    pub(crate) fn fresh_queries(&self) -> reactive::Inbox<ListingMessage> {
        self.work.inbox()
    }

    /// Another project shown: the folds of the one before go.
    fn follow_switch(&mut self) {
        if self.switched_seen.changed(self.work.model().switched.stamp()) {
            self.collapsed.clear();
            self.filtered();
        }
    }

    pub fn queries(&self) -> Option<Arc<dyn ProjectQueries>> {
        self.work.model().queries().cloned()
    }

    pub fn project_id(&self) -> Option<kernel::ProjectId> {
        self.project
    }

    /// The request open beside it (lit in the tree).
    pub fn set_current(&mut self, current: Option<(PathBuf, usize)>) {
        self.current = current;
    }

    /// The listing read last.
    fn listing(&self) -> &Arc<Listing> {
        self.work.model().listing.get()
    }

    /// Read again if the project's files changed since or it wrote something (on a worker,
    /// one read at a time); what was read taken: `true` if something was.
    fn take_read(&mut self) -> bool {
        self.work.send(ListingMessage::Look);
        self.work.drain();
        self.follow_switch();
        if !self.listed_seen.changed(self.work.model().listing.stamp()) {
            return false;
        }
        self.filtered();
        // What it made: found, selected (a request opened, where asked).
        let made = if self.found_seen.changed(self.work.model().found.stamp()) {
            self.work.model().found.get().as_ref().and_then(Handoff::take)
        } else {
            None
        };
        if let Some(made) = made {
            let at = self.rows.iter().position(|r| match (r, &made) {
                (Row::Request { file, request, .. }, Made::Request(path, index)) => {
                    self.listing().files.get(*file).is_some_and(|f| f.path == *path)
                        && request == index
                }
                (Row::Folder { path, .. }, Made::Folder(made)) => path == made,
                _ => false,
            });
            if let Some(at) = at {
                self.selected = Some(at);
                self.reveal(at);
                if self.open_made && matches!(made, Made::Request(..)) {
                    self.activate(at, false, false);
                }
            }
        }
        true
    }

    fn filtered(&mut self) {
        self.rows =
            collections::rows(self.listing(), &self.collapsed, (self.filter.text(), &self.within));
        self.hover = None;
        self.selected = self.selected.filter(|i| *i < self.rows.len());
        self.lay_slots();
    }

    fn lay_slots(&mut self) {
        let within = self.within.as_str();
        let naming = self.naming.as_ref().map(|(n, _)| match n {
            Naming::NewCollection { parent } if parent == within || parent.is_empty() => {
                NameFor::Top
            }
            Naming::NewCollection { parent } => NameFor::In(parent),
            Naming::Rename { path } => NameFor::Folder(path),
        });
        self.slots = collections::slots(&self.rows, naming);
    }

    fn slot_of(&self, row: usize) -> Option<usize> {
        self.slots.iter().position(|s| *s == Slot::Row(row))
    }

    /// A key on the rows (the shared `row_keys`): ↑ ↓ Home End Page Up / Down move, → opens
    /// a folder (or goes in), ← closes it (or goes up).
    fn row_key(&mut self, key: ViewerKey) {
        use ui_components::row_keys::{self, At, Step};
        let page = (self.list.size.height / self.row_h()).floor().max(1.0) as usize;
        let at = At { current: self.selected, page };
        let last = self.rows.len().checked_sub(1);
        let own = match (key, self.selected) {
            // From nowhere, ↑ goes to the last row; → on a request, to the row below (its own
            // ways, kept).
            (ViewerKey::Up, None) => last,
            (ViewerKey::Right, Some(i))
                if matches!(self.rows.get(i), Some(Row::Request { .. })) =>
            {
                last.map(|l| (i + 1).min(l))
            }
            _ => None,
        };
        if let Some(i) = own {
            self.selected = Some(i);
            self.reveal(i);
            return;
        }
        let Some(step) = row_keys::step(key, at, &Shown(&self.rows)) else { return };
        match step {
            Step::Select(i) => self.selected = Some(i),
            Step::Unfold(i) | Step::Fold(i) => {
                let Some(Row::Folder { path, .. }) = self.rows.get(i).cloned() else { return };
                self.toggle(&path);
                // Its rows made again: the folder chosen still.
                self.selected = self
                    .rows
                    .iter()
                    .position(|r| matches!(r, Row::Folder { path: p, .. } if *p == path));
            }
            Step::Open(i) => self.activate(i, false, false),
        }
        if let Some(i) = self.selected {
            self.reveal(i);
        }
    }

    fn reveal(&mut self, row: usize) {
        let Some(slot) = self.slot_of(row) else { return };
        let h = self.row_h();
        let room = (self.list.size.height - self.px(12.0)).max(h);
        self.scroll = row_keys::scrolled_to((slot as f32 * h, h), (self.scroll, room, f32::MAX));
    }

    /// Row `i` chosen: a folder opened or closed (a double click: the collection opened), a
    /// request asked for.
    fn activate(&mut self, i: usize, on_arrow: bool, double: bool) {
        let Some(row) = self.rows.get(i).cloned() else { return };
        match row {
            Row::Folder { path, .. } if double && !on_arrow => {
                self.action = Some(TreeAction::OpenCollection(collections::collection_of(&path)));
            }
            Row::Folder { path, .. } => self.toggle(&path),
            Row::Request { file, request, .. } => {
                let (Some(root), Some(listed)) = (self.root(), self.listing().files.get(file))
                else {
                    return;
                };
                let Some(r) = listed.requests.get(request) else { return };
                self.action = Some(TreeAction::Open(Opened {
                    file: root.join(&listed.path),
                    index: request,
                    label: r.label.clone(),
                    collection: collections::collection_of(listed.folder()),
                }));
            }
        }
    }

    fn toggle(&mut self, path: &str) {
        let key = collections::collapse_key(path);
        if !self.collapsed.remove(&key) {
            self.collapsed.insert(key);
        }
        self.filtered();
    }

    fn row_h(&self) -> f32 {
        self.px(ROW_HEIGHT)
    }

    fn px(&self, v: f32) -> f32 {
        (v * self.scale).round()
    }

    /// The folder row `row` is in (a folder: itself), relative.
    fn folder_of(&self, row: Option<usize>) -> String {
        match row.and_then(|i| self.rows.get(i)) {
            Some(Row::Folder { path, .. }) => path.clone(),
            Some(Row::Request { file, .. }) => {
                self.listing().files.get(*file).map(|f| f.folder().to_owned()).unwrap_or_default()
            }
            None => self.within.clone(),
        }
    }

    // What it does as a view: painted, pressed, keyed.

    pub fn poll(&mut self) -> bool {
        // What was read taken first: something it wrote meanwhile is read again now (not
        // at the next paint, which may not come).
        self.take_read()
    }

    pub fn frame_deadline(&self) -> Option<std::time::Instant> {
        self.bar.next_frame()
    }

    pub fn scroll(&mut self, dy: f32) -> bool {
        let before = self.scroll;
        self.scroll = (self.scroll + dy).max(0.0);
        self.scroll != before
    }

    pub fn take_action(&mut self) -> Option<TreeAction> {
        self.action.take()
    }

    /// It wrote something since this was last asked (its owner then asks for fresher
    /// project data).
    pub fn wrote_since(&mut self) -> bool {
        self.work.drain();
        self.wrote_seen.changed(self.work.model().wrote.stamp())
    }

    /// Read again at the next poll (something changed it from outside: an import).
    pub fn refresh(&self) {
        self.work.inbox().send(ListingMessage::Stale);
    }
}

/// The rows shown, as the keys see them.
struct Shown<'a>(&'a [Row]);

impl row_keys::Rows for Shown<'_> {
    fn len(&self) -> usize {
        self.0.len()
    }

    fn depth(&self, i: usize) -> usize {
        self.0.get(i).map_or(0, |r| usize::from(r.depth()))
    }

    fn folder(&self, i: usize) -> Option<bool> {
        match self.0.get(i)? {
            Row::Folder { expanded, .. } => Some(*expanded),
            Row::Request { .. } => None,
        }
    }

    fn name(&self, _: usize) -> &str {
        ""
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/views/request_tree.rs"]
mod tests;
