//! What the workbench holds besides itself: each tab (its document and editor state, the
//! view shown over it, its marks), each side panel, a tab being dragged, the clipboard's
//! readers, the theme's source, a question being confirmed.

use super::*;

/// What is shown in a tab with a viewer: only the editor, the editor and the preview side
/// by side, or only the preview.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ViewMode {
    Editor,
    Split,
    Preview,
}

/// A tab's viewer (contributed by a module): the image, the Markdown preview…
pub(super) struct TabViewer {
    pub(super) viewer: Box<dyn ui_workbench::Viewer>,
    /// Its viewer's id (where its actions' keys work).
    pub(super) provider: &'static str,
    pub(super) kind: ui_workbench::ViewerKind,
    pub(super) mode: ViewMode,
    /// The document version last sent to the viewer (preview).
    pub(super) source_version: Option<u64>,
    pub(super) bounds: Rect,
    /// The Editor / Split / Preview buttons (from the last paint).
    pub(super) toggles: Vec<(Rect, ViewMode)>,
    /// The view's own buttons after them (`InTab::corner`), from the last paint.
    pub(super) corner: Vec<(Rect, ui_workbench::corner_bar::CornerItem)>,
    /// Opened below the editor (`open_view_below`): the code it opens goes to the group above.
    pub(super) below: bool,
    /// Split: the view's half was clicked last, so it has the keys (when it takes them
    /// beside the text: [`ui_workbench::Viewer::keys_in_split`]); the editor's half had
    /// them otherwise.
    pub(super) keys: bool,
    /// What its viewer was last told of its visibility ([`ui_workbench::Viewer::set_shown`]):
    /// hidden until the first frame shows it.
    pub(super) shown: bool,
    /// What its viewer was last told of its tab being the active one
    /// ([`ui_workbench::Viewer::set_active`]): `None` until first told.
    pub(super) active: Option<bool>,
    /// What its viewer was last told of the window's focus
    /// ([`ui_workbench::Viewer::set_window_focused`]): `None` until first told.
    pub(super) window_focused: Option<bool>,
    /// The text options' generation its viewer was last told (0: never).
    pub(super) text_told: u64,
    /// Split: the halves' ratio and the separator between them.
    pub(super) split: preview_split::PreviewSplit,
}

impl std::fmt::Debug for TabViewer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TabViewer").field("kind", &self.kind).field("mode", &self.mode).finish()
    }
}

impl TabViewer {
    pub(super) fn new(
        viewer: Box<dyn ui_workbench::Viewer>,
        (provider, kind): (&'static str, ui_workbench::ViewerKind),
        mode: ViewMode,
    ) -> Self {
        Self {
            viewer,
            provider,
            kind,
            mode,
            source_version: None,
            bounds: Rect::default(),
            toggles: Vec::new(),
            corner: Vec::new(),
            below: false,
            keys: false,
            shown: false,
            active: None,
            window_focused: None,
            text_told: 0,
            split: preview_split::PreviewSplit::default(),
        }
    }

    /// The text and the view side by side (a preview's Split).
    pub(super) fn splits(&self) -> bool {
        self.kind == ui_workbench::ViewerKind::Preview && self.mode == ViewMode::Split
    }

    /// The editor is visible (and editable).
    pub(super) fn editor_visible(&self) -> bool {
        self.kind == ui_workbench::ViewerKind::Preview && self.mode != ViewMode::Preview
    }

    pub(super) fn viewer_visible(&self) -> bool {
        self.kind == ui_workbench::ViewerKind::Replace || self.mode != ViewMode::Editor
    }

    /// The view has the keyboard: it's shown without the editor, or beside it (Split)
    /// after a click in it, when it takes keys there (a grid). The editor keeps them in
    /// every other case.
    pub(super) fn has_keys(&self) -> bool {
        !self.editor_visible()
            || (self.mode == ViewMode::Split
                && self.kind == ui_workbench::ViewerKind::Preview
                && self.keys
                && self.viewer.beside_text().is_some_and(|b| b.keys_in_split()))
    }
}

/// What a tab's whole text was made from: its document, that one's version and length.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct TextKey {
    pub(super) doc: DocumentId,
    pub(super) version: u64,
    pub(super) len: usize,
}

/// Something flagged in the text: an error (red squiggle) or a warning (struck through).
#[derive(Debug, Clone)]
pub(super) struct Mark {
    pub(super) range: std::ops::Range<usize>,
    pub(super) message: String,
    /// The code it is about (shown after the message).
    pub(super) code: Option<String>,
    pub(super) warning: bool,
    /// Unused code: dimmed, not counted, no mark on the scroll strip.
    pub(super) weak: bool,
    /// Deprecated: struck through (other warnings get a yellow squiggle).
    pub(super) struck: bool,
}

