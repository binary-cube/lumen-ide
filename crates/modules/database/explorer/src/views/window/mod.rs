//! The "Database" tool window: the data sources configured (the project's and every
//! project's) and the data files shown by themselves, as a tree ([`crate::tree`]) whose
//! nodes are read only when opened, through each source's worker (in the background,
//! never on the UI thread). It follows the project's events — the sources listed
//! ([`database::events::DataSourcesChanged`]), a structure changed by a commit
//! ([`database::events::DataChanged`]) — merged in a queue ([`kernel::queue::Coalescing`])
//! and taken at its next poll, never called.
//!
//! Its `+` adds a source: a driver among those registered (the recent ones first), or a
//! data file picked on disk; a double click on a table opens its data (the file's view for
//! a file, the source's own view otherwise); its rows' menus open the structure's modals,
//! copy names, refresh, remove a source. Hidden, it lets go of its reads (asked again when
//! shown); a session it opened closes when idle, as any.

mod actions;
mod data;
mod nodes;
mod paint;

use database::diagram::FileTable;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use database::events::{DataChanged, DataSourcesChanged};
use database::{DataSource, DataSourceId, Scope, TableKind, TableRef};
use kernel::{Point, ProjectId, Rect, Subscription};
use ui_components::control::{Control, Controls};
use ui_components::search_field::SearchField;
use ui_components::{
    AppRequest, KeyReach, PanelButton, PanelContext, ToolPanel, ToolPanelAction, ViewMenuEntry,
    ViewerAction, ViewerCursor, ViewerKey, ViewerPaint,
};
use ui_kit::ListFilter;
use workbench_model::ProjectView;

use crate::application::explorer_feed::{Change, ExplorerFeed, FeedMessage};
use crate::catalog::Listed;
use crate::grid_source::message;
use crate::sessions::Sessions;
use crate::tree::{Group, Link, Need, NodeKey, Part, Row, RowKind, SourceTree, TreeSource, Words};
use crate::worker::Response;

mod menus;
mod schema;
mod sources;
mod tool_panel;

/// The tool window's id (its button, its menu, its commands' view).
pub const TOOL: &str = "database";

/// A row's height (logical pixels).
pub const ROW_HEIGHT: f32 = 28.0;
/// Logical pixels: the filter field's inset, top and height.
pub const PADDING: f32 = 14.0;
pub const FIELD_TOP: f32 = 4.0;
pub const FIELD_HEIGHT: f32 = 34.0;
/// Where the rows start, under the field.
pub const LIST_TOP: f32 = FIELD_TOP + FIELD_HEIGHT + 10.0;

/// The drivers shown first in `+` › Data Source.
const RECENT: usize = 3;

/// What a picked file becomes.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Adding {
    /// A source of this driver.
    Driver(String),
    /// A source of whichever driver opens it.
    Any,
}

/// Opens a source's tree where the caller says (the source, its table, its columns), the
/// table selected: given to the window ([`ToolPanel::set_data`]), e.g. by a snapshot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reveal {
    pub source: DataSourceId,
    pub table: Option<TableRef>,
    pub columns: bool,
}

/// The window (see the module's doc).
pub struct DatabaseWindow {
    project: Option<ProjectId>,
    sessions: Option<Arc<Sessions>>,
    tree: SourceTree,
    rows: Vec<Row>,
    /// The rows' generation: one more each time they're made again.
    generation: u64,
    /// The rows must be made again (something changed).
    stale: bool,
    /// The rows as the shared tree shows them (chosen, hovered, scrolled, sliding), and the
    /// texts every row shares.
    nodes: ui_components::tree_view::TreeView<NodeKey>,
    texts: nodes::NodeTexts,
    /// A press on the rows is held (their release is theirs).
    nodes_held: bool,
    /// The choice and the rows' generation last given to the tree.
    synced: Option<(u64, NodeKey)>,
    /// The filter (the app's search field: ×, ⌘A, ⌘Z).
    filter: SearchField,
    /// Its state of use: the filter has the keys while it has the focus (else the rows).
    controls: Controls,
    selected: Option<NodeKey>,
    waker: kernel::WakeSlot,
    /// What it hears and reads (its model): the project's changes and its sessions' news,
    /// the sources whose session failed, the reads through their workers.
    feed: reactive::Store<ExplorerFeed>,
    subscriptions: Vec<Subscription>,
    action: Option<ToolPanelAction>,
    adding: Option<Adding>,
    /// A structure's modal waiting for its table's structure.
    waiting_schema: Option<(DataSourceId, TableRef, crate::schema::Kind)>,
    schema_answer: Option<crate::schema::Answer>,
    /// Where it was last drawn.
    bounds: Rect,
    field: Rect,
    list: Rect,
    scale: f32,
}

