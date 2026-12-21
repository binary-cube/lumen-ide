//! Composition of the main screen: the project tree, the tabs with editors, the find bar
//! and the status bar.
//!
//! It knows nothing about the window or the renderer (the app handles dialogs and the
//! clipboard), so it is also used for `--snapshot`.

mod state;
pub use code::navigation::Related;
pub use editor::toolbars::BAR_MENU;
pub use files::drop::{DropAction, skipped_message};
pub use files::locking::LockState;
pub use menus::states::RowState;
pub use ports::{Disk, Ports};
pub(crate) use project::groups::{RECENT_MENU, delete_project_dialog};
pub use results::MouseResult;
pub(crate) use results::cursor_icon;
use results::picker_result;
pub use running::RunningRequest;
use state::*;
pub(crate) use state::{Confirming, FilesClipboard};
pub use status::STATUS_MENU;
use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
pub use tools::side_panel::PANEL_MENU;
pub use tools::windows::TOOL_VIEW_MENU;
pub use viewers::{PagePopup, Sight, TAB_VIEW_MENU, VIEW_MENU};
pub use window::menu::WINDOW_MENU;
pub use workbench_model::split_tree::Split;

use code_intelligence::LanguageIntelligence;
use document::{
    Document, Encoding, FindState, Indent, LineEnding, Motion, SaveCleanup, SearchQuery, commands,
    open_document, save_document,
};
use i18n::tr;
use icons::{IconId, Icons};
use kernel::{DocumentId, LanguageId, Memo, PhysicalSize, Point, Purge, Rect, Rgba};
use languages::SNIFF_BYTES;
use platform_api::CursorIcon;
use render_api::{Quad, Scene};
use settings_model::{Charset, EndOfLine, IndentStyle, editorconfig};
use syntax_ts::{
    DocumentSyntax, HighlightSpan, Highlighter, ScopeKey, SyntaxWorker, parse_document,
};
use text_layout::{FontFamily, TextSystem};
use theming::ResolvedTheme;
use ui_kit::{draw_icon, draw_text};
use ui_workbench::{
    Breadcrumbs, ColorSpan, CompletionPopup, Crumb, Decorations, EditorView, FindBar, FindField,
    FindHit, Folds, Navigation, Orientation, Palette, PanelAction, PanelHeader, ProjectsAction,
    ProjectsPicker, RecentProject, ScrollbarStyle, SettingsAction, SettingsModel, SettingsView,
    Splitter, SplitterStyle, StatusBar, StatusItem, TabBar, TabHit, TabTitle, ToolButton,
    ToolStrip, ToolStripStyle, TopBar, TopBarHit, TopBarModel,
};
use workspace::{FileTree, NodeKind, PathQuery, PathResults, open_project};

use crate::modules::LanguageSupport;
use crate::resources::Sample;
use overlays::Overlay;
use overlays::stack::OverlayKind;
use project::data::ProjectData;

/// What a tab's syntax colors were computed for: the document version, the parse number,
/// the theme generation and the area (slightly larger than the visible one).
#[derive(Debug, Clone, PartialEq)]
struct HighlightKey {
    version: u64,
    parses: u64,
    theme: u64,
    range: std::ops::Range<usize>,
    /// The long rows' drawn parts highlighted (`None`: `range` whole).
    windows: Option<Vec<std::ops::Range<usize>>>,
}

/// What the breadcrumbs depend on: the document, its version, the cursor, its symbols,
/// whether the editor shows, the title, the theme (the icon's color) and the file icon set.
type CrumbKey = (DocumentId, u64, usize, Option<u64>, bool, String, u64, Option<u8>);

/// What the colors written in code were searched for: the document, the version, the visible area.
type SwatchKey = (DocumentId, u64, std::ops::Range<usize>);

/// The colors written on the visible lines: (line, color) for the gutter and the literal
/// (absolute range), for the picker.
#[derive(Debug, Default)]
struct Swatches {
    lines: Vec<(u32, Rgba)>,
    literals: Vec<code_intelligence::ColorLiteral>,
}

