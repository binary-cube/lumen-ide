//! Project picker: a filter field, the actions (open a project, a file,
//! new file), the current project and the project history, with keyboard navigation
//! (↑ ↓ ↵ esc). The same content is shown in two places: in the modal opened from the top
//! bar and on the editor's empty screen (when nothing is open).
//!
//! The history is organized in groups (nested, collapsed or expanded: ← → ↵ or a click;
//! the recent projects in a group of their own), joined by faint guide lines. A project or
//! a group is dragged into another group, or between two rows (a line shows where); near
//! the list's top or bottom edge, the list scrolls. While filtering, the list is flat,
//! each project with its group's path.

mod tree;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use tree::*;
use ui_components::ds::Pen;

use workspace::recent::{Group, GroupId, Place, RECENT, RecentProjects};

use kernel::{Point, Rect, Rgba};
use text_layout::Font;
use ui_components::control::{Control, Press};
use ui_components::search_field::SearchField;
use ui_kit::{KeyHint, draw_text};

use crate::Painter;
use crate::ds::Ctx;
use crate::modal::{Modal, ModalHit, ModalSize, ModalSpec};

mod drag;
mod listing;
mod paint;
mod rows;
mod sessions;

use rows::Key;
use ui_components::ViewerKey;
use ui_components::list_view::{DropInto, ListEvent};

/// A project in the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecentProject {
    pub name: String,
    /// The displayed path (e.g. `~/work/proiect`).
    pub display: String,
    pub path: std::path::PathBuf,
    /// What a module says it is (a remote project); `None`: a local project.
    pub kind: Option<workbench_model::ProjectKind>,
}

/// The project history shown: its groups and where each project is, and the projects
/// whose folders exist (described), most recent first.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RecentList {
    pub model: RecentProjects,
    pub projects: Vec<RecentProject>,
    /// The app's past sessions (newest first), to reopen.
    pub sessions: Vec<HomeSession>,
}

/// A past session of the app as listed: when it last changed (`2 hours ago`), whether it
/// ended badly (a crash, a force quit), its windows.
#[derive(Debug, Clone, PartialEq)]
pub struct HomeSession {
    pub id: u128,
    pub when: String,
    pub crashed: bool,
    pub windows: Vec<HomeSessionWindow>,
}

/// A window of a past session: its project's name and path (or "files without a project"),
/// and its open files.
#[derive(Debug, Clone, PartialEq)]
pub struct HomeSessionWindow {
    pub name: String,
    pub detail: String,
    pub project: bool,
    /// Its project's folder (a click on its row opens it; `None`: files opened alone).
    pub path: Option<PathBuf>,
    pub files: Vec<HomeFile>,
}

/// What a right click is on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PickerTarget {
    Project {
        path: PathBuf,
        current: bool,
    },
    Group(GroupId),
    /// The history's title (a group made there goes to the top).
    History,
}

/// What was chosen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PickerAction {
    /// Search in project (⌘⇧F).
    SearchProject,
    /// A project file (absolute path).
    OpenPath(PathBuf),
    OpenProject,
    /// A project on a server (SFTP / FTP): the remote module's wizard.
    OpenRemote,
    OpenFile,
    NewFile,
    OpenRecent(PathBuf),
    /// The window's project closed (back to the start screen).
    CloseProject,
    /// What the current project's kind lets the user change (a remote project's
    /// connection): its module opens it.
    EditProject(PathBuf),
    Close,
    /// A group collapsed or expanded.
    ToggleGroup(GroupId),
    /// Dropped into a group, at a place.
    MoveProject {
        path: PathBuf,
        into: GroupId,
        place: Place,
    },
    /// Dropped into `parent` (`None`: the top), before a sibling (`None`: last).
    MoveGroup {
        id: GroupId,
        parent: Option<GroupId>,
        before: Option<GroupId>,
    },
    /// The "New group" button.
    NewGroup,
    /// A past session's row (its windows shown or hidden), a window's row in it (its files).
    ToggleSession(u128),
    ToggleSessionWindow(u128, usize),
    /// A section's title (past sessions, all projects): the section folded or opened.
    ToggleSection(Section),
    /// A past session's "Reopen": its windows, one after the other.
    RestoreSession(u128),
}