/// What a session's tab had beyond its file, kept while the file is read.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(super) struct Restoring {
    /// Locked by the user.
    pub(super) locked: bool,
    /// Its preview's halves (a ratio), once its viewer is made.
    pub(super) split: Option<f32>,
}

/// An open file: the document, its view and the search state.
#[derive(Debug)]
pub(super) struct Tab {
    /// Its identity (UUID v4), for as long as it's open: what's kept about it (a tint, a
    /// hint about it) knows it by this, never by a name two tabs could share.
    pub(super) id: u128,
    /// It shows a large file's start while the rest is indexed (locked, plain text): its
    /// whole document takes its place when it's ready.
    pub(super) partial: bool,
    /// A session's tab holding its place while its file is read on the worker: what it had
    /// (locked, its preview's halves), put back once its file is here.
    pub(super) restoring: Option<Restoring>,
    /// Pinned: stays first and isn't closed as part of the group.
    pub(super) pinned: bool,
    /// Kept, or its group's provisional tab (a file browsed: the next one takes its place).
    pub(super) keeping: tab::keeping::Keeping,
    /// The text options' generation its editor was last told (0: never).
    pub(super) text_told: u64,
    /// Its file can't be written (read-only on disk): opened locked, and it stays so until
    /// the file is writable again (`locking`). The lock itself is its document's.
    pub(super) disk_read_only: bool,
    /// Its file changed on disk while it had unsaved changes: they're kept, and only a
    /// save the user asks for writes over the file (not the automatic one).
    pub(super) disk_changed: bool,
    /// Its file's size and modification time when last seen (opened, saved, reloaded): the
    /// automatic save checks it right before writing, so a change on disk the watcher hasn't
    /// reported yet (or missed) is never written over.
    pub(super) disk_stamp: Option<DiskStamp>,
    /// The fingerprint of the text we last wrote to its file: the watcher reporting that
    /// write (late: typing may have gone on since) isn't taken for a change on disk.
    pub(super) saved_text: Option<u64>,
    /// The same file is also open in the current group: (the document there, its version)
    /// at the last text sync.
    pub(super) synced_from: Option<(DocumentId, u64)>,
    pub(super) viewer: Option<TabViewer>,
    /// A module's bar above its text (a query console's).
    pub(super) toolbar: Option<editor::toolbars::TabToolbar>,
    /// The corner buttons drawn over its text last (the modules' for its file: a page's
    /// Preview), where each is and what it runs.
    pub(super) corner: Vec<super::corner::FileCornerHit>,
    pub(super) doc: Document,
    pub(super) view: EditorView,
    pub(super) find: FindState,
    pub(super) find_bar: FindBar,
    pub(super) find_open: bool,
    /// The number for new, unsaved documents ("Untitled-2").
    pub(super) untitled: Option<u32>,
    pub(super) syntax: DocumentSyntax,
    pub(super) folds: Folds,
    /// The document version the folding regions are aligned to.
    pub(super) folds_version: u64,
    /// The document version whose symbols are in the index.
    pub(super) symbols_version: Option<u64>,
    /// What was flagged in its text (syntax errors, newer features, deprecated or unused
    /// names, requirements), with what it was computed for.
    pub(super) diagnostics: TabDiagnostics,
    /// The occurrences of the selected word and what for (the document version, the word).
    pub(super) occurrences: Vec<std::ops::Range<usize>>,
    pub(super) occurrences_key: Option<(u64, String)>,
    /// The latest whole search of them handed to the worker (a large document's).
    pub(super) occurrences_latest: Arc<std::sync::atomic::AtomicU64>,
    /// Bumped whenever the marks or the occurrences are recomputed (the editor's scroll
    /// strip keeps their lines for it).
    pub(super) marks_generation: u64,
    /// The whole text as one string, for the document version it was made from: the
    /// language services that need it share one copy per version (not one per call).
    pub(super) text: std::cell::RefCell<Option<(TextKey, Arc<str>)>>,
    /// The syntax colors of an area slightly larger than the visible one, and what for
    /// (the document version, the parse number, the theme generation): they aren't recomputed
    /// on redraws without changes (cursor, hover, animations) or on small scrolls.
    pub(super) highlight: Memo<HighlightKey, Vec<ColorSpan>>,
    /// When the tab was last on screen (its syntax tree is freed after a while unseen).
    pub(super) seen: std::time::Instant,
    /// What "Shrink Selection" goes back through.
    pub(super) selection_steps: code::smart_select::SelectionSteps,
    /// Its inlay hints and code lenses.
    pub(super) insight: code::insight::TabInsight,
    /// What the modules hide in it (a `.env` file's secrets).
    pub(super) concealed: code::concealed::TabConcealed,
    /// A snippet's places Tab goes through, while it does.
    pub(super) tab_stops: Option<editor::tab_stops::Session>,
}