/// The default width of the project panel and its limits, in logical pixels.
mod appearance;
mod caches;
mod chrome;
mod construct;
mod copy_paste;
mod corner;
mod dividers;
mod editing;
mod emphasis;
mod everywhere;
mod files;
mod frame_askers;
mod groups;
mod home;
mod host;
mod idle;
mod input;
mod menus;
mod overlays;
mod paint;
mod paint_phases;
mod ports;
mod preview_split;
mod previews;
mod results;
mod running;
mod saving;
mod search;
mod session;
mod splits;
mod status;
mod tab_menu;
mod task_data;
mod theme_decorations;
mod tree;
mod viewers;

use code::syntax::{ScopeStyle, scope_color};
use viewers::paint_viewer;
pub(crate) mod code;
mod editor;
mod find;
mod occurrences;
mod project;
mod text;
mod tools;
mod window;
mod zoom;

const TREE_WIDTH: f32 = 280.0;
/// Below this, the header (title + buttons) no longer fits.
const TREE_MIN_WIDTH: f32 = 250.0;
/// The gap between the breadcrumb (or the find strip) and the editor, in logical pixels:
/// the current line doesn't touch the bar.
const EDITOR_GAP: f32 = 4.0;
/// The strip between the tree and the card, where the separator sits.
const SPLITTER_WIDTH: f32 = 16.0;
/// The bottom dock's share of the window's height until it's dragged in the project: a
/// result shows ~8–10 rows below its bars; the editor above keeps at least
/// [`EDITOR_MIN_SHARE`].
const BOTTOM_SHARE: f32 = 0.45;
const EDITOR_MIN_SHARE: f32 = 0.30;
/// The minimum height of the bottom dock (logical).
const TERMINAL_MIN_HEIGHT: f32 = 140.0;
/// The main card's distance from the window edges and the corner radius (logical).
const CARD_MARGIN: f32 = 8.0;
/// How long the hidden top bar takes to come down or go (full screen).
const TOP_BAR_REVEAL: std::time::Duration = std::time::Duration::from_millis(160);
const CARD_RADIUS: f32 = ui_workbench::ds::radius::CARD;
/// The width of the right side panel (logical pixels).
const SIDE_PANEL_WIDTH: f32 = 300.0;
const SIDE_PANEL_MIN: f32 = 220.0;

/// An editing key, after the keymap shortcuts have already been handled.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditKey {
    Move { motion: Motion, extend: bool },
    Enter { shift: bool },
    Backspace { word: bool },
    Delete,
    Tab { shift: bool },
    Escape,
}

/// The folding commands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FoldCommand {
    /// Collapses the innermost region around the cursor.
    Fold,
    Unfold,
    FoldAll,
    UnfoldAll,
}

/// Dragging the mouse after a multi-click extends by whole words or lines.
#[derive(Debug, Clone, PartialEq, Eq)]
enum DragUnit {
    Word {
        origin: std::ops::Range<usize>,
        word_chars: &'static str,
    },
    Line {
        origin: std::ops::Range<usize>,
    },
    /// ⌥ + drag: column selection from (line, column).
    Column {
        anchor: (usize, usize),
    },
}