impl PickerAction {
    /// It changes the list only: the modal stays open.
    pub fn keeps_open(&self) -> bool {
        matches!(
            self,
            Self::ToggleGroup(_)
                | Self::MoveProject { .. }
                | Self::MoveGroup { .. }
                | Self::NewGroup
                | Self::ToggleSession(_)
                | Self::ToggleSessionWindow(..)
                | Self::ToggleSection(_)
        )
    }
}

/// A file shown on the empty screen of an open project (recent or found).
#[derive(Debug, Clone, PartialEq)]
pub struct HomeFile {
    pub name: String,
    /// The directory, relative to the project (shown dimmed).
    pub detail: String,
    pub path: PathBuf,
    pub icon: Option<(icons::IconId, Rgba)>,
}

/// What the empty screen shows: the project list (no project) or the project's files.
#[derive(Debug, Clone, Copy)]
pub enum HomeContent<'a> {
    Projects,
    /// The recent files (no filter) or those found by the filter.
    Project {
        name: &'a str,
        files: &'a [HomeFile],
        searching: bool,
    },
}

/// A section of the list that folds under its title (a click on it).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Section {
    /// The past sessions.
    Sessions,
    /// The projects' history (its groups).
    Projects,
}

impl Section {
    pub const ALL: [Self; 2] = [Self::Sessions, Self::Projects];

    /// What it's saved as (the folded sections, kept across restarts).
    pub fn key(self) -> &'static str {
        match self {
            Self::Sessions => "sessions",
            Self::Projects => "projects",
        }
    }
}

/// A list row (after filtering).
#[derive(Debug, Clone, PartialEq)]
enum Item {
    Action {
        label: String,
        icon: &'static str,
        shortcut: String,
        action: PickerAction,
    },
    Header(String),
    /// A section's title that folds it (a chevron at its end).
    FoldHeader(String, Section),
    /// The history's title: where a drop goes to the top, with the "New group" button; it
    /// folds the history too.
    HistoryHeader(String),
    Group {
        id: GroupId,
        name: String,
        depth: usize,
        collapsed: bool,
        count: usize,
    },
    Project {
        project: RecentProject,
        current: bool,
        depth: usize,
        /// Its group in the tree (`None`: the current project, a filtered list).
        group: Option<GroupId>,
        /// Its group's path, shown while filtering (`Clients / Northwind`).
        place: Option<String>,
    },
    File(HomeFile),
    /// A past session (its windows below it when expanded).
    Session {
        id: u128,
        when: String,
        /// How many windows and files (`3 windows · 12 files`).
        detail: String,
        crashed: bool,
        expanded: bool,
    },
    /// A window of a past session (its files below it when expanded).
    SessionWindow {
        session: u128,
        index: usize,
        name: String,
        detail: String,
        project: bool,
        /// Its project's folder (what a click on the row opens).
        path: Option<PathBuf>,
        count: usize,
        expanded: bool,
    },
    /// A file a past session's window had open.
    SessionFile(HomeFile),
}

impl Item {
    fn action(&self) -> Option<PickerAction> {
        match self {
            Self::Action { action, .. } => Some(action.clone()),
            Self::Project { project, current: false, .. } => {
                Some(PickerAction::OpenRecent(project.path.clone()))
            }
            Self::Project { current: true, .. } => Some(PickerAction::Close),
            Self::Group { id, .. } => Some(PickerAction::ToggleGroup(*id)),
            Self::File(file) | Self::SessionFile(file) => {
                Some(PickerAction::OpenPath(file.path.clone()))
            }
            Self::Session { id, .. } => Some(PickerAction::ToggleSession(*id)),
            // Its project opened (the chevron shows its files); files opened alone: shown.
            Self::SessionWindow { path: Some(path), .. } => {
                Some(PickerAction::OpenRecent(path.clone()))
            }
            Self::SessionWindow { session, index, count, path: None, .. } => {
                (*count > 0).then_some(PickerAction::ToggleSessionWindow(*session, *index))
            }
            // A section's title: ↵ folds or opens it.
            Self::FoldHeader(_, section) => Some(PickerAction::ToggleSection(*section)),
            Self::HistoryHeader(_) => Some(PickerAction::ToggleSection(Section::Projects)),
            Self::Header(_) => None,
        }
    }

