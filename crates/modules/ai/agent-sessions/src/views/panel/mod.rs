//! The sessions' panel: the project's sessions of every agent on the machine, the most
//! recently active first — each its agent's icon, its title, how long ago it was active; a
//! click takes it up again in a terminal tab of the editor (the terminal asked, never named),
//! its tab showing its agent's icon. "+" starts a new session of the agent chosen (✓ in the
//! chooser beside it, which lists the agents not hosted yet too, greyed out). A search above
//! the list narrows it by the titles (every word, any case); while searching, all of the
//! project's sessions are looked through, not only those listed.
//!
//! A row's "⋮" (on the row under the mouse) and its right click open its menu: open it,
//! pin it (on top of the list, above the favorites, a pin on its row), mark it done (dimmed, after the others) or unread (a dot, gone when it's opened), give it
//! a color label (its row tinted), add it to the favorites, rename it in place (in its
//! agent's files), copy what it is, move it into a folder.
//!
//! The user's folders ([`crate::folders`]) group the sessions as a tree: a folder's row
//! opens and closes it, a session dragged onto one goes into it (dragged elsewhere in the
//! list, out of it), its menu renames or deletes it (its sessions back in the list).
//!
//! The agents are read on a worker (`agent-sessions`): when the panel is first shown, when
//! asked ("refresh"), and again when it's shown after a while (their stamps kept by each
//! agent: a list asked again reads only what changed). Hidden, it reads nothing.

use kernel::sync::Locked;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use agents::{AgentProvider, AgentSession};
use contracts::agents::OpenAgentChat;
use contracts::terminal::{RunInTerminal, TerminalPlace};

use crate::application::sessions_read::{ReadAsked, ReadMessage, SessionsRead};
use crate::favorites::Mark;
use crate::folders::Folder;
use reactive::{Seen, Store};

mod filter;
mod frame;
mod keys;
mod menus;
mod paint;
mod parts;
mod rename;
mod rows;
mod tool_panel;
use i18n::t;
use kernel::{Point, Rect};
use ui_components::control::{Control, Controls};
use ui_components::picker::PickerEvent;
use ui_components::search_field::SearchField;
use ui_components::{Asked, ToolPanelAction, ViewerAction};

/// The sessions listed at first, how many more "Show more…" adds, how many a search looks
/// through.
const FIRST: usize = 20;
const MORE: usize = 30;
pub(crate) use crate::application::sessions_read::SEARCHED;
/// The agents' filter's width at most (logical pixels), beside the search.
const FILTER_W: f32 = 120.0;
/// The search field's height and its margins (logical pixels), as the project panel's.
const FIELD_H: f32 = 34.0;
const FIELD_MARGIN: f32 = 16.0;
/// Shown again after this long: read again (what changed meanwhile).
const STALE: Duration = Duration::from_secs(15);

/// The header's buttons.
const NEW: &str = "new";
const REFRESH: &str = "refresh";
/// The header's filter: only the favorites listed.
const ONLY_FAVORITES: &str = "only-favorites";
/// The new session's menu rows: `new:<agent>`.
const NEW_WITH: &str = "new:";
/// A session's menu rows.
const OPEN_CHAT: &str = "open-chat";
const OPEN_TERMINAL: &str = "open-terminal";
/// A session's terminal put to sleep by hand (asked of the sleeping: `PutToSleep`).
const SLEEP: &str = "sleep";
/// A session's sleeping terminal woken (asked of the sleeping: `WakeUp`).
const WAKE: &str = "wake";
/// A session added to the favorites, or taken off them.
const FAVORITE: &str = "favorite";
/// The header's agent chooser: which agent "+" starts.
const CHOOSE: &str = "choose-agent";
/// A session's marks, its rename, what's copied of it (`copy:<what>`), its color label
/// (`label:<key>`, `label:` none).
const DONE: &str = "done";
const PIN: &str = "pin";
const UNREAD: &str = "unread";
const RENAME: &str = "rename";
const LABEL: &str = "label:";
const COPY: &str = "copy:";
/// What can be copied of a session.
const COPY_WHAT: [(&str, &str); 4] = [
    ("title", "agents.copy_title"),
    ("id", "agents.copy_id"),
    ("command", "agents.copy_command"),
    ("file", "agents.copy_file"),
];