/// The function that wakes the event loop (after background indexing).
#[derive(Clone)]
pub(super) struct Waker(pub(super) Arc<dyn Fn() + Send + Sync>);

/// An editor group (split): its tabs and what belongs to them. The current group keeps
/// its state directly in the `Workbench` fields (`tabs`, `active`, `tab_bar`…), so the
/// rest of the code always works with "the current group"; its slot in `editors.groups`
/// keeps only its bounds until a swap ([`Workbench::swap_group`]).
#[derive(Debug, Default)]
pub(super) struct GroupState {
    pub(super) tabs: Vec<Tab>,
    pub(super) active: usize,
    pub(super) tab_bar: TabBar,
    pub(super) breadcrumbs: ui_workbench::Breadcrumbs,
    /// The breadcrumbs (and each segment's target offset; `None`: the file), for what they
    /// were computed for (see `crumbs`).
    pub(super) crumbs: Memo<CrumbKey, (Vec<ui_workbench::Crumb>, Vec<Option<usize>>)>,
    pub(super) editor_area: Rect,
    pub(super) swatches: Memo<SwatchKey, Swatches>,
    /// The group's area in the card (not swapped).
    pub(super) bounds: Rect,
}

/// A tab dragged with the mouse (to another group or another position).
#[derive(Debug, Clone)]
pub(super) struct TabDrag {
    pub(super) tab: usize,
    pub(super) title: String,
    pub(super) icon: Option<(IconId, Rgba)>,
    pub(super) at: Point,
    /// The group and position it would go into, with the insertion line (on the tab bar).
    pub(super) target: Option<(usize, usize, Option<Rect>)>,
}

/// A side panel (one per side), registered by a module: on the right (Structure, the
/// Task Manager) or on the left (in the project panel's place while it's open).
pub(super) struct SidePanel {
    pub(super) id: &'static str,
    pub(super) dock: ui_workbench::Dock,
    pub(super) panel: Box<dyn ui_workbench::ToolPanel>,
    /// Where it's drawn (its card), its content (below the header the app draws for it,
    /// when it asks for one) and that header.
    pub(super) bounds: Rect,
    pub(super) content: Rect,
    pub(super) header: PanelHeader,
    /// A press started in it (its drags go to it).
    pub(super) dragging: bool,
    /// The editor state at the last update (the document, version, cursor, symbols,
    /// usages): the panel is rebuilt only when it changes.
    pub(super) key: Option<(DocumentId, u64, usize, Option<u64>, u64)>,
    /// The project it was last given (its root, the files' generation, the file index):
    /// given again when it changes. `None`: not given yet.
    pub(super) project: Option<Option<ProjectKey>>,
    /// Hidden since (parked, its data not let go yet): after a while its data goes
    /// (`ToolPanel::purge`), like a hidden bottom window's views'.
    pub(super) parked_since: Option<std::time::Instant>,
    /// The text options' generation it was last told (0: never).
    pub(super) text_told: u64,
}

impl std::fmt::Debug for SidePanel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SidePanel").field("id", &self.id).finish()
    }
}

impl std::fmt::Debug for Waker {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Waker")
    }
}

/// Reads the system clipboard's text (the window's; read only when a command asks).
#[derive(Clone)]
pub(super) struct ClipboardReader(pub(super) std::rc::Rc<dyn Fn() -> Option<String>>);

pub(super) struct Themes(pub(super) ThemeSource);

impl std::fmt::Debug for Themes {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Themes")
    }
}

/// What runs once a module's question is answered "yes".
pub(crate) struct Confirming(pub workbench_model::OnYes);

impl std::fmt::Debug for Confirming {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Confirming")
    }
}

/// The system clipboard's files: read (copied in the file manager) and written.
#[derive(Clone)]
pub(crate) struct FilesClipboard {
    pub read: ReadFiles,
    pub write: WriteFiles,
    /// Its image (a screenshot copied), read when asked.
    pub image: ReadImage,
}

impl std::fmt::Debug for FilesClipboard {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("FilesClipboard")
    }
}

impl std::fmt::Debug for ClipboardReader {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ClipboardReader")
    }
}