    /// The section it's the title of, if it's one.
    fn section(&self) -> Option<Section> {
        match self {
            Self::FoldHeader(_, section) => Some(*section),
            Self::HistoryHeader(_) => Some(Section::Projects),
            _ => None,
        }
    }
}

/// The filter field's height (logical pixels).
const FIELD_H: f32 = 38.0;

/// The list's rows: the shared tree, made with its look (a picker made by `Default` has it
/// from the start).
#[derive(Debug)]
struct PickerTree(ui_components::tree_view::TreeView<Key>);

impl Default for PickerTree {
    fn default() -> Self {
        Self(ui_components::tree_view::TreeView::new(rows::look()))
    }
}

#[derive(Debug, Default)]
pub struct ProjectsPicker {
    /// The filter (the app's search field: ×, ⌘A through the app's field with the keys).
    pub query: SearchField,
    /// A press in the filter: a drag selects in it.
    selecting: bool,
    /// The first file found is chosen at the next listing (a filter on a project's files).
    files_first: bool,
    /// The home screen's field has the keyboard (another field, e.g. the project panel's
    /// file search, may have it instead).
    pub focused: bool,
    modal: Modal,
    items: Vec<Item>,
    /// The rows as the tree shows them, and the tree (the row chosen, scrolled, dragged).
    listed: rows::Listed,
    tree: PickerTree,
    /// The list's area, as drawn last.
    list: Rect,
    /// The groups (to refuse a group dropped into its own subgroup).
    groups: Vec<Group>,
    /// A press on a row held by the tree (a click or a drag, known on release).
    pressing: bool,
    /// The choice goes back to the first row at the next listing (a new filter, opened).
    choose_first: bool,
    /// The row a listing chose by itself (not the keys nor the mouse): while filtering a
    /// project's files, it moves to the first file found once the files arrive.
    auto_chosen: Option<Key>,
    /// A section's title was chosen by the keys (the choice stays on a title only then: a
    /// listing never lands it on one).
    title_keyed: bool,
    /// The row whose button (a session's "Reopen", "New group") the mouse is on.
    on_button: Option<Key>,
    /// The past sessions expanded, their windows expanded.
    sessions_open: HashSet<u128>,
    session_windows_open: HashSet<(u128, usize)>,
    /// The sections folded (under their titles).
    folded: HashSet<Section>,
}

fn shortcut(primary: bool, shift: bool, key: &str) -> String {
    let mac = cfg!(target_os = "macos");
    let mut out = String::new();
    if shift {
        out.push_str(if mac { "⇧" } else { "Shift+" });
    }
    if primary {
        out.push_str(if mac { "⌘" } else { "Ctrl+" });
    }
    out.push_str(key);
    out
}

impl ProjectsPicker {
    // ─── The modal ───

    pub fn is_open(&self) -> bool {
        self.modal.is_open()
    }

    pub fn open(&mut self) {
        self.query.set_text("");
        self.choose_first = true;
        self.tree.0.list_mut().scroll_to(0.0);
        self.modal.open();
    }

    pub fn close(&mut self) {
        self.modal.close();
    }

    pub fn set_viewport(&mut self, viewport: Rect, scale: f32) {
        self.modal.set_viewport(viewport, scale);
    }

    /// The modal appearing, a fold sliding, a drag held at the list's edge (it scrolls each
    /// frame).
    pub fn is_animating(&self) -> bool {
        self.modal.is_animating() || self.tree.0.is_animating()
    }

    /// When its list next needs a frame on its own (its scrollbar fading out).
    pub fn frame_deadline(&self) -> Option<std::time::Instant> {
        self.tree.0.frame_deadline()
    }

    /// Whether section `section` is folded.
    pub fn is_folded(&self, section: Section) -> bool {
        self.folded.contains(&section)
    }

    /// Section `section` folded or opened (its rows made again at the next paint).
    pub fn set_folded(&mut self, section: Section, folded: bool) {
        if folded {
            self.folded.insert(section);
        } else {
            self.folded.remove(&section);
        }
    }

    /// The section whose title is selected (← / → fold and open it).
    pub fn selected_section(&self) -> Option<Section> {
        self.chosen_item()?.section()
    }