/// The agent "+" starts: the last one chosen (none yet: the first installed).
// process-wide: the user's last choice in this run, the same for every window.
static CHOSEN: Mutex<Option<&'static str>> = Mutex::new(None);

/// What's renamed in its row (the tree's field holds what's typed): a session (its agent,
/// its id), or a folder (its id).
#[derive(Debug, Clone, PartialEq, Eq)]
enum Renamed {
    Session(&'static str, String),
    Folder(String),
}

impl Renamed {
    /// Its row's identity.
    fn row(&self) -> keys::RowId {
        match self {
            Self::Session(agent, id) => keys::RowId::Session(agent, id.clone()),
            Self::Folder(id) => keys::RowId::Folder(id.clone()),
        }
    }
}

/// A row of the list, top to bottom.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Row {
    /// A favorite whose session is gone (its place among them).
    Missing(usize),
    /// A folder (its place among the project's).
    Folder(usize),
    /// A session (its index), under a folder or not.
    Session { i: usize, nested: bool },
    /// "Show more…", after the last (the list as read, nothing searched).
    More,
}

/// The places of its parts among its controls (see [`SessionsPanel::with_controls`]).
const AGENTS_LIST: usize = 0;
const RENAME_FIELD: usize = 1;
const SEARCH_FIELD: usize = 2;
/// The header's "new folder", and the menus' rows for the folders.
const NEW_FOLDER: &str = "new-folder";
const MOVE: &str = "move:";
const MOVE_NEW: &str = "move-new";
const FOLDER_RENAME: &str = "folder-rename";
const FOLDER_DELETE: &str = "folder-delete";

