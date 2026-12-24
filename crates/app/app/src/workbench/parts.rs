//! The workbench's parts that go together, each kept as one: shown, changed and let go as
//! a whole, named in the workbench by what it is (`self.completion.popup`, `self.toasts.stack`).

use super::*;

mod editing;
mod window;
pub(in crate::workbench) use editing::*;
pub(in crate::workbench) use window::*;

/// The list of a field's choices open over the window: the shared picker, the field it hangs under, the ids its rows stand for.
#[derive(Default)]
pub(in crate::workbench) struct OpenDropdown {
    /// A dropdown's list a bar asked for (`ToolbarAction::List`): the shared picker, the
    /// field it opened under, and each row's command (back to the bar).
    pub(in crate::workbench) list: ui_workbench::picker::Picker,
    pub(in crate::workbench) anchor: kernel::Rect,
    pub(in crate::workbench) ids: Vec<String>,
}

impl std::fmt::Debug for OpenDropdown {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OpenDropdown").finish_non_exhaustive()
    }
}

/// The completion shown at the caret: its list, the text a choice replaces, the assist asked last.
#[derive(Default)]
pub(in crate::workbench) struct Completion {
    pub(in crate::workbench) popup: CompletionPopup,
    /// The text replaced by the chosen suggestion.
    pub(in crate::workbench) replace: Option<std::ops::Range<usize>>,
    /// The open list came from a module's assist, of this generation: made again when it
    /// changes (the columns it asked for came).
    pub(in crate::workbench) assist: Option<u64>,
}

impl std::fmt::Debug for Completion {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Completion").finish_non_exhaustive()
    }
}

/// The symbols under the mouse as links to their declaration while ⌘ (Ctrl) is held: the mode, the link shown, what the disk said of the candidate files.
#[derive(Default)]
pub(in crate::workbench) struct Links {
    pub(in crate::workbench) mode: bool,
    pub(in crate::workbench) shown: Option<DefinitionLink>,
    /// The document links' candidate files the disk was asked about, for one version of one
    /// document (⌘ over its words): whether each is a file.
    pub(in crate::workbench) files: Option<((DocumentId, u64), HashMap<PathBuf, bool>)>,
    /// The candidates not known yet, asked of the disk on a worker (all of one hover at
    /// once): never on the UI thread.
    pub(in crate::workbench) asking: kernel::work::Pending<LinkFiles>,
    /// Where the mouse was last with ⌘ held: the link found again there once the disk
    /// answered, and whether an answer came since.
    pub(in crate::workbench) point: Option<Point>,
    pub(in crate::workbench) answered: bool,
}

/// What the disk said of a document's link candidates: for which version of which document,
/// and whether each path is a file.
pub(in crate::workbench) type LinkFiles = ((DocumentId, u64), Vec<(PathBuf, bool)>);

impl std::fmt::Debug for Links {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Links").finish_non_exhaustive()
    }
}

/// The notifications floating over the window: their stack, the clock they're timed by, where they go.
#[derive(Default)]
pub(in crate::workbench) struct Toasts {
    /// The notifications drawn (their layout, where each went, what's under the mouse);
    /// what they are is the project's (`data.notifications`).
    pub(in crate::workbench) stack: ui_workbench::toast::ToastStack,
    /// When time last passed for them (a frame).
    pub(in crate::workbench) clock: Option<std::time::Instant>,
    /// Where this window's notifications show instead of the setting (the tests).
    pub(in crate::workbench) position: Option<workbench_model::ToastPosition>,
}

impl std::fmt::Debug for Toasts {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Toasts").finish_non_exhaustive()
    }
}

/// What the app uses, in the status bar: the last sample (with the GPU's memory), its trail, whether it's pinned, its window of pills.
#[derive(Default)]
pub(in crate::workbench) struct Resources {
    /// The window's usage (the process and the estimated GPU memory), shown in the status bar.
    pub(in crate::workbench) sample: Option<(Sample, Option<render_api::GpuMemory>)>,
    /// The last minute of them (the bar's meter and its window's graphs).
    pub(in crate::workbench) trail: status::ResourceTrail,
    /// The resources window pinned (the setting, read once; `None`: not yet).
    pub(in crate::workbench) pinned: Option<bool>,
    /// The resources pinned: their pills in the editor's corner (apart from the window a
    /// bar item opens over it, which they never keep from opening).
    pub(in crate::workbench) pills: ui_workbench::status_popover::StatusPopover,
}