    /// The item of the row chosen.
    fn chosen_item(&self) -> Option<&Item> {
        self.items.get(self.listed.index_of(self.tree.0.list().chosen()?)?)
    }

    pub fn type_text(&mut self, typed: &str) {
        Control::text(&mut self.query, typed);
        self.choose_first = true;
        self.tree.0.list_mut().scroll_to(0.0);
    }

    pub fn backspace(&mut self) {
        Control::key(&mut self.query, ui_components::ViewerKey::Backspace, Default::default());
        self.choose_first = true;
    }

    pub fn select_all(&mut self) {
        self.query.input.select_all();
    }

    pub fn has_query(&self) -> bool {
        !self.query.text().is_empty()
    }

    pub fn clear_query(&mut self) {
        self.query.set_text("");
        self.choose_first = true;
    }

    /// ↑ / ↓ through the rows (a section's title one of them: ↵, ← and → fold and open it),
    /// from one end round to the other.
    pub fn step(&mut self, delta: isize) {
        let (key, round) = match delta < 0 {
            true => (ViewerKey::Up, ViewerKey::End),
            false => (ViewerKey::Down, ViewerKey::Home),
        };
        let chosen = self.tree.0.list().chosen().cloned();
        let source = rows::of(&self.listed, (chosen.as_ref(), self.on_button.as_ref()));
        self.tree.0.key(key, &source);
        if self.tree.0.list().chosen() == chosen.as_ref() {
            self.tree.0.key(round, &source);
        }
        self.title_keyed = matches!(self.tree.0.list().chosen(), Some(Key::Title(_)));
    }

    /// The tree's source over the rows (`chosen`: the row chosen, its icon lit).
    fn rows<'a>(&'a self, chosen: Option<&'a Key>) -> rows::PickerRows<'a> {
        rows::of(&self.listed, (chosen, self.on_button.as_ref()))
    }

    /// Enter: the selected item.
    pub fn confirm(&self) -> Option<PickerAction> {
        self.chosen_item().and_then(Item::action)
    }

    /// The selected group and whether it's collapsed (← / → collapse and expand it).
    pub fn selected_group(&self) -> Option<(GroupId, bool)> {
        match self.chosen_item()? {
            Item::Group { id, collapsed, .. } => Some((*id, *collapsed)),
            _ => None,
        }
    }

    /// The choice after a listing: kept while its row is still listed (a section's title
    /// only when the keys put it there), else the first row (a found file first while
    /// filtering a project's files; a section's title only when there's nothing else).
    fn keep_choice(&mut self) {
        let chosen = self.tree.0.list().chosen().cloned();
        let listed = chosen.as_ref().is_some_and(|k| self.listed.index_of(k).is_some());
        let stray_title = matches!(chosen, Some(Key::Title(_))) && !self.title_keyed;
        // Files found after the first listing: the choice made by itself goes to them.
        let files_came = self.files_first
            && chosen.is_some()
            && chosen == self.auto_chosen
            && !matches!(chosen, Some(Key::File(_)))
            && self.items.iter().any(|i| matches!(i, Item::File(_)));
        if listed && !stray_title && !files_came && !std::mem::take(&mut self.choose_first) {
            return;
        }
        self.choose_first = false;
        self.title_keyed = false;
        let choosable = |i: &usize| !matches!(self.items[*i], Item::Header(_));
        let file = (0..self.items.len()).find(|i| matches!(self.items[*i], Item::File(_)));
        let row =
            (0..self.items.len()).find(|i| choosable(i) && self.items[*i].section().is_none());
        let first = file
            .filter(|_| self.files_first)
            .or(row)
            .or_else(|| (0..self.items.len()).find(choosable));
        if let Some(key) = first.and_then(|i| self.listed.key(i)).cloned() {
            self.tree.0.list_mut().choose(key.clone());
            self.auto_chosen = Some(key);
        }
    }

