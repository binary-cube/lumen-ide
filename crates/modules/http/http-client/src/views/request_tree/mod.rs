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
use kernel::{Point, Rect};
use render_api::Quad;
use ui_components::control::{Control, Press};
use ui_components::ds::{self, ButtonKind, ButtonSpec, Ctx};
use ui_components::list_view::{ListEvent, NewItem, RowIcon};
use ui_components::search_field::SearchField;
use ui_components::tools::panel::KeyReach;
use ui_components::{ViewMenuEntry, ViewerAction, ViewerCursor, ViewerKey, ViewerPaint, WithHost};
use ui_kit::TextInput;
use workbench_model::{ProjectQueries, WorkbenchHost};

use crate::application::request_listing::{ListingMessage, Made, Renamed, RequestListing};
use crate::collections::{self, Listing, Row};
use reactive::Handoff;
use rows::{RowKey, requests};

mod changes;
mod input;
mod menus;
mod paint;
pub(crate) mod rows;

/// The worker the list is read on.
pub use crate::application::request_listing::POOL as THREAD;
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
    /// Chosen with ↵: the editor takes the keys. A click leaves them in the tree, its
    /// arrows going on through the requests.
    pub keys: bool,
}

/// What the tree asks of whoever shows it.
#[derive(Debug)]
pub enum TreeAction {
    /// What a view asks (a file opened, work for the host).
    View(ViewerAction),
    /// Work writing `files` (absolute), run by the host once nothing else writes them (the
    /// request open beside the tree written first).
    Write {
        files: Vec<PathBuf>,
        action: ViewerAction,
    },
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
    /// Folder `path` renamed.
    Rename { path: String },
    /// Request `request` of file `file` (relative) renamed: found again by its block's
    /// fingerprint (`hash`), its name before (`label`) left as it is.
    RenameRequest { file: String, request: usize, hash: u64, label: String },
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
    /// Counts the rows listed again (the shared tree's source generation).
    rows_generation: u64,
    /// The rows as the shared tree shows them: chosen, hovered, scrolled, dragged, a name
    /// typed in its row's field.
    pub(crate) tree: rows::Rows,
    /// The colors the rows are drawn in, as last painted (kept: the rows a fold slides away and
    /// a new collection's row are made outside a paint).
    palette: ui_components::Palette,
    field: Rect,
    list: Rect,
    buttons_at: Vec<(Rect, Button)>,
    hover_button: Option<Button>,
    action: Option<TreeAction>,
    /// The row pressed is a folder: it isn't dragged (only requests move).
    pressed_folder: bool,
    /// The row pressed was pressed twice off its arrow (a folder's double click opens its
    /// collection, not folding it again).
    double: bool,
    /// What the name typed in the tree's field is for.
    pub(crate) naming: Option<Naming>,
    /// The request open beside it (lit).
    current: Option<(PathBuf, usize)>,
    /// The row its menu is for (`None`: the empty area's).
    pub(crate) menu_row: Option<usize>,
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
        Self::default()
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
    pub(super) fn take_read(&mut self) -> bool {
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
                self.select(at);
                if self.open_made && matches!(made, Made::Request(..)) {
                    self.activate(at, true);
                }
            }
        }
        true
    }

    fn filtered(&mut self) {
        self.rows =
            collections::rows(self.listing(), &self.collapsed, (self.filter.text(), &self.within));
        self.rows_generation += 1;
    }

    /// Row `i`'s identity.
    fn key_of(&self, i: usize) -> Option<RowKey> {
        let source = requests!(self);
        (i < self.rows.len()).then(|| ui_components::list_view::ListSource::key(&source, i))
    }

    /// The row chosen (the keys' one), where it is now.
    pub(super) fn chosen_row(&self) -> Option<usize> {
        let chosen = self.tree.0.list().chosen()?;
        let source = requests!(self);
        (0..self.rows.len())
            .find(|&i| ui_components::list_view::ListSource::is_key(&source, i, chosen))
    }

    /// Row `i` chosen and scrolled into view (at the next paint, the rows listed anew laid
    /// out).
    fn select(&mut self, i: usize) {
        let Some(key) = self.key_of(i) else { return };
        let source = requests!(self);
        self.tree.0.reveal(key, &source);
    }

    /// A key on the rows (the shared tree's): ↑ ↓ Home End Page Up / Down move, → opens a
    /// folder (or goes in), ← closes it (or goes up), ↵ chooses.
    fn row_key(&mut self, key: ViewerKey) {
        let last = self.rows.len().checked_sub(1);
        let own = match (key, self.chosen_row()) {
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
            self.tree.0.list_mut().cursor_mut().take_keys();
            self.select(i);
            return;
        }
        let source = requests!(self);
        let event = self.tree.0.key(key, &source);
        self.follow_event(event, true);
    }

    /// What the shared tree did (a click, a key: `keys`): a folder folded, a request opened.
    fn follow_event(&mut self, event: Option<ListEvent<RowKey>>, keys: bool) {
        match event {
            Some(ListEvent::Toggled(RowKey::Folder(path))) => self.toggle(&path),
            Some(ListEvent::Opened(key)) => {
                let source = requests!(self);
                let at = (0..self.rows.len())
                    .find(|&i| ui_components::list_view::ListSource::is_key(&source, i, &key));
                if let Some(i) = at {
                    self.activate(i, keys);
                }
            }
            _ => {}
        }
    }

    /// Row `i` chosen: a folder opened or closed, a request asked for (`keys`: with ↵, the
    /// editor taking the keys).
    fn activate(&mut self, i: usize, keys: bool) {
        let Some(row) = self.rows.get(i).cloned() else { return };
        match row {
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
                    keys,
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
        self.tree.0.frame_deadline()
    }

    pub fn scroll(&mut self, dy: f32) -> bool {
        self.tree.0.list_mut().scroll(dy)
    }

    /// `action` asked as if the tree had (tests of whoever holds it).
    #[cfg(test)]
    pub(crate) fn asked(&mut self, action: TreeAction) {
        self.action = Some(action);
    }

    /// `listing` shown as read (tests of whoever holds it).
    #[cfg(test)]
    pub(crate) fn listed(&mut self, listing: Listing) {
        self.work.send(ListingMessage::Set(listing));
        self.work.drain();
        self.filtered();
    }

    pub fn take_action(&mut self) -> Option<TreeAction> {
        self.action.take()
    }

    /// The files its writes wrote since this was last asked (whoever shows one reads it
    /// again).
    pub fn take_written(&mut self) -> Vec<PathBuf> {
        let written = self.work.model().written.clone();
        if !written.is_empty() {
            self.work.send(ListingMessage::WroteTold);
            self.work.drain();
        }
        written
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

#[cfg(test)]
#[path = "../../../tests/unit/views/request_tree.rs"]
mod tests;