impl std::fmt::Debug for Resources {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Resources").finish_non_exhaustive()
    }
}

/// What the window shows of the web pages: the pictures in place of those a window is open over, their popups, their trees for a screen reader, whether their holes were cut.
#[derive(Default)]
pub(in crate::workbench) struct PagePictures {
    /// The pictures drawn in place of the pages a window is open over (page id, picture):
    /// the app's, given after each frame they change.
    pub(in crate::workbench) pictures: Vec<(u128, render_api::ImageData)>,
    /// The popups over the pages the app draws.
    pub(in crate::workbench) popups: Vec<PagePopup>,
    /// The accessibility trees of the pages the app draws (while a screen reader runs).
    pub(in crate::workbench) access: Vec<(u128, platform_api::PageAccess)>,
    /// The pages can have holes (what floats over them shows through): the window's say.
    pub(in crate::workbench) holes_ok: bool,
}

impl std::fmt::Debug for PagePictures {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PagePictures").finish_non_exhaustive()
    }
}

/// What a context menu being built asked: its context, the text and the probe read for it (kept for one path).
#[derive(Default)]
pub(in crate::workbench) struct MenuAsked {
    /// What a menu's commands act on (what was right-clicked), instead of the keyboard's.
    pub(in crate::workbench) context: Option<workbench_model::ActionContext>,
    /// The menu's target file's text read from disk (not open): read once while the menu
    /// asks its commands whether they apply, not once per command.
    pub(in crate::workbench) text: std::cell::RefCell<Option<(PathBuf, Arc<str>)>>,
    /// Whether the menu's target file (not open) is text, looked at once per menu.
    pub(in crate::workbench) probe: std::cell::RefCell<Option<(PathBuf, bool)>>,
}

impl std::fmt::Debug for MenuAsked {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MenuAsked").finish_non_exhaustive()
    }
}

/// The last frame drawn: when, and what it wished for later.
#[derive(Default)]
pub(in crate::workbench) struct Painted {
    /// What the parts drawn in the last frame wished (a list appearing asks for its own
    /// frames: `render_api::FrameWish`), the main scene's and the floating one's joined.
    /// When that frame was done drawing: a wish stamped before it (now, while drawing) is a
    /// movement, one after it a frame for later.
    pub(in crate::workbench) at: Option<std::time::Instant>,
    pub(in crate::workbench) wish: render_api::FrameWish,
}

impl std::fmt::Debug for Painted {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Painted").finish_non_exhaustive()
    }
}

/// The settings window: its view, its model, the language chosen on its Languages page.
pub(in crate::workbench) struct SettingsWindow {
    pub(in crate::workbench) model: SettingsModel,
    /// The language chosen on the settings' Languages page (`None`: its first).
    pub(in crate::workbench) language: Option<String>,
    pub(in crate::workbench) view: SettingsView,
}

impl std::fmt::Debug for SettingsWindow {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SettingsWindow").finish_non_exhaustive()
    }
}

/// The theme in use (resolved, and its generation: the cached syntax colors follow it), the themes known, the one chosen only for the window's project.
#[derive(Default)]
pub(in crate::workbench) struct Theming {
    /// Incremented on each new theme (invalidates the cached syntax colors).
    pub(in crate::workbench) generation: u64,
    /// The theme chosen only for the window's project (from the session).
    pub(in crate::workbench) project: Option<String>,
    pub(in crate::workbench) all: Option<Themes>,
    pub(in crate::workbench) resolved: Option<ResolvedTheme>,
}

impl std::fmt::Debug for Theming {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Theming").finish_non_exhaustive()
    }
}

/// Where the cursor goes once a file is shown: a place in its text a search found, a place a navigation list's row asked for.
#[derive(Default)]
pub(in crate::workbench) struct GoingTo {
    /// A search opened a file with a place in its text (`User.php:12:5`): the cursor goes
    /// there once the file is shown (0-based line, column).
    pub(in crate::workbench) line: Option<(u32, u32)>,
    /// A place in a file to go to before the next frame (a navigation list's row chosen, a
    /// file read meanwhile whose opening asked for it).
    pub(in crate::workbench) place: Option<(PathBuf, files::place::Place)>,
}

impl std::fmt::Debug for GoingTo {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GoingTo").finish_non_exhaustive()
    }
}