pub struct SessionsPanel {
    root: Option<PathBuf>,
    sessions: Vec<AgentSession>,
    more: bool,
    limit: usize,
    /// When the list was last read (`None`: never).
    read_at: Option<Instant>,
    /// The follower's changes as last seen ([`crate::follow::changes`]): more, read again.
    followed: u64,
    /// The sessions' read (its model), and what it found taken once.
    reading: Store<SessionsRead>,
    read_seen: Seen,
    waker: Option<Arc<dyn Fn() + Send + Sync>>,
    list: Rect,
    /// Its controls' state of use (see [`SessionsPanel::with_controls`]).
    controls: Controls,
    /// The rows as the shared tree shows them: the row chosen and whether they have the
    /// keys, hovered, scrolled, a session dragged into a folder, a row renamed.
    tree: rows::SessionTree,
    /// One more each time the rows are listed again (what the tree's work is kept by).
    rows_generation: u64,
    /// Where the mouse is among the rows (the row, its star, its "⋮").
    pointer: rows::Pointer,
    /// Only the favorites listed (the header's star).
    only_favorites: bool,
    /// Only one agent's sessions listed (the dropdown beside the search; `None`: every one's),
    /// where its field was drawn (`None`: not shown, one agent's sessions only), and whether
    /// the mouse is on it.
    agent_filter: Option<&'static str>,
    filter_field: Option<Rect>,
    hover_filter: bool,
    /// The agents' filter's list, open under it (the shared picker), and the agent of each
    /// of its rows (`None`: every one).
    filter_list: ui_components::picker::Picker,
    filter_rows: Vec<Option<&'static str>>,
    /// What the agents' list did at a press or a key (the panel follows it right after).
    list_event: Option<PickerEvent>,
    /// Each row's age as said (`now`, `12m`), for the rows and the minute they were said
    /// in; what each row's terminal holds (its memory, or asleep) as last painted; the
    /// memories as written, by their value (only the rows in view: from `held_from`).
    ages: Vec<String>,
    ages_for: (u64, i64),
    held_from: usize,
    held: Vec<Option<contracts::sleep::SleepState>>,
    memories: Vec<(u64, String)>,
    /// "Show more…" and "no longer exists", in the interface's language.
    texts: kernel::cache::Memo<String, (String, String)>,
    action: Option<ToolPanelAction>,
    /// The agents asked for (tests: their own; else the load's, given by the app).
    agents: Option<Vec<Arc<dyn AgentProvider>>>,
    /// The agents not hosted yet, shown greyed out (the load's; tests: none).
    planned: Vec<agents::PlannedAgent>,
    /// Whether conversations are shown (tests: said; else asked of who answers).
    chats: Option<bool>,
    /// The session a right click was on (its agent and its id: the list may be read again
    /// while the menu is open).
    menu_on: Option<(&'static str, String)>,
    /// What's searched for in the titles (the app's search field: it has the keys while
    /// it's the focused part), what its last key, text or × asked, and where it's laid out.
    query: SearchField,
    search_asked: Option<parts::FieldAsk>,
    field: Rect,
    /// The sessions shown (indices: the search's), for the read and the search they were
    /// made for.
    shown: Vec<usize>,
    shown_for: Option<(u64, u64, String, Option<&'static str>)>,
    /// Counts the reads taken in.
    generation: u64,
    /// The agents' icons, by their ids (kept from the last read: nothing copied per frame).
    icons: Vec<(&'static str, &'static str)>,
    /// The project's identity (its favorites are its).
    project: Option<kernel::ProjectId>,
    /// Which of the sessions read are favorites (by index), and the favorites missing.
    favorite: Vec<bool>,
    missing: Vec<crate::favorites::Favorite>,
    /// The favorite a menu was opened on (missing ones too: by agent and id).
    menu_favorite: Option<crate::favorites::Favorite>,
    /// Each session's marks (by index), as the project's were when the list was made.
    marked: Vec<Option<Mark>>,
    /// A session or a folder being renamed in its row (its field, the tree's, has the keys
    /// meanwhile), and what its last key asked.
    renaming: Option<Renamed>,
    rename_asked: Option<parts::FieldAsk>,
    /// Titles given here not yet read back from the agents' files (agent, id, title).
    retitled: Vec<(&'static str, String, String)>,
    /// The rows as listed (made with the sessions shown), the project's folders and how
    /// many of the sessions shown each holds.
    rows: Vec<Row>,
    folders: Vec<Folder>,
    folder_counts: Vec<usize>,
    /// The folder a menu was opened on (its id).
    menu_folder: Option<String>,
}

impl Default for SessionsPanel {
    fn default() -> Self {
        Self {
            root: None,
            sessions: Vec::new(),
            more: false,
            limit: FIRST,
            read_at: None,
            followed: 0,
            reading: Store::default(),
            read_seen: Seen::new(),
            waker: None,
            list: Rect::default(),
            controls: Controls::default(),
            tree: rows::SessionTree::default(),
            rows_generation: 0,
            pointer: rows::Pointer::default(),
            only_favorites: false,
            agent_filter: None,
            filter_field: None,
            hover_filter: false,
            filter_list: ui_components::picker::Picker::default(),
            filter_rows: Vec::new(),
            list_event: None,
            ages: Vec::new(),
            ages_for: (0, 0),
            held_from: 0,
            held: Vec::new(),
            memories: Vec::new(),
            texts: kernel::cache::Memo::default(),
            action: None,
            agents: None,
            planned: Vec::new(),
            chats: None,
            menu_on: None,
            query: SearchField::default(),
            search_asked: None,
            field: Rect::default(),
            shown: Vec::new(),
            shown_for: None,
            generation: 0,
            icons: Vec::new(),
            project: None,
            favorite: Vec::new(),
            missing: Vec::new(),
            menu_favorite: None,
            marked: Vec::new(),
            renaming: None,
            rename_asked: None,
            retitled: Vec::new(),
            rows: Vec::new(),
            folders: Vec::new(),
            folder_counts: Vec::new(),
            menu_folder: None,
        }
    }
}

impl std::fmt::Debug for SessionsPanel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SessionsPanel")
            .field("sessions", &self.sessions.len())
            .finish_non_exhaustive()
    }
}

use kernel::clock::unix_now as now;

impl SessionsPanel {
    /// With these agents instead of the registered ones (tests).
    pub fn with_agents(agents: Vec<Arc<dyn AgentProvider>>) -> Self {
        Self { agents: Some(agents), ..Self::default() }
    }

    fn agents(&self) -> Vec<Arc<dyn AgentProvider>> {
        self.agents.clone().unwrap_or_default()
    }

    /// The sessions read again on a worker (unless a read for as many goes on).
    fn read(&mut self) {
        let Some(root) = self.root.clone() else { return };
        if self.reading.model().reading == Some(self.limit) {
            return;
        }
        let asked =
            ReadAsked { agents: self.agents(), root, limit: self.limit, project: self.project };
        self.reading.set_waker(&self.waker);
        self.reading.send(ReadMessage::Read(asked));
        self.reading.drain();
    }