/// The symbol under the mouse with ⌘ (Ctrl) held: it can be clicked to go to its declaration.
#[derive(Debug, Clone)]
struct DefinitionLink {
    tab: usize,
    range: std::ops::Range<usize>,
    /// The destination (e.g. `User.php:12`); `None` if the symbol has no known declaration.
    label: Option<String>,
    /// Where a document link leads (a URL, a file named in quotes), when it's one.
    target: Option<code_intelligence::links::LinkTarget>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Focus {
    Editor,
    Find,
    /// A tool window's view at the bottom (the Git log): its keys.
    Panel,
    /// A side panel (clicked into: its keys, its text — the Task Manager's filter).
    Side(ui_workbench::Dock),
}

/// What the choice list (`ChoiceMenu`) is for.
#[derive(Default)]
enum ChoicePurpose {
    #[default]
    None,
    /// "Copy": the values copied.
    Copy(Vec<String>),
    /// A module's list: what to do with the chosen row.
    Contributed(workbench_model::OnChoice),
    /// A navigation's list (implementations, a hierarchy): where each row leads.
    Navigate(Vec<code::navigation::NavRow>),
    /// The code actions at the cursor: what each row does.
    Actions(Vec<code::context_actions::ContextAction>),
    /// The file's language, encoding, line terminator or indentation: what each row sets.
    /// A file's format: what each row does, to the document the list was opened for.
    Format(DocumentId, Vec<files::format::FormatPick>),
}

impl std::fmt::Debug for ChoicePurpose {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::None => "None",
            Self::Copy(_) => "Copy",
            Self::Contributed(_) => "Contributed",
            Self::Navigate(_) => "Navigate",
            Self::Actions(_) => "Actions",
            Self::Format(..) => "Format",
        })
    }
}

mod tab;
use files::disk::*;
use tab::icon::*;
use tab::*;
use text::util::*;

/// What the status bar's cursor position is computed from: the document, its version, the
/// primary cursor (head, anchor), the number of cursors, the tab width.
type StatusCursorKey = (DocumentId, u64, usize, usize, usize, u32);

/// The thickness of the strip between split groups (logical pixels), with the handle in the
/// middle.
const SPLIT_GAP: f32 = 10.0;

/// Which project, and which state of its files, a panel was given.
/// The project a panel was given (by its identity), its files' generation, its index.
type ProjectKey = (kernel::ProjectId, u64, usize);

/// The themes for the configurator (the app's, every window's), given the project's own
/// theme: read only when it's opened.
pub(crate) type ThemeSource = std::rc::Rc<dyn Fn(Option<&str>) -> theming::studio::StudioInput>;

/// Reads the system clipboard's files.
pub(crate) type ReadFiles = std::rc::Rc<dyn Fn() -> Vec<PathBuf>>;
/// Puts files on the system clipboard.
pub(crate) type WriteFiles = std::rc::Rc<dyn Fn(&[PathBuf])>;
/// Reads the system clipboard's image.
pub(crate) type ReadImage = std::rc::Rc<dyn Fn() -> Option<workbench_model::ClipboardImageReader>>;

/// The project panel, the app's own tool window (on the left).
pub const PROJECT_TOOL: &str = workbench_model::PROJECT_PANEL;