/// The side panels' work at this wake: what their polls prepared, where their dragged files would go in the text.
#[derive(Default)]
pub(in crate::workbench) struct SidePanels {
    /// What the side panels' polls prepared, to be done at this wake.
    pub(in crate::workbench) actions: Vec<ui_workbench::ToolPanelAction>,
    /// Where a side panel's dragged files would go in the text (shown while it moves).
    pub(in crate::workbench) drop: Option<editor::dropping::SideDrop>,
}

impl std::fmt::Debug for SidePanels {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SidePanels").finish_non_exhaustive()
    }
}

/// What the Task Manager reads (the app's parts, the modules' reporters), and when it was last refreshed.
pub(in crate::workbench) struct TaskData {
    /// What the Task Manager reads (the app's parts, the modules' reporters).
    pub(in crate::workbench) data: Arc<task_data::AppResources>,
    pub(in crate::workbench) refreshed: Option<std::time::Instant>,
}

impl std::fmt::Debug for TaskData {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TaskData").finish_non_exhaustive()
    }
}

/// Files moving between the window and the system: the clipboard's files, the open files' stamps being compared, files dragged over the window.
#[derive(Default)]
pub(in crate::workbench) struct FileExchange {
    /// The system clipboard's files (set by the window).
    pub(in crate::workbench) clipboard: Option<FilesClipboard>,
    /// The open files' stamps being compared on a worker (the window taken again): another
    /// return meanwhile waits for it.
    pub(in crate::workbench) checking: Arc<std::sync::atomic::AtomicBool>,
    /// Files from the system's file manager dragged over the window.
    pub(in crate::workbench) drop: Option<files::drop::FileDropHover>,
}

impl std::fmt::Debug for FileExchange {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FileExchange").finish_non_exhaustive()
    }
}

/// The editor's room in the window: what taking the whole window hid, its area, its text size (1 = 100%).
#[derive(Default)]
pub(in crate::workbench) struct EditorFrame {
    /// The editor area takes the window: what it hid, brought back after.
    pub(in crate::workbench) full: Option<editor::full::Hidden>,
    pub(in crate::workbench) area: Rect,
    /// The text size in the editor (1 = 100%), for all tabs.
    pub(in crate::workbench) zoom: f32,
}

impl std::fmt::Debug for EditorFrame {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EditorFrame").finish_non_exhaustive()
    }
}

/// Who has the keys (set only through `move_focus`), and how many times the focus moved.
pub(in crate::workbench) struct FocusState {
    /// How many times the focus was moved ([`Self::focus_moves`]).
    pub(in crate::workbench) moves: u64,
    /// Who has the keys: set only through [`Self::move_focus`].
    pub(in crate::workbench) owner: Focus,
}

impl std::fmt::Debug for FocusState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FocusState").finish_non_exhaustive()
    }
}

impl MenuAsked {
    /// Nothing asked: the menu closed (its context and what was read for it let go).
    pub(in crate::workbench) fn clear(&mut self) {
        self.context = None;
        *self.text.get_mut() = None;
        *self.probe.get_mut() = None;
    }
}

impl PagePictures {
    /// The pages' trees let go with the screen reader (nothing held after).
    pub(in crate::workbench) fn clear_access(&mut self) {
        if !self.access.is_empty() {
            self.access = Vec::new();
        }
    }

    /// Page `id`'s tree told to the screen reader, placed in `area` (where the page shows).
    pub(in crate::workbench) fn describe(&self, id: u128, area: kernel::Rect) {
        use ui_kit::access::{self, Described, Role};
        let Some((_, tree)) = self.access.iter().find(|(page, _)| *page == id) else {
            return;
        };
        let Some(_page) = access::open(|| Described::new(Role::Group, "", area)) else { return };
        let nodes = tree.nodes.iter().map(|node| {
            let bounds = node.bounds.offset(area.origin);
            let mut described = Described::new(node.role, node.name.clone(), bounds)
                .state(node.state)
                .key(node.id as u64);
            if let Some(value) = &node.value {
                described = described.value(value.clone());
            }
            if let Some(level) = node.level {
                described = described.level(level.saturating_sub(1));
            }
            (node.id, node.parent, described)
        });
        access::nested(nodes);
    }
}