    /// What a read found, taken in: `true` if it came.
    fn take_read(&mut self) -> bool {
        self.reading.drain();
        if !self.read_seen.changed(self.reading.model().found.stamp()) {
            return false;
        }
        let Some(found) = self.reading.model().found.get().clone() else { return false };
        self.sessions = found.sessions;
        // A title given here shows until the agent's files say it.
        self.retitled.retain(|(agent, id, title)| {
            let Some(s) = self.sessions.iter_mut().find(|s| s.agent == *agent && s.id == *id)
            else {
                return true;
            };
            if s.title == *title {
                return false;
            }
            s.title.clone_from(title);
            true
        });
        self.more = found.more;
        if !found.told.is_empty() {
            self.tell_missing(found.told);
        }
        self.generation += 1;
        self.icons = self.agents().iter().map(|a| (a.id(), a.icon())).collect();
        self.read_at = Some(Instant::now());
        true
    }

    /// The row under `p` (its place in the list), as drawn last.
    fn row_index(&self, p: Point) -> Option<usize> {
        if !self.list.contains(p) {
            return None;
        }
        let source = rows::source!(self);
        self.tree.0.node_at(p, &source).filter(|n| *n < self.rows.len())
    }

    /// The session under `p`, by its index.
    fn row_at(&self, p: Point) -> Option<usize> {
        match self.rows.get(self.row_index(p)?)? {
            Row::Session { i, .. } => Some(*i),
            _ => None,
        }
    }

    /// The missing favorite under `p` (its row, dimmed, first in the list).
    fn missing_at(&self, p: Point) -> Option<usize> {
        match self.rows.get(self.row_index(p)?)? {
            Row::Missing(m) => Some(*m),
            _ => None,
        }
    }

    /// The folder under `p` (its place among the project's).
    fn folder_at(&self, p: Point) -> Option<usize> {
        match self.rows.get(self.row_index(p)?)? {
            Row::Folder(f) => Some(*f),
            _ => None,
        }
    }

    /// Favorites newly found missing, told once, with a way to take them off the list.
    fn tell_missing(&mut self, told: Vec<crate::favorites::Favorite>) {
        if let Some(project) = self.project {
            crate::favorites::told(project, &told);
        }
        let names: Vec<&str> = told.iter().map(|f| f.title.as_str()).collect();
        let mut note = workbench_model::Notification::warning(i18n::tr!(
            "agents.favorite_missing",
            names = names.join(", ").as_str()
        ));
        note.actions.push(workbench_model::NotificationAction {
            label: t("agents.forget_missing"),
            command: crate::FORGET_MISSING,
        });
        let job = ui_components::WithHost::once(move |host| host.notify(note));
        self.action = Some(ToolPanelAction::View(ViewerAction::WithHost(job)));
    }

    /// Run `launch` in a terminal tab of the editor known by `key`, called `title` with the
    /// sessions' icon (`icon`).
    fn run_in_terminal(
        &mut self,
        launch: agents::Launch,
        (key, title): (String, String),
        icon: &'static str,
    ) {
        let place = TerminalPlace::Editor;
        let run = RunInTerminal { launch, key, title, icon: Some(icon), place };

        self.action = Some(ToolPanelAction::View(ViewerAction::Ask(Asked::new(run))));
    }

    /// A conversation asked for (`session`: `None` a new one), when someone shows them.
    fn open_chat(&mut self, agent: &'static str, session: Option<String>, title: String) {
        let Some(folder) = self.root.clone() else { return };
        let open = OpenAgentChat { agent, session, folder, title };
        self.action = Some(ToolPanelAction::View(ViewerAction::Ask(Asked::new(open))));
    }

    /// Conversations are shown (some module answers for them).
    fn chats(&self) -> bool {
        self.chats.unwrap_or_else(workbench_model::presence::request::<OpenAgentChat>)
    }