#[derive(Debug)]
pub struct Workbench {
    palette: Palette,
    /// The window's renderer draws backdrop blurs (else Glass backdrops are drawn simple).
    blur: bool,
    /// What draws the window (`wgpu / Metal / Apple M3`), for the resources.
    renderer: Option<String>,
    /// The disk, the session and settings stores, watching: the domain's ports.
    ports: Ports,
    project: Option<FileTree>,
    tabs: Vec<Tab>,
    active: usize,
    tab_bar: TabBar,
    status: StatusBar,
    /// The editor area takes the window: what it hid, brought back after.
    editor_full: Option<editor::full::Hidden>,
    /// Who has the keys: set only through [`Self::move_focus`].
    focus: Focus,
    /// How many times the focus was moved ([`Self::focus_moves`]).
    focus_moves: u64,
    code_font: FontFamily,
    next_untitled: u32,
    size: PhysicalSize,
    scale: f32,
    editor_area: Rect,
    /// The rounded card that holds the tabs and the editor.
    card: Rect,
    support: Arc<LanguageSupport>,
    /// Background parsing; without it (e.g. `--snapshot`), parsing is synchronous.
    worker: Option<SyntaxWorker>,
    highlighter: Highlighter,
    spans: Vec<HighlightSpan>,
    colors: Vec<ColorSpan>,
    theme: Option<ResolvedTheme>,
    /// The color of each syntax capture in the active theme (cleared when the theme changes).
    scope_colors: HashMap<ScopeKey, Option<ScopeStyle>>,
    /// The environment's look (`code::levels::warm_generation`) the project's levels were loaded
    /// with.
    levels_warmed: u64,
    /// Incremented on each new theme (invalidates the cached syntax colors).
    theme_generation: u64,
    /// The files' icons by name (the tabs', the breadcrumbs', the status bar's).
    file_icons: FileIcons,
    /// The window's usage (the process and the estimated GPU memory), shown in the status bar.
    resources: Option<(Sample, Option<render_api::GpuMemory>)>,
    /// The last minute of them (the bar's meter and its window's graphs).
    resource_trail: status::ResourceTrail,
    /// The resources window pinned (the setting, read once; `None`: not yet).
    resources_pinned: Option<bool>,
    /// The widths the side panels' headers needed when they were last laid out for them.
    laid_for_headers: Vec<f32>,
    icons: Arc<Icons>,
    drag_unit: Option<DragUnit>,
    settings: SettingsView,
    settings_model: SettingsModel,
    /// The language chosen on the settings' Languages page (`None`: its first).
    settings_language: Option<String>,
    /// "Copy": the ways to copy a file's path / reference, with previews.
    choice_menu: ui_workbench::ChoiceMenu,
    /// A dropdown's list a bar asked for (`ToolbarAction::List`): the shared picker, the
    /// field it opened under, and each row's command (back to the bar).
    dropdown_list: ui_workbench::picker::Picker,
    dropdown_anchor: kernel::Rect,
    dropdown_ids: Vec<String>,
    /// The right-click menu (drawn by us, the same on every system).
    context_menu: ui_workbench::ContextMenu,
    /// The app's menus in a drawer from the window's bar: made when it first opens, gone
    /// once it has slid out.
    menu_drawer: Option<Box<ui_workbench::MenuDrawer>>,
    /// What the open choice list is for (what its rows do).
    choice_purpose: ChoicePurpose,
    /// The notifications drawn (their layout, where each went, what's under the mouse);
    /// what they are is the project's (`data.notifications`).
    toasts: ui_workbench::toast::ToastStack,
    /// The hint shown (a module's, see `hints`), its card as last drawn, and whether it has
    /// the keyboard (clicked).
    hint: Option<workbench_model::HintTour>,
    /// Tabs tinted to draw the eye (a hint is about one).
    tab_tints: tab::tints::TabTints,
    /// The tab the shown hint is about (its identity), found as it showed.
    hint_tab: Option<u128>,
    hint_card: ui_workbench::hint_card::HintCard,
    hint_focused: bool,
    /// A status bar item's window (the file's details, the resources).
    status_popover: ui_workbench::status_popover::StatusPopover,
    /// The pictures drawn in place of the pages a window is open over (page id, picture):
    /// the app's, given after each frame they change.
    page_pictures: Vec<(u128, render_api::ImageData)>,
    /// The windows over the editor were drawn last on the layer over the system's web pages
    /// (nothing of the window under them there: a toast can't blur it).
    overlays_floating: bool,
    /// The popups over the pages the app draws.
    page_popups: Vec<PagePopup>,
    /// The accessibility trees of the pages the app draws (while a screen reader runs).
    page_access: Vec<(u128, platform_api::PageAccess)>,
    /// The pages can have holes (what floats over them shows through): the window's say.
    page_holes_ok: bool,
    /// The resources pinned: their pills in the editor's corner (apart from the window a
    /// bar item opens over it, which they never keep from opening).
    resource_pills: ui_workbench::status_popover::StatusPopover,
    /// When time last passed for them (a frame).
    toast_clock: Option<std::time::Instant>,
    /// Files from the system's file manager dragged over the window.
    file_drop: Option<files::drop::FileDropHover>,
    /// Where this window's notifications show instead of the setting (the tests).
    toast_position: Option<workbench_model::ToastPosition>,
    /// A search opened a file with a place in its text (`User.php:12:5`): the cursor goes
    /// there once the file is shown (0-based line, column).
    pending_goto: Option<(u32, u32)>,
    /// A place in a file to go to before the next frame (a navigation list's row chosen, a
    /// file read meanwhile whose opening asked for it).
    pending_place: Option<(PathBuf, files::place::Place)>,
    /// What a menu's commands act on (what was right-clicked), instead of the keyboard's.
    menu_context: Option<workbench_model::ActionContext>,
    /// The menu's target file's text read from disk (not open): read once while the menu
    /// asks its commands whether they apply, not once per command.
    menu_text: std::cell::RefCell<Option<(PathBuf, Arc<str>)>>,
    /// Whether the menu's target file (not open) is text, looked at once per menu.
    menu_probe: std::cell::RefCell<Option<(PathBuf, bool)>>,
    /// The status bar's cursor position, by what it was computed from.
    status_cursor: std::cell::RefCell<Memo<StatusCursorKey, (usize, String)>>,
    /// The About window.
    about: ui_workbench::AboutView,
    /// The text size in the editor (1 = 100%), for all tabs.
    editor_zoom: f32,
    /// The theme chosen only for the window's project (from the session).
    project_theme: Option<String>,
    /// The language version picker (popover from the status bar) and its language.
    level_language: Option<LanguageId>,
    /// The entries moved or removed by anyone, heard (the tabs follow).
    entry_changes: files::entry_events::EntryChanges,
    /// Work going on, shown in the status bar (by id).
    progress: Vec<(&'static str, workbench_model::Progress)>,
    /// The system clipboard's files (set by the window).
    files_clipboard: Option<FilesClipboard>,
    /// When the project's session is saved (the last one saved; frozen while the tabs are
    /// being closed: closing the window doesn't overwrite the session with an empty one).
    session: workbench_model::SessionKeeper,
    /// Where project sessions are kept (`<project dir>/session.toml`).
    sessions: session::QueuedSessions,
    /// The project's recent files, written in the background.
    recent_writes: files::recent_writes::QueuedRecentFiles,
    /// The open project's data (indexes, caches, histories): replaced as a whole when
    /// another project is opened, so nothing is left over from the previous one.
    data: ProjectData,
    /// The last sweep for unseen tabs' syntax trees (see `release_unseen_syntax`).
    syntax_swept: std::time::Instant,
    /// How long the first frames' parts took.
    pub(crate) paint_phases: paint_phases::PaintPhases,
    /// A request for the app produced by keys (e.g. Enter on a project in the list).
    request: Option<MouseResult>,
    /// A module asked about its work still running before restarting it (a reconnect): the
    /// app asks once the current input is handled.
    running_request: Option<running::RunningRequest>,
    /// What the active view asked for with a command run on it that needs the text system
    /// (opening a file at a line): done at its next action's turn.
    held_view_action: Option<ui_workbench::ViewerAction>,
    /// What the bottom views' background work prepared, to be done at this wake.
    panel_actions: Vec<ui_workbench::ViewerAction>,
    /// What the side panels' polls prepared, to be done at this wake.
    side_actions: Vec<ui_workbench::ToolPanelAction>,
    /// ⌘ (Ctrl) is held down: the symbols under the mouse become links to their declaration.
    /// ⌘⌥ (Ctrl+Alt) is held: the mouse wheel zooms.
    wheel_zoom: bool,
    link_mode: bool,
    link: Option<DefinitionLink>,
    /// The active document's byte under the pointer (on its text): a hidden part there is
    /// shown.
    pointer_text: Option<(DocumentId, usize)>,
    /// The tooltips (a single layer, above everything).
    tooltips: ui_workbench::Tooltips,
    /// What the parts drawn in the last frame wished (a list appearing asks for its own
    /// frames: `render_api::FrameWish`), the main scene's and the floating one's joined.
    /// When that frame was done drawing: a wish stamped before it (now, while drawing) is a
    /// movement, one after it a frame for later.
    painted_at: Option<std::time::Instant>,
    painted_wish: render_api::FrameWish,
    /// The error under the mouse (its index in the tab) and the mouse position, for the tooltip.
    error_tip: Option<(usize, Point)>,
    /// The card explaining the code under the mouse (a signature, a syntax).
    code_hover: ui_workbench::CodeHover,
    /// The text a language inserted as a character was typed, that the next one may take
    /// back: the document, its version and the cursor after it, and those characters.
    typed_insert: Option<(kernel::DocumentId, u64, usize, &'static [char])>,
    /// The document the frameworks last checked: its id, its version, their models'
    /// generations (summed) — checked again when one changes.
    framework_checked: Option<(kernel::DocumentId, u64, u64)>,
    /// The modules' status signs as last drawn (a change: drawn again).
    shown_indicators: Vec<workbench_model::Indicator>,
    /// The projects open in the app's windows (this one's marked), as the app tells.
    project_windows: Vec<workbench_model::ProjectWindow>,
    /// A module asked for this window's picture (taken before the next frame).
    capture_wanted: bool,
    /// The signature of the call being typed.
    param_hint: ui_workbench::ParamHint,
    /// When the text was last changed (automatic saving waits for a pause).
    last_edit: Option<std::time::Instant>,
    /// When a locked tab's edit was last refused with a word to the user (said once a
    /// while, not on every key).
    lock_hint: Option<std::time::Instant>,
    /// Watches files created / deleted / renamed, for the tree.
    tree_watcher: Option<Box<dyn workspace::FileWatcher>>,
    /// Watches the files open outside the project (or with none open): their writes, for
    /// their tabs ([`files::outside`]).
    outside_watcher: Option<files::outside::OutsideWatch>,
    completion: CompletionPopup,
    /// The text replaced by the chosen suggestion.
    completion_replace: Option<std::ops::Range<usize>>,
    /// The open list came from a module's assist, of this generation: made again when it
    /// changes (the columns it asked for came).
    completion_assist: Option<u64>,
    /// Opened projects are recorded in the recent list (but not in `--snapshot`).
    remember_projects: bool,
    waker: Option<Waker>,
    /// What the modules' services follow of the window itself (a project in it or not):
    /// let go with it.
    window_subscriptions: Vec<kernel::Subscription>,
    /// The automatic saves being written on the worker.
    saving: saving::Saving,
    /// The document links' candidate files the disk was asked about, for one version of one
    /// document (⌘ over its words): whether each is a file.
    link_files: Option<((DocumentId, u64), HashMap<PathBuf, bool>)>,
    /// Files changed on disk read again for their tabs on a worker, back here.
    reloads: (
        std::sync::mpsc::Sender<Vec<tree::Reloaded>>,
        std::sync::mpsc::Receiver<Vec<tree::Reloaded>>,
    ),
    /// The open files' stamps being compared on a worker (the window taken again): another
    /// return meanwhile waits for it.
    files_checking: Arc<std::sync::atomic::AtomicBool>,
    /// Files read again in the encoding the user chose, on a worker, back here.
    format_reads: (
        std::sync::mpsc::Sender<files::format::FormatRead>,
        std::sync::mpsc::Receiver<files::format::FormatRead>,
    ),
    /// A large document's selected word searched whole on a worker, back here.
    words: (
        std::sync::mpsc::Sender<occurrences::FoundWords>,
        std::sync::mpsc::Receiver<occurrences::FoundWords>,
    ),
    /// A large document's find searched whole on a worker, back here.
    found: (
        std::sync::mpsc::Sender<find::search::Found>,
        std::sync::mpsc::Receiver<find::search::Found>,
    ),
    clipboard: Option<ClipboardReader>,
    themes: Option<Themes>,
    /// The history of active tabs, for the ← → buttons (closed documents are skipped).
    back: Vec<DocumentId>,
    forward: Vec<DocumentId>,
    /// The navigation bar below the tabs (`file › class › method`).
    breadcrumbs: ui_workbench::Breadcrumbs,
    /// Each segment's target: the declaration offset (`None`: the file).
    /// The breadcrumbs (and each segment's target offset; `None`: the file), for what they
    /// were computed for (see `crumbs`).
    crumbs: Memo<CrumbKey, (Vec<ui_workbench::Crumb>, Vec<Option<usize>>)>,
    /// The colors written on the visible lines: (line, color) for the gutter and the literal
    /// (absolute range), for the picker.
    swatches: Memo<SwatchKey, Swatches>,
    /// Click in a viewer with no action: the following moves go to it (pan).
    viewer_drag: bool,
    /// Where a side panel's dragged files would go in the text (shown while it moves).
    side_drop: Option<editor::dropping::SideDrop>,
    /// A module's view in a modal window (a wizard).
    modal_view: Option<overlays::modal::ModalView>,
    /// The view over every window this one shows, or was asked to ([`everywhere`]).
    everywhere: everywhere::Everywhere,
    /// What modules start after a while without input (Relax mode): each one's watch.
    idle: Vec<workbench_model::IdleWatch>,
    /// Files being brought to disk to be opened (a remote project's).
    fetching: Vec<files::listing::Fetching>,
    /// Files being read on a worker to be shown (`show_file`).
    opening: Vec<files::opening::Opening>,
    /// The file browsed, only while it's being opened (`as_browsed`) or its read is applied:
    /// a tab made for it then is its group's provisional one (plan 117).
    browsing: Option<PathBuf>,
    /// What the Task Manager reads (the app's parts, the modules' reporters).
    task_data: Arc<task_data::AppResources>,
    task_refreshed: Option<std::time::Instant>,
    /// The window is hidden (occluded, minimized): its views are told they're hidden.
    occluded: bool,
    /// The index's memory as last measured, and when (walking it is measured at most every
    /// few seconds, never waiting for the indexer's lock).
    index_memory: std::cell::Cell<Option<(std::time::Instant, u64)>>,
    /// The comparison a view last showed beside it (replaced by the next one).
    beside_compare: Option<PathBuf>,
    /// The top bar, the tint and the window controls.
    chrome: chrome::Chrome,
    /// The open dialog and its answer.
    dialogs: overlays::dialogs::Dialogs,
    /// The empty screen, the projects modal and the recent projects.
    home: home::HomeScreen,
    /// The editor groups (split) and their separators.
    editors: groups::EditorGroups,
    /// The tool strips, the side panels and the bottom tool windows.
    tools: tools::area::ToolArea,
    /// The docks' separators' state of use (see `dividers`).
    dividers: ui_workbench::control::Controls,
    /// The region being worked in, emphasized while a module asks (Focus mode).
    emphasis: emphasis::WindowEmphasis,
    /// A test's folders (its project), removed when the window goes: the last field, so
    /// what's above it has let them go ([`Self::keep`]).
    #[cfg(test)]
    kept: Vec<kernel::Scratch>,
}

impl Workbench {
    // ─── The tree: changes on disk, new files / directories ───

    /// The window's title: the project, the active file, the app.
    pub fn title(&self) -> String {
        // Long names cut in the middle: the Dock's and the taskbar's menus show the whole
        // title on one line.
        let file = self.tabs.get(self.active).map(|t| {
            let dirty = if t.is_dirty() { "● " } else { "" };
            format!("{dirty}{}", kernel::text::shorten_middle(&t.title(), TITLE_FILE))
        });
        let project = self
            .project
            .as_ref()
            .map(|p| kernel::text::shorten_middle(p.name(p.root()), TITLE_PROJECT).into_owned());
        let app = kernel::brand::NAME;
        match (file, project) {
            // The project first: the Dock's and the taskbar's window lists group by it.
            (Some(f), Some(p)) => format!("{p} — {f} — {app}"),
            (Some(f), None) => format!("{f} — {app}"),
            (None, Some(p)) => format!("{p} — {app}"),
            (None, None) => app.to_owned(),
        }
    }

    pub fn resize(&mut self, size: PhysicalSize, scale: f32) {
        self.size = size;
        self.scale = scale;
        self.layout();
    }

    // ─── Editing ───

    fn push_tab(&mut self, mut tab: Tab) {
        tab.view.set_zoom(self.editor_zoom);
        // Read-only on disk, or the same file already open locked: it opens locked.
        self.lock_on_open(&mut tab);
        // A cancelled close (or a new file after it): the session is tracked again.
        self.session.thaw();
        if let Some(path) = tab.doc.path().map(Path::to_path_buf) {
            self.remember_file(&path);
        }
        // A file browsed leaves the keys where the browsing goes on (a list's rows).
        if !self.place_tab(tab) {
            self.move_focus(Focus::Editor);
        }
        self.tab_bar.reveal_active();
        self.layout();
    }

    /// The keys given to `focus` (a click, a command, a tab opened), counted as a move even
    /// when it had them: what holds the keyboard outside the workbench (a page the app
    /// draws) gives it back.
    fn move_focus(&mut self, focus: Focus) {
        Self::focus_to(&mut self.focus, &mut self.focus_moves, focus);
    }

    /// [`Self::move_focus`] on the fields alone, where another part of the workbench is
    /// borrowed meanwhile (a tab, a side panel).
    fn focus_to(focus: &mut Focus, moves: &mut u64, to: Focus) {
        *focus = to;
        *moves = moves.wrapping_add(1);
    }

    /// How many times the focus was moved: another count than last seen, and the app's
    /// focus went elsewhere since.
    pub fn focus_moves(&self) -> u64 {
        self.focus_moves
    }
}

/// What the empty screen's files were made for: the query, the project, its files'
/// generation, its recent files (count, latest), its path index and the look (the theme
/// generation, the file icon set and style).
type HomeKey = (
    String,
    kernel::ProjectId,
    u64,
    usize,
    Option<PathBuf>,
    usize,
    (u64, Option<u8>, icons::IconLook),
);

/// The empty screen's files and whether they were found (a filter) or are the recent ones.
type HomeFiles = (Vec<ui_workbench::HomeFile>, bool);

/// How many file names [`FileIcons`] remembers per generation.
const FILE_ICONS_LIMIT: usize = 256;

/// The files' icons and colors by name ([`file_icon`]: the language rules, then the icon
/// set's lookup), remembered for what they were found for: the theme, the file icon set
/// and the icons' look (shared by the windows, changed from any of them). The tabs, the
/// breadcrumbs and the status bar ask for them on every frame.
#[derive(Debug)]
struct FileIcons {
    stamp: (u64, Option<u8>, icons::IconLook),
    icons: kernel::GenerationalCache<Box<str>, (IconId, Rgba)>,
}

/// The language level menu (built by the app as a native menu).
#[derive(Debug, Clone)]
pub struct LevelMenu {
    pub language: LanguageId,
    pub name: String,
    pub levels: Vec<&'static str>,
    /// The project's level.
    pub project: String,
    /// The active file's own level, if it has one.
    pub file: Option<String>,
    pub file_name: Option<String>,
    pub auto: bool,
    pub detected: Option<String>,
    /// Where the detected level comes from (e.g. `composer.json`, `php 8.3.6`).
    pub source: Option<String>,
}

/// The prefix of the virtual tabs' extensions (modules' views use it too).
pub const VIRTUAL_EXT_PREFIX: &str = "view-";

/// The information in the About window.
fn about_lines(modules: usize) -> Vec<String> {
    let os = match std::env::consts::OS {
        "macos" => "macOS",
        "windows" => "Windows",
        "linux" => "Linux",
        other => other,
    };
    vec![
        i18n::t("about.tagline"),
        i18n::tr!("about.modules", count = modules as i64),
        format!("{os} · {} · wgpu", std::env::consts::ARCH),
    ]
}

/// A test's folder as the app keeps paths: canonical (macOS' `/private/var`), in Windows'
/// usual form (`C:\…`, not the `\\?\C:\…` `canonicalize` gives).
#[cfg(test)]
pub(crate) fn canonical(path: &Path) -> PathBuf {
    files::disk::simplify_path(path.canonicalize().unwrap_or_else(|_| path.to_path_buf()))
}

#[cfg(test)]
#[path = "../../tests/unit/workbench.rs"]
pub(crate) mod tests;

/// The most characters of the active file's and of the project's names in the window's
/// title (cut in the middle beyond).
const TITLE_FILE: usize = 48;
const TITLE_PROJECT: usize = 40;