impl Resources {
    /// Whether the resources' window stays open (read from the settings the first time).
    pub(in crate::workbench) fn is_pinned(&mut self) -> bool {
        *self.pinned.get_or_insert_with(|| {
            crate::config::settings().get(&crate::settings::RESOURCES_PINNED)
        })
    }

    /// The resources' window kept open (or not), saved in the settings.
    pub(in crate::workbench) fn pin(&mut self, pinned: bool) {
        self.pinned = Some(pinned);
        if let Err(e) = crate::config::settings().set(&crate::settings::RESOURCES_PINNED, pinned) {
            tracing::warn!(error = %e, "the resources window's pin wasn't saved");
        }
    }
}

/// The breadcrumbs over the editor: the bar, and its crumbs kept for the cursor's place.
#[derive(Default)]
pub(in crate::workbench) struct Crumbs {
    /// The navigation bar below the tabs (`file › class › method`).
    pub(in crate::workbench) bar: ui_workbench::Breadcrumbs,
    /// Each segment's target: the declaration offset (`None`: the file).
    /// The breadcrumbs (and each segment's target offset; `None`: the file), for what they
    /// were computed for (see `crumbs`).
    pub(in crate::workbench) laid: Memo<CrumbKey, (Vec<ui_workbench::Crumb>, Vec<Option<usize>>)>,
}

impl std::fmt::Debug for Crumbs {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Crumbs").finish_non_exhaustive()
    }
}

/// What the pointer shows over the editor: the tooltips, an error's tip, the code's hover card, the text under it.
#[derive(Default)]
pub(in crate::workbench) struct PointerTips {
    /// The tooltips (a single layer, above everything).
    pub(in crate::workbench) tooltips: ui_workbench::Tooltips,
    /// The error under the mouse (its index in the tab) and the mouse position, for the tooltip.
    pub(in crate::workbench) error: Option<(usize, Point)>,
    /// The card explaining the code under the mouse (a signature, a syntax).
    pub(in crate::workbench) code: ui_workbench::CodeHover,
    /// The active document's byte under the pointer (on its text): a hidden part there is
    /// shown.
    pub(in crate::workbench) over: Option<(DocumentId, usize)>,
}

impl std::fmt::Debug for PointerTips {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PointerTips").finish_non_exhaustive()
    }
}

/// The menus over the window: the choice menu and what it chooses for, the context menu, the menu drawer.
pub(in crate::workbench) struct Menus {
    /// "Copy": the ways to copy a file's path / reference, with previews.
    pub(in crate::workbench) choice: ui_workbench::ChoiceMenu,
    /// What the open choice list is for (what its rows do).
    pub(in crate::workbench) purpose: ChoicePurpose,
    /// The right-click menu (drawn by us, the same on every system).
    pub(in crate::workbench) context: ui_workbench::ContextMenu,
    /// The app's menus in a drawer from the window's bar: made when it first opens, gone
    /// once it has slid out.
    pub(in crate::workbench) drawer: Option<Box<ui_workbench::MenuDrawer>>,
}

impl Default for Menus {
    fn default() -> Self {
        Self {
            choice: Default::default(),
            purpose: ChoicePurpose::None,
            context: Default::default(),
            drawer: None,
        }
    }
}

impl std::fmt::Debug for Menus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Menus").finish_non_exhaustive()
    }
}

/// What follows the disk: the project tree's watcher, the one for the open files outside it.
#[derive(Default)]
pub(in crate::workbench) struct Watchers {
    /// Watches files created / deleted / renamed, for the tree.
    pub(in crate::workbench) tree: Option<Box<dyn workspace::FileWatcher>>,
    /// Watches the files open outside the project (or with none open): their writes, for
    /// their tabs ([`files::outside`]).
    pub(in crate::workbench) outside: Option<files::outside::OutsideWatch>,
}

impl std::fmt::Debug for Watchers {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Watchers").finish_non_exhaustive()
    }
}

/// The status bar and what it shows: its items' popover, the cursor's place kept, the indicators shown, the work in progress.
#[derive(Default)]
pub(in crate::workbench) struct StatusArea {
    pub(in crate::workbench) bar: StatusBar,
    /// A status bar item's window (the file's details, the resources).
    pub(in crate::workbench) popover: ui_workbench::status_popover::StatusPopover,
    /// The status bar's cursor position, by what it was computed from.
    pub(in crate::workbench) cursor: std::cell::RefCell<Memo<StatusCursorKey, (usize, String)>>,
    /// The modules' status signs as last drawn (a change: drawn again).
    pub(in crate::workbench) indicators: Vec<workbench_model::Indicator>,
    /// Work going on, shown in the status bar (by id).
    pub(in crate::workbench) progress: Vec<(&'static str, workbench_model::Progress)>,
}

impl std::fmt::Debug for StatusArea {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("StatusArea").finish_non_exhaustive()
    }
}

