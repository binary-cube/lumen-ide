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
pub use tools::rail::RAIL_MENU;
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
mod parts;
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
    /// The disk, the session and settings stores, watching: the domain's ports.
    ports: Ports,
    project: Option<FileTree>,
    tabs: Vec<Tab>,
    active: usize,
    size: PhysicalSize,
    scale: f32,
    /// The rounded card that holds the tabs and the editor.
    card: Rect,
    support: Arc<LanguageSupport>,
    /// The open project's data (indexes, caches, histories): replaced as a whole when
    /// another project is opened, so nothing is left over from the previous one.
    data: ProjectData,
    /// How long the first frames' parts took.
    pub(crate) paint_phases: paint_phases::PaintPhases,
    /// The automatic saves being written on the worker.
    saving: saving::Saving,
    /// The top bar, the tint and the window controls.
    chrome: chrome::Chrome,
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
    /// The list of a field's choices open over the window: the shared picker, the field it hangs under, the ids its rows stand for.
    dropdown: parts::OpenDropdown,
    /// The completion shown at the caret: its list, the text a choice replaces, the assist asked last.
    completion: parts::Completion,
    /// The symbols under the mouse as links to their declaration while ⌘ (Ctrl) is held: the mode, the link shown, what the disk said of the candidate files.
    links: parts::Links,
    /// The notifications floating over the window: their stack, the clock they're timed by, where they go.
    toasts: parts::Toasts,
    /// What the app uses, in the status bar: the last sample (with the GPU's memory), its trail, whether it's pinned, its window of pills.
    resources: parts::Resources,
    /// What the window shows of the web pages: the pictures in place of those a window is open over, their popups, their trees for a screen reader, whether their holes were cut.
    pages: parts::PagePictures,
    /// What a context menu being built asked: its context, the text and the probe read for it (kept for one path).
    menu_asked: parts::MenuAsked,
    /// The last frame drawn: when, and what it wished for later.
    painted: parts::Painted,
    /// The settings window: its view, its model, the language chosen on its Languages page.
    settings_ui: parts::SettingsWindow,
    /// The theme in use (resolved, and its generation: the cached syntax colors follow it), the themes known, the one chosen only for the window's project.
    theming: parts::Theming,
    /// Where the cursor goes once a file is shown: a place in its text a search found, a place a navigation list's row asked for.
    going_to: parts::GoingTo,
    /// The side panels' work at this wake: what their polls prepared, where their dragged files would go in the text.
    side: parts::SidePanels,
    /// What the Task Manager reads (the app's parts, the modules' reporters), and when it was last refreshed.
    task: parts::TaskData,
    /// Files moving between the window and the system: the clipboard's files, the open files' stamps being compared, files dragged over the window.
    file_exchange: parts::FileExchange,
    /// The editor's room in the window: what taking the whole window hid, its area, its text size (1 = 100%).
    editor_frame: parts::EditorFrame,
    /// Who has the keys (set only through `move_focus`), and how many times the focus moved.
    focus: parts::FocusState,
    /// The files gone back from and forward to, newest last.
    history: parts::History,
    /// The breadcrumbs over the editor: the bar, and its crumbs kept for the cursor's place.
    crumbs: parts::Crumbs,
    /// What the pointer shows over the editor: the tooltips, an error's tip, the code's hover card, the text under it.
    tips: parts::PointerTips,
    /// The menus over the window: the choice menu and what it chooses for, the context menu, the menu drawer.
    menus: parts::Menus,
    /// When the text was last edited, and when a locked file's hint was last shown.
    edit_moments: parts::EditMoments,
    /// What follows the disk: the project tree's watcher, the one for the open files outside it.
    watchers: parts::Watchers,
    /// What the workers send back, taken at the poll: the tree's folders read again, a format's reads, the words found, a search's results.
    inboxes: parts::Inboxes,
    /// The syntax colors: the highlighter, the spans and colors of the text shown, the scopes' styles kept, the levels warmed and the language they're for.
    highlighting: parts::Highlighting,
    /// The status bar and what it shows: its items' popover, the cursor's place kept, the indicators shown, the work in progress.
    status_area: parts::StatusArea,
    /// What the window was asked to do and hasn't yet: a request of a press, the one running, a view's action held, the panels' actions.
    actions: parts::Actions,
    /// Files on their way: listings fetched, files being opened, a folder browsed, a file to compare beside.
    file_work: parts::FileWork,
    /// What the editor's input is in the middle of: a drag's unit, a view dragged, a zoom by the wheel, an insert typed, a framework's check.
    editor_input: parts::EditorInput,
    /// The syntax worker, and when the open files' trees were last swept.
    syntax_work: parts::SyntaxWork,
    /// What's kept so it isn't made again each frame: the colors' swatches, the headers' widths laid out, the index's memory last read.
    memos: parts::Memos,
    /// The window as the system tells it: blurred or not, hidden, floating windows over it, a picture of it wanted, the renderer's name.
    window_state: parts::WindowState,
    /// What the window keeps of itself for next time: its session, the sessions and recent files waiting to be written, whether projects are remembered.
    keeping: parts::Keeping,
    /// What follows the project and the other windows: the entries' changes, the idle watches, the project's windows, the window's subscriptions, the scratch folders kept for it.
    following: parts::Following,
    /// The tabs' strip: its bar, the tabs tinted, the next untitled file's number.
    tab_strip: parts::TabStrip,
    /// The cards shown over the editor: a hint, the parameters' hint, the About window.
    cards: parts::Cards,
    /// How the window draws its text and files: the code's font, the files' icons, the icon set.
    look: parts::Look,
    /// The windows over the editor that the app holds itself: a module's modal, the dialogs, Search Everywhere.
    over_editor: parts::OverEditor,
    /// What the app gave the window: its waker, its clipboard's reader.
    from_app: parts::FromApp,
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
        tab.view.set_zoom(self.editor_frame.zoom);
        // Read-only on disk, or the same file already open locked: it opens locked.
        self.lock_on_open(&mut tab);
        // A cancelled close (or a new file after it): the session is tracked again.
        self.keeping.keeper.thaw();
        if let Some(path) = tab.doc.path().map(Path::to_path_buf) {
            self.remember_file(&path);
        }
        // A file browsed leaves the keys where the browsing goes on (a list's rows).
        if !self.place_tab(tab) {
            self.move_focus(Focus::Editor);
        }
        self.tab_strip.bar.reveal_active();
        self.layout();
    }

    /// The keys given to `focus` (a click, a command, a tab opened), counted as a move even
    /// when it had them: what holds the keyboard outside the workbench (a page the app
    /// draws) gives it back.
    fn move_focus(&mut self, focus: Focus) {
        Self::focus_to(&mut self.focus.owner, &mut self.focus.moves, focus);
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
        self.focus.moves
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