impl std::fmt::Debug for DatabaseWindow {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DatabaseWindow").field("project", &self.project).finish_non_exhaustive()
    }
}

impl Default for DatabaseWindow {
    fn default() -> Self {
        Self::new()
    }
}

/// The rows' words, translated.
pub fn words() -> Words {
    Words {
        loading: i18n::t("datasources.loading"),
        default_database: i18n::t("datasources.default_database"),
        no_databases: i18n::t("database.no_databases"),
        not_configured: i18n::t("datasources.not_configured"),
        no_tables: i18n::t("database.no_tables"),
        tables: i18n::t("datasources.tables"),
        views: i18n::t("datasources.views"),
        columns: i18n::t("datasources.columns"),
        indexes: i18n::t("datasources.indexes"),
        keys: i18n::t("datasources.keys"),
        unique: i18n::t("datasources.unique"),
        global: i18n::t("datasources.global"),
        read_only: i18n::t("database.read_only"),
        open_file: i18n::t("datasources.open_file"),
        rows: |n| i18n::tr!("datasources.rows", count = n),
    }
}

impl DatabaseWindow {
    pub fn new() -> Self {
        Self {
            project: None,
            sessions: None,
            tree: SourceTree::default(),
            rows: Vec::new(),
            generation: 0,
            stale: true,
            nodes: nodes::tree_view(),
            texts: nodes::NodeTexts::default(),
            nodes_held: false,
            synced: None,
            filter: SearchField::new(),
            controls: Controls::default(),
            selected: None,
            waker: kernel::WakeSlot::default(),
            feed: reactive::Store::default(),
            subscriptions: Vec::new(),
            action: None,
            adding: None,
            waiting_schema: None,
            schema_answer: None,
            bounds: Rect::default(),
            field: Rect::default(),
            list: Rect::default(),
            scale: 1.0,
        }
    }

    /// The tree (what the tests read).
    pub fn tree(&self) -> &SourceTree {
        &self.tree
    }

    /// The rows shown now.
    pub fn rows(&mut self) -> &[Row] {
        self.refresh_rows();
        &self.rows
    }

    pub fn selected(&self) -> Option<&NodeKey> {
        self.selected.as_ref()
    }

    /// Tells the user `notification` (a toast of the project's: what the window did, or
    /// why it couldn't).
    fn notify(&self, notification: workbench_model::Notification) {
        if let Some(sessions) = &self.sessions {
            sessions.notify(notification);
        }
    }

    fn wake(&self) -> kernel::Wake {
        self.waker.waker()
    }

    /// The project shown: its sources (read in the background the first time), its events
    /// followed. The same project keeps what's open.
    pub fn set_project(&mut self, project: Option<ProjectId>) {
        if project == self.project && (project.is_none() || self.sessions.is_some()) {
            return;
        }
        self.project = project;
        self.subscriptions.clear();
        self.tree = SourceTree::default();
        self.selected = None;
        self.sessions = project.and_then(crate::sessions::sessions);
        self.feed.set_waker(&Some(self.wake()));
        self.feed.send(FeedMessage::Project(self.sessions.clone(), self.wake()));
        self.feed.drain();
        let Some(sessions) = self.sessions.clone() else {
            self.stale = true;
            return;
        };
        // Told through the model's inbox, on whoever publishes them; the window woken.
        let heard = |change: Change, feed: &reactive::Store<ExplorerFeed>, wake: kernel::Wake| {
            let inbox = feed.inbox();
            move || {
                let _ = inbox.send(FeedMessage::Heard(change.clone()));
                wake();
            }
        };
        let told = heard(Change::Sources, &self.feed, self.wake());
        self.subscriptions.push(sessions.events().subscribe(move |_: &DataSourcesChanged| told()));
        // A console's transaction opened or ended: its source's mark.
        let told = heard(Change::Sources, &self.feed, self.wake());
        self.subscriptions.push(
            sessions.events().subscribe(move |_: &database::events::TransactionChanged| told()),
        );
        // A session opened, closed or failed: its source's mark.
        let (inbox, wake) = (self.feed.inbox(), self.wake());
        self.subscriptions.push(sessions.events().subscribe(
            move |e: &database::events::ConnectionChanged| {
                let said =
                    FeedMessage::Connection { source: e.source, failed: e.failed, open: e.open };
                let _ = inbox.send(said);
                let _ = inbox.send(FeedMessage::Heard(Change::Sources));
                wake();
            },
        ));
        let (inbox, wake) = (self.feed.inbox(), self.wake());
        self.subscriptions.push(sessions.events().subscribe(move |e: &DataChanged| {
            if e.structure {
                let _ = inbox.send(FeedMessage::Heard(Change::Structure(e.source)));
                wake();
            }
        }));
        sessions.catalog().ensure_loaded();
        self.feed.send(FeedMessage::Heard(Change::Sources));
    }