    /// Session `i` taken up again — as a conversation when they're shown, else (or `terminal`)
    /// in a terminal — its tab brought to the front if it's open.
    fn resume(&mut self, i: usize, terminal: bool) {
        let Some(session) = self.sessions.get(i).cloned() else { return };
        let Some(agent) = self.agents().into_iter().find(|a| a.id() == session.agent) else {
            return;
        };
        // Opened: read.
        if let Some(project) = self.project
            && self.marked.get(i).and_then(Option::as_ref).is_some_and(|m| m.unread)
        {
            crate::favorites::mark((project, session.agent, &session.id), |m| m.unread = false);
        }
        if !terminal && self.chats() {
            self.open_chat(agent.id(), Some(session.id.clone()), session.title);
            return;
        }
        // Known by its agent's and its own ids — or by the tab a new session that took this
        // id has: the same session, the same tab.
        let key = crate::follow::tab_of(&session)
            .unwrap_or_else(|| format!("{}-{}", agent.id(), session.id));
        let folder = session.folder.clone();
        crate::follow::follow(
            (key.clone(), crate::follow::Agent(Arc::clone(&agent)), Some(session.id.clone())),
            (folder, session.title.clone()),
        );
        self.run_in_terminal(agent.resume(&session), (key, session.title.clone()), agent.icon());
    }

    /// A new session of `agent` in the project, in a terminal tab.
    fn start(&mut self, agent: &Arc<dyn AgentProvider>) {
        let Some(root) = self.root.clone() else { return };
        let title = crate::next_title(&agent.name());
        // A new session has no id yet: one of its tab's own (its id taken when its file
        // appears).
        let key = format!("{}-new-{:x}", agent.id(), kernel::id::new_uuid());
        crate::follow::follow(
            (key.clone(), crate::follow::Agent(Arc::clone(agent)), None),
            (root.clone(), title.clone()),
        );
        self.run_in_terminal(agent.new_session(&root), (key, title), agent.icon());
        *CHOSEN.locked() = Some(agent.id());
        // Its file appears once it's written: read again a little later, when shown.
        self.read_at = None;
    }
}

/// A session's file, if its agent keeps one.
fn session_file(session: Option<&AgentSession>) -> Option<&Path> {
    session?.file.as_deref()
}

/// A row's star: a session's (by its index), or a missing favorite's (by its place).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Star {
    Session(usize),
    Missing(usize),
}

impl SessionsPanel {
    /// The star under `p`: a session's (its decoration), or a missing favorite's (its icon).
    fn star_at(&self, p: Point) -> Option<Star> {
        if !self.list.contains(p) {
            return None;
        }
        let list = self.tree.0.list();
        if let Some((_, rows::STAR, _)) = list.decoration_at(p) {
            return self.row_at(p).map(Star::Session);
        }
        list.icon_at(p).and_then(|_| self.missing_at(p)).map(Star::Missing)
    }

    /// The star clicked: the session added to the favorites, or taken off them.
    fn toggle_star(&mut self, star: Star) -> bool {
        let Some(project) = self.project else { return false };
        let (agent, id, title) = match star {
            Star::Session(i) => {
                let Some(s) = self.sessions.get(i) else { return false };
                (s.agent.to_owned(), s.id.clone(), s.title.clone())
            }
            Star::Missing(n) => {
                let Some(f) = self.missing.get(n) else { return false };
                (f.agent.clone(), f.id.clone(), f.title.clone())
            }
        };
        crate::favorites::toggle((project, &agent, &id), &title);
        true
    }

    /// The "⋮" under `p` (shown on the row under the mouse, in its age's place): its
    /// session and where it is.
    fn more_at(&self, p: Point) -> Option<(usize, Rect)> {
        self.more_on(p, self.pointer.row.as_ref())
    }

    /// The "⋮" under `p` while the mouse is on row `hovered` (the hover tells it before the
    /// row says so).
    fn more_on(&self, p: Point, hovered: Option<&keys::RowId>) -> Option<(usize, Rect)> {
        if !self.list.contains(p) {
            return None;
        }
        let (_, k, at) = self.tree.0.list().decoration_at(p)?;
        let n = self.row_index(p)?;
        let Some(Row::Session { i, .. }) = self.rows.get(n) else { return None };
        let on = hovered.is_some_and(|h| self.row_id(n).as_ref() == Some(h));
        (k == rows::AGE && on).then_some((*i, at))
    }