/// What the window was asked to do and hasn't yet: a request of a press, the one running, a view's action held, the panels' actions.
#[derive(Default)]
pub(in crate::workbench) struct Actions {
    /// A request for the app produced by keys (e.g. Enter on a project in the list).
    pub(in crate::workbench) request: Option<MouseResult>,
    /// A module asked about its work still running before restarting it (a reconnect): the
    /// app asks once the current input is handled.
    pub(in crate::workbench) running: Option<running::RunningRequest>,
    /// What the active view asked for with a command run on it that needs the text system
    /// (opening a file at a line): done at its next action's turn.
    pub(in crate::workbench) held_view: Option<ui_workbench::ViewerAction>,
    /// What the bottom views' background work prepared, to be done at this wake.
    pub(in crate::workbench) panel: Vec<ui_workbench::ViewerAction>,
}

impl std::fmt::Debug for Actions {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Actions").finish_non_exhaustive()
    }
}

/// Files on their way: listings fetched, files being opened, a folder browsed, a file to compare beside.
#[derive(Default)]
pub(in crate::workbench) struct FileWork {
    /// Files being brought to disk to be opened (a remote project's).
    pub(in crate::workbench) fetching: Vec<files::listing::Fetching>,
    /// Files being read on a worker to be shown (`show_file`).
    pub(in crate::workbench) opening: Vec<files::opening::Opening>,
    /// The file browsed, only while it's being opened (`as_browsed`) or its read is applied:
    /// a tab made for it then is its group's provisional one (plan 117).
    pub(in crate::workbench) browsing: Option<PathBuf>,
    /// The comparison a view last showed beside it (replaced by the next one).
    pub(in crate::workbench) beside_compare: Option<PathBuf>,
}

impl std::fmt::Debug for FileWork {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FileWork").finish_non_exhaustive()
    }
}

/// What the editor's input is in the middle of: a drag's unit, a view dragged, a zoom by the wheel, an insert typed, a framework's check.
#[derive(Default)]
pub(in crate::workbench) struct EditorInput {
    pub(in crate::workbench) drag_unit: Option<DragUnit>,
    /// Click in a viewer with no action: the following moves go to it (pan).
    pub(in crate::workbench) viewer_drag: bool,
    /// ⌘ (Ctrl) is held down: the symbols under the mouse become links to their declaration.
    /// ⌘⌥ (Ctrl+Alt) is held: the mouse wheel zooms.
    pub(in crate::workbench) wheel_zoom: bool,
    /// The text a language inserted as a character was typed, that the next one may take
    /// back: the document, its version and the cursor after it, and those characters.
    pub(in crate::workbench) typed_insert:
        Option<(kernel::DocumentId, u64, usize, &'static [char])>,
    /// The document the frameworks last checked: its id, its version, their models'
    /// generations (summed) — checked again when one changes.
    pub(in crate::workbench) framework_checked: Option<(kernel::DocumentId, u64, u64)>,
}

impl std::fmt::Debug for EditorInput {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EditorInput").finish_non_exhaustive()
    }
}

/// What's kept so it isn't made again each frame: the colors' swatches, the headers' widths laid out, the index's memory last read.
pub(in crate::workbench) struct Memos {
    /// The colors written on the visible lines: (line, color) for the gutter and the literal
    /// (absolute range), for the picker.
    pub(in crate::workbench) swatches: Memo<SwatchKey, Swatches>,
    /// The widths the side panels' headers needed when they were last laid out for them.
    pub(in crate::workbench) header_widths: Vec<f32>,
    /// The index's memory as last measured, and when (walking it is measured at most every
    /// few seconds, never waiting for the indexer's lock).
    pub(in crate::workbench) index_memory: std::cell::Cell<Option<(std::time::Instant, u64)>>,
}

impl Default for Memos {
    fn default() -> Self {
        Self {
            swatches: Memo::default(),
            header_widths: Vec::new(),
            index_memory: std::cell::Cell::new(None),
        }
    }
}