    /// Opens `key` (what it needs read is asked).
    pub fn expand(&mut self, key: &NodeKey) {
        if let Some(need) = self.tree.expand(key) {
            self.ask(vec![need]);
        }
        self.stale = true;
    }

    fn toggle(&mut self, key: &NodeKey) {
        if let Some(need) = self.tree.toggle(key) {
            self.ask(vec![need]);
        }
        self.stale = true;
    }

    pub fn collapse_all(&mut self) {
        self.tree.collapse_all();
        self.stale = true;
        self.nodes.list_mut().scroll_to(0.0);
    }

    /// Selects `key`.
    pub fn select(&mut self, key: NodeKey) {
        self.selected = Some(key);
    }

    fn row(&self, key: &NodeKey) -> Option<&Row> {
        self.rows.iter().find(|r| r.key == *key)
    }

    /// The tree's source `id`.
    fn source(&self, id: DataSourceId) -> Option<&TreeSource> {
        self.tree.source(id)
    }

    // ─── Adding and removing ───

    // ─── Menus ───

    // ─── Keys ───

    /// The filter has the keys (else the rows).
    fn typing(&self) -> bool {
        self.controls.focused().is_some()
    }

    /// The keys given to the filter (`true`) or back to the rows.
    fn set_typing(&mut self, typing: bool) {
        self.with_controls(|c, parts| c.focus(parts, typing.then_some(FILTER)));
    }

    /// Its parts (the filter), with their state of use. The rows are the shared tree's.
    fn with_controls<R>(
        &mut self,
        f: impl FnOnce(&mut Controls, &mut [&mut dyn Control]) -> R,
    ) -> R {
        let mut parts: [&mut dyn Control; 1] = [&mut self.filter];
        f(&mut self.controls, &mut parts)
    }

    /// The filter changed: the rows made again from the top.
    fn filtered(&mut self) {
        self.stale = true;
        self.nodes.list_mut().scroll_to(0.0);
    }
}

/// The filter's place among the window's parts.
const FILTER: usize = 0;

/// A driver's icon: the one it names among `drivers`, else the database's.
pub(crate) fn driver_icon(drivers: &database::Drivers, driver: &str) -> &'static str {
    crate::engine_icon::of(drivers, driver).0
}

/// `source` as the tree shows it.
fn tree_source(
    sessions: &Sessions,
    source: &DataSource,
    (scope, file): (Option<Scope>, Option<PathBuf>),
) -> TreeSource {
    let driver = sessions.driver(&source.driver);
    let capabilities = driver.as_ref().map(|d| d.capabilities()).unwrap_or_default();
    let drivers = sessions.drivers();
    let (icon, tone) = crate::engine_icon::of(&drivers, &source.driver);
    let driver_name =
        drivers.find(&source.driver).map_or_else(|| source.driver.clone(), |f| f.name.into_owned());
    TreeSource {
        id: source.id,
        name: source.name.clone(),
        driver: source.driver.clone(),
        driver_name,
        icon,
        tone,
        scope,
        file: file.filter(|_| capabilities.file_based),
        configured: driver.is_some() && source.is_configured(capabilities.file_based),
        read_only: source.read_only,
        schema_changes: if source.read_only {
            database::SchemaChanges::default()
        } else {
            capabilities.schema_changes
        },
        schemas: source.schemas.clone(),
        // A server with several databases (its console's capabilities say).
        databases: !capabilities.file_based && capabilities.console.is_some_and(|c| c.databases),
        shown_databases: source.databases.clone(),
        // A server's version once it's known (a file's engine isn't shown: its driver is).
        server: (!capabilities.file_based)
            .then(|| sessions.get(source.id).and_then(|w| w.server()))
            .flatten(),
        folder: source.folder,
        color: source.color,
        production: source.production,
        transaction: sessions.console_transaction(source.id),
        link: Link::Closed,
    }
}

/// Reads the window's sources again (F5 while it has the keys).
pub const REFRESH: command_model::CommandId = command_model::CommandId("database.refresh_sources");

/// Shows / hides the window.
pub const TOGGLE: command_model::CommandId = command_model::CommandId("database.window");

#[cfg(test)]
#[path = "../../../tests/unit/views/window.rs"]
mod tests;