    /// The agent "+" starts: the one chosen last, if it's installed; else the first that is.
    fn chosen(&self) -> Option<Arc<dyn AgentProvider>> {
        let agents = self.agents();
        let chosen = *CHOSEN.locked();
        let installed = |a: &&Arc<dyn AgentProvider>| a.installed();
        chosen
            .and_then(|id| agents.iter().filter(installed).find(|a| a.id() == id))
            .or_else(|| agents.iter().find(installed))
            .cloned()
    }

    /// Whether a star's session is a favorite now.
    fn starred(&self, star: Star) -> bool {
        match star {
            Star::Session(i) => self.favorite.get(i).copied().unwrap_or(false),
            Star::Missing(_) => true,
        }
    }
}

impl SessionsPanel {
    /// Its controls, the topmost first: the agents' list (over everything while open), the
    /// renamed row's field (the tree's), the search. The rows are the tree's own (a press,
    /// a drag, the wheel, the keys reach it after these).
    fn with_controls<R>(
        &mut self,
        f: impl FnOnce(&mut Controls, &mut [&mut dyn Control]) -> R,
    ) -> R {
        let mut agents =
            parts::AgentsList { list: &mut self.filter_list, event: &mut self.list_event };
        let list = self.tree.0.list_mut();
        let area = list.editing_at().unwrap_or_default();
        let mut rename = list.field_mut().map(|input| parts::FieldPart {
            input,
            area,
            asked: &mut self.rename_asked,
        });
        let mut search = parts::SearchPart {
            field: &mut self.query,
            area: self.field,
            asked: &mut self.search_asked,
        };
        let mut parts: [&mut dyn Control; 3] = [&mut agents, &mut rename, &mut search];
        f(&mut self.controls, &mut parts)
    }

    /// The search has the keys (clicked into).
    fn typing(&self) -> bool {
        self.controls.focused() == Some(SEARCH_FIELD)
    }

    /// The keys to the search (`true`), or taken from it.
    fn keys_to_search(&mut self, on: bool) {
        let to = if on { Some(SEARCH_FIELD) } else { None };
        if on || self.typing() {
            self.with_controls(|c, parts| c.focus(parts, to));
        }
    }

    /// The renamed row's field gone: the keys it had go nowhere.
    fn rename_ended(&mut self) {
        if self.controls.focused() == Some(RENAME_FIELD) {
            self.with_controls(|c, parts| c.focus(parts, None));
        }
    }

    /// What part `part` asked at a key, a text or a command: the agents' list's row chosen
    /// (or it closed), the name given or left, the first session found taken up again, the
    /// search let go or changed.
    fn follow(&mut self, part: usize) {
        match part {
            AGENTS_LIST => {
                let event = self.list_event.take();
                self.filter_list_event(event);
            }
            RENAME_FIELD => match self.rename_asked.take() {
                Some(parts::FieldAsk::Enter) => self.finish_rename(),
                Some(parts::FieldAsk::Escape) => {
                    self.renaming = None;
                    self.tree.0.list_mut().cancel_edit();
                    self.rename_ended();
                }
                Some(parts::FieldAsk::Searched) | None => {}
            },
            SEARCH_FIELD => match self.search_asked.take() {
                Some(parts::FieldAsk::Enter) => {
                    if let Some(&i) = self.shown.first() {
                        self.resume(i, true);
                    }
                }
                Some(parts::FieldAsk::Escape) => self.keys_to_search(false),
                Some(parts::FieldAsk::Searched) => self.searching(),
                None => {}
            },
            _ => {}
        }
    }
}

/// The poison-proof lock (kept here for the title counter).
/// Whether session `agent` / `id`'s "Put to Sleep" row shows, and greyed out (the tests).
#[cfg(test)]
pub(crate) fn sleep_row_for_tests(agent: &str, id: &str) -> Option<bool> {
    menus::sleep_row(agent, id).map(|row| match row {
        ui_components::ViewMenuEntry::Item { look, .. } => look.disabled,
        _ => false,
    })
}

/// Whether session `agent` / `id`'s row offers "Wake Up" (the tests).
#[cfg(test)]
pub(crate) fn wake_row_for_tests(agent: &str, id: &str) -> Option<bool> {
    menus::sleep_row(agent, id).map(|row| match row {
        ui_components::ViewMenuEntry::Item { id, .. } => id == WAKE,
        _ => false,
    })
}

#[cfg(test)]
#[path = "../../../tests/unit/views/panel.rs"]
mod tests;