    /// What `event` from the tree does: a fold, a row's action, a move.
    fn action_of(&mut self, event: ListEvent<Key>) -> Option<PickerAction> {
        let item = |key: &Key| self.listed.index_of(key).and_then(|i| self.items.get(i));
        match event {
            ListEvent::Toggled(key) => fold_of(item(&key)?),
            ListEvent::Chosen(key) | ListEvent::Opened(key) => {
                let action = item(&key)?.action()?;
                // A folder folded by its row (the picker keeps the folds): it slides all the
                // same.
                if fold_of(item(&key)?).as_ref() == Some(&action) {
                    let source = rows::of(&self.listed, (Some(&key), self.on_button.as_ref()));
                    self.tree.0.folding(key.clone(), &source);
                }
                Some(action)
            }
            ListEvent::Dropped { from, into } => self.dropping().action(&from, &into),
            _ => None,
        }
    }

    /// What a drop decides from.
    fn dropping(&self) -> drag::Dropping<'_> {
        drag::Dropping { items: &self.items, groups: &self.groups, listed: &self.listed }
    }

    /// The row's button under `p` (a session's "Reopen", the history's "New group").
    fn button_at(&self, p: Point) -> Option<PickerAction> {
        if !self.list.contains(p) {
            return None;
        }
        let (n, _, _) = self.tree.0.list().decoration_at(p)?;
        let key = self.key_shown(n)?;
        match key {
            Key::Title(Section::Projects) => Some(PickerAction::NewGroup),
            Key::Session(id) => Some(PickerAction::RestoreSession(id)),
            _ => None,
        }
    }

    /// The key of the row shown `n`th, as drawn last.
    fn key_shown(&self, n: usize) -> Option<Key> {
        let (rect, _) = self.tree.0.list().drawn().iter().find(|(_, m)| *m == n)?;
        self.tree.0.key_at(rect.center(), &self.rows(None))
    }

    /// `p` is on the list: its rows or its scrollbar beside them.
    fn reaches(&self, p: Point) -> bool {
        self.list.contains(p) || self.tree.0.list().on_bar(p)
    }

    /// The key of the row under `p`, within the list.
    fn key_at(&self, p: Point) -> Option<Key> {
        if !self.list.contains(p) {
            return None;
        }
        self.tree.0.key_at(p, &self.rows(None))
    }

    /// Click: a row, the filter (its × empties it, else the caret put, a drag selecting),
    /// or (in the modal) outside it.
    pub fn hit(&mut self, p: Point) -> Option<PickerAction> {
        self.pressing = false;
        self.selecting = false;
        if self.query.hit(p) {
            match Control::press(&mut self.query, p, 1) {
                Press::Held => self.selecting = true,
                _ if self.query.take_cleared() => self.choose_first = true,
                _ => {}
            }
            return None;
        }
        if let Some(action) = self.button_at(p) {
            return Some(action);
        }
        if self.reaches(p) {
            let chosen = self.tree.0.list().chosen().cloned();
            // A project or a group (or the scrollbar): a click or a drag, known on release.
            let held = self.tree.0.list().on_bar(p)
                || matches!(self.key_at(p), Some(Key::Group(_) | Key::Project(_)));
            let source = rows::of(&self.listed, (chosen.as_ref(), self.on_button.as_ref()));
            if held {
                self.pressing = self.tree.0.press(p, &source);
                return None;
            }
            if let Some(event) = self.tree.0.click(p, &source) {
                return self.action_of(event);
            }
        }
        if self.modal.is_open() && self.modal.hit(p) == Some(ModalHit::Close) {
            return Some(PickerAction::Close);
        }
        None
    }

    pub fn hover(&mut self, p: Point) -> bool {
        let rows = self.reaches(p) && self.tree.0.hover(p);
        let rows = rows || (!self.reaches(p) && self.tree.0.hover_out());
        let clear = Control::hover(&mut self.query, Some(p));
        let frame = self.modal.is_open() && self.modal.hover(p);
        let on_button = self.button_at(p).and_then(|_| {
            let (n, _, _) = self.tree.0.list().decoration_at(p)?;
            self.key_shown(n)
        });
        let changed = on_button != self.on_button;
        self.on_button = on_button;
        rows || clear || changed || frame
    }

    pub fn over_clickable(&self, p: Point) -> bool {
        self.query.cursor(p) == Some(ui_components::ViewerCursor::Pointer)
            || self.button_at(p).is_some()
            || self.key_at(p).is_some_and(|k| !matches!(k, Key::Heading(_)))
    }

    /// The wheel over the list: never past its end.
    pub fn scroll_by(&mut self, dy: f32) -> bool {
        self.tree.0.list_mut().scroll(dy)
    }

    /// What's under `p`, for its right-click menu.
    pub fn target_at(&self, p: Point) -> Option<PickerTarget> {
        let key = self.key_at(p)?;
        match self.items.get(self.listed.index_of(&key)?)? {
            Item::HistoryHeader(_) => Some(PickerTarget::History),
            Item::Project { project, current, .. } => {
                Some(PickerTarget::Project { path: project.path.clone(), current: *current })
            }
            Item::Group { id, .. } => Some(PickerTarget::Group(*id)),
            _ => None,
        }
    }

    /// Where project `path`'s row was painted (snapshots point at it).
    pub fn project_row(&self, path: &Path) -> Option<Rect> {
        let source = self.rows(None);
        let drawn = self.tree.0.list().drawn().iter().map(|(r, _)| *r);
        drawn.into_iter().find(|r| match self.tree.0.key_at(r.center(), &source) {
            Some(Key::Project(p)) => p == path,
            Some(Key::Current) => {
                let item = self.listed.index_of(&Key::Current).and_then(|i| self.items.get(i));
                matches!(item, Some(Item::Project { project, .. }) if project.path == path)
            }
            _ => false,
        })
    }

    /// A press on a project or a group waits to become a click or a drag (or one in the
    /// filter selects while dragged).
    pub fn pressed(&self) -> bool {
        self.pressing || self.selecting
    }

    /// The mouse moved while pressed: the row is dragged (past a few pixels), over where it
    /// would go. `true`: redraw.
    pub fn drag(&mut self, p: Point) -> bool {
        if self.selecting {
            return Control::drag(&mut self.query, p);
        }
        if !self.pressing {
            return false;
        }
        let Self { tree, listed, items, groups, on_button, .. } = self;
        let dropping = drag::Dropping { items, groups, listed };
        let source = rows::of(listed, (None, on_button.as_ref()));
        tree.0.drag(p, &source, &|from, into| dropping.accepts(from, into))
    }

    /// The press ends: a click (the row's action) or a drop (a move).
    pub fn release(&mut self) -> Option<PickerAction> {
        self.selecting = false;
        if !std::mem::take(&mut self.pressing) {
            return None;
        }
        let chosen = self.tree.0.list().chosen().cloned();
        let source = rows::of(&self.listed, (chosen.as_ref(), self.on_button.as_ref()));
        let event = self.tree.0.release(&source).event?;
        self.action_of(event)
    }
}