impl std::fmt::Debug for Memos {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Memos").finish_non_exhaustive()
    }
}

/// The window as the system tells it: blurred or not, hidden, floating windows over it, a picture of it wanted, the renderer's name.
pub(in crate::workbench) struct WindowState {
    /// The window's renderer draws backdrop blurs (else Glass backdrops are drawn simple).
    pub(in crate::workbench) blur: bool,
    /// The window is hidden (occluded, minimized): its views are told they're hidden.
    pub(in crate::workbench) occluded: bool,
    /// The windows over the editor were drawn last on the layer over the system's web pages
    /// (nothing of the window under them there: a toast can't blur it).
    pub(in crate::workbench) overlays_floating: bool,
    /// A module asked for this window's picture (taken before the next frame).
    pub(in crate::workbench) capture_wanted: bool,
    /// What draws the window (`wgpu / Metal / Apple M3`), for the resources.
    pub(in crate::workbench) renderer: Option<String>,
}

impl Default for WindowState {
    fn default() -> Self {
        Self {
            blur: true,
            occluded: false,
            overlays_floating: false,
            capture_wanted: false,
            renderer: None,
        }
    }
}

impl std::fmt::Debug for WindowState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WindowState").finish_non_exhaustive()
    }
}

/// What the window keeps of itself for next time: its session, the sessions and recent files waiting to be written, whether projects are remembered.
pub(in crate::workbench) struct Keeping {
    /// When the project's session is saved (the last one saved; frozen while the tabs are
    /// being closed: closing the window doesn't overwrite the session with an empty one).
    pub(in crate::workbench) keeper: workbench_model::SessionKeeper,
    /// Where project sessions are kept (`<project dir>/session.toml`).
    pub(in crate::workbench) queued: session::QueuedSessions,
    /// The project's recent files, written in the background.
    pub(in crate::workbench) recent_writes: files::recent_writes::QueuedRecentFiles,
    /// Opened projects are recorded in the recent list (but not in `--snapshot`).
    pub(in crate::workbench) remember_projects: bool,
}

impl std::fmt::Debug for Keeping {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Keeping").finish_non_exhaustive()
    }
}

/// What follows the project and the other windows: the entries' changes, the idle watches, the project's windows, the window's subscriptions, the scratch folders kept for it.
pub(in crate::workbench) struct Following {
    /// The entries moved or removed by anyone, heard (the tabs follow).
    pub(in crate::workbench) entry_changes: files::entry_events::EntryChanges,
    /// What modules start after a while without input (Relax mode): each one's watch.
    pub(in crate::workbench) idle: Vec<workbench_model::IdleWatch>,
    /// The projects open in the app's windows (this one's marked), as the app tells.
    pub(in crate::workbench) project_windows: Vec<workbench_model::ProjectWindow>,
    /// What the modules' services follow of the window itself (a project in it or not):
    /// let go with it.
    pub(in crate::workbench) subscriptions: Vec<kernel::Subscription>,
    /// A test's folders (its project), removed when the window goes: the last field, so
    /// what's above it has let them go ([`Self::keep`]).
    #[cfg(test)]
    pub(in crate::workbench) scratches: Vec<kernel::Scratch>,
}

impl std::fmt::Debug for Following {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Following").finish_non_exhaustive()
    }
}

/// The tabs' strip: its bar, the tabs tinted, the next untitled file's number.
pub(in crate::workbench) struct TabStrip {
    pub(in crate::workbench) bar: TabBar,
    /// Tabs tinted to draw the eye (a hint is about one).
    pub(in crate::workbench) tints: tab::tints::TabTints,
    pub(in crate::workbench) next_untitled: u32,
}

impl std::fmt::Debug for TabStrip {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TabStrip").finish_non_exhaustive()
    }
}

/// The cards shown over the editor: a hint, the parameters' hint, the About window.
#[derive(Default)]
pub(in crate::workbench) struct Cards {
    /// The hint shown (a module's, see `hints`): its tour, its tab, its card, its keyboard.
    pub(in crate::workbench) hint: overlays::hints::ShownHint,
    /// The signature of the call being typed.
    pub(in crate::workbench) param_hint: ui_workbench::ParamHint,
    /// The About window.
    pub(in crate::workbench) about: ui_workbench::AboutView,
}

impl std::fmt::Debug for Cards {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Cards").finish_non_exhaustive()
    }
}