/// The fold `item`'s folder makes (a group's, a session's or its window's, a section's).
fn fold_of(item: &Item) -> Option<PickerAction> {
    match item {
        Item::Group { id, .. } => Some(PickerAction::ToggleGroup(*id)),
        Item::Session { id, .. } => Some(PickerAction::ToggleSession(*id)),
        Item::SessionWindow { session, index, count, .. } if *count > 0 => {
            Some(PickerAction::ToggleSessionWindow(*session, *index))
        }
        _ => item.section().map(PickerAction::ToggleSection),
    }
}

impl ProjectsPicker {
    /// The filter field, at the top of `area` (with × when it has text); returns it.
    fn paint_filter(&mut self, area: Rect, pen: &mut ui_components::ds::ScenePen<'_, '_>) -> Rect {
        let ui_components::ds::ScenePen { scene, text, icons, ds: ctx } = pen.lend();
        let field = Rect::new((area.min_x(), area.min_y()), (area.size.width, ctx.px(FIELD_H)));
        let layer = scene.push_layer(None);
        let files_mode = !self.items.iter().any(|i| {
            matches!(i, Item::Project { .. } | Item::Group { .. } | Item::HistoryHeader(_))
        });
        let placeholder = i18n::t(if files_mode { "home.filter_files" } else { "home.filter" });
        // Its caret only while it has the keys (the project panel's search may have them).
        self.query.paint(
            &mut Pen { layer, text, icons, ds: ctx },
            (field, self.focused),
            &placeholder,
        );
        field
    }
}

#[cfg(test)]
#[path = "../tests/unit/projects_picker.rs"]
mod tests;
