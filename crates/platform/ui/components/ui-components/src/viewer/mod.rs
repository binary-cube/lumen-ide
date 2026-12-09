//! File viewers contributed by modules (images, rendered markdown…): an
//! extension point like language intelligence. The app asks the providers whether they can
//! show a file; the returned viewer is drawn instead of the editor or next to it.

use kernel::sync::Locked;
use std::fmt::Debug;
use std::path::Path;

use icons::Icons;
use kernel::{Point, Rect};
use render_api::Scene;
use text_layout::TextSystem;

use crate::palette::Palette;

mod actions;
mod input;
mod menu;
mod modal;
mod web;

pub use actions::*;
pub use input::*;
pub use menu::*;
pub use modal::*;
pub use web::*;

/// How a file is shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewerKind {
    /// Only the viewer (the file isn't text: images).
    Replace,
    /// The source stays editable; the viewer is a preview of it (markdown), switchable
    /// Editor / Split / Preview.
    Preview,
}

/// When a provider is asked whether it shows a file, among the others.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum ViewerPriority {
    /// In the order the modules were registered.
    #[default]
    Normal,
    /// After every other one: what shows a file no one else does (the binary files'
    /// notice).
    Fallback,
}

/// A module's contribution: which files it can show and how.
pub trait ViewerProvider: Send + Sync + Debug {
    fn id(&self) -> &'static str;
    /// When it's asked, among the others (the default: in the modules' order).
    fn priority(&self) -> ViewerPriority {
        ViewerPriority::Normal
    }
    /// Offered only when asked (a module's command: `WorkbenchHost::show_preview`), never
    /// when a file opens: what's costly to show and wanted only sometimes (a page rendered).
    fn on_request(&self) -> bool {
        false
    }
    /// The viewer kind for the file, or `None` if it can't show it.
    fn kind(&self, path: &Path) -> Option<ViewerKind>;
    /// The file's viewer. For [`ViewerKind::Preview`], the content comes from the editor
    /// via [`Viewer::set_source`].
    fn open(&self, path: &Path) -> std::io::Result<Box<dyn Viewer>>;
}

/// What a viewer receives when painting.
pub struct ViewerPaint<'a> {
    pub bounds: Rect,
    pub scale: f32,
    pub text: &'a mut TextSystem,
    pub scene: &'a mut Scene,
    pub palette: &'a Palette,
    pub icons: &'a Icons,
    /// It has the keyboard (a caret drawn solid, not outlined).
    pub focused: bool,
    /// Wakes the app (a redraw) from a background thread, e.g. when a decode finishes.
    pub waker: Option<std::sync::Arc<dyn Fn() + Send + Sync>>,
}

impl ViewerPaint<'_> {
    /// The same, lent for a part's paint: what's left after it (the scene) stays the
    /// caller's, to say what the part wants of the next frames ([`crate::frames::Frames`]).
    pub fn lend(&mut self) -> ViewerPaint<'_> {
        ViewerPaint {
            bounds: self.bounds,
            scale: self.scale,
            text: self.text,
            scene: self.scene,
            palette: self.palette,
            icons: self.icons,
            focused: self.focused,
            waker: self.waker.clone(),
        }
    }
}

impl std::fmt::Debug for ViewerPaint<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ViewerPaint")
            .field("bounds", &self.bounds)
            .field("scale", &self.scale)
            .field("focused", &self.focused)
            .finish_non_exhaustive()
    }
}

pub trait Viewer: Send {
    fn paint(&mut self, ctx: ViewerPaint<'_>);
    /// Scroll (physical pixels); `true` if something changed.
    fn scroll(&mut self, _dx: f32, _dy: f32) -> bool {
        false
    }

    fn click(&mut self, _p: Point) -> Option<ViewerAction> {
        None
    }

    /// What it says of its tab (its menu, a rename, its icon, its live name): `None` for a view whose tab is its file's.
    fn in_tab(&self) -> Option<&dyn InTab> {
        None
    }

    /// Its ground reaches the bar above it (a board's dots): shown alone, it's given the
    /// small gap the app leaves under the breadcrumb for a text, so no band of the editor's
    /// background parts them. Off: the gap stays, as for a text.
    fn reaches_bar(&self) -> bool {
        false
    }
    /// A right click at `p`: the menu to show there (`None`: none of its own). The chosen
    /// row's id comes back as a [`Self::command`].
    fn context_menu(&mut self, _p: Point) -> Option<Vec<ViewMenuEntry>> {
        None
    }
    /// What its last [`Self::context_menu`] was opened on, when they're things other modules
    /// know (files, folders of the project: plan 108): their menus for them follow its own
    /// rows (their submenus), the view knowing none of them. Empty: its rows alone.
    fn menu_targets(&self) -> Vec<workbench_model::Target> {
        Vec::new()
    }
    /// The domain it's about (a version control's views say theirs), when it has one: the menus offered
    /// for its [`Self::menu_targets`] leave out that domain's own (its rows already are the
    /// view's), and they know whose view they're in.
    fn menu_domain(&self) -> Option<&'static str> {
        None
    }
    /// A menu it asked for under a button of its own (a row's "⋮", "Export ▾"), taken by
    /// the app after a press or a command: shown under `anchor` as its right-click menu is,
    /// the row chosen coming back as a [`Self::command`]. `None`: none asked.
    fn take_menu(&mut self) -> Option<(Rect, Vec<ViewMenuEntry>)> {
        None
    }

    /// What it does shown beside its file's text (Split): how it shares the keys with the
    /// text and follows its scroll. `None`: nothing (it leaves every key to the editor and
    /// doesn't scroll with the text).
    fn beside_text(&self) -> Option<&dyn BesideText> {
        None
    }
    /// The same, to move it.
    fn beside_text_mut(&mut self) -> Option<&mut dyn BesideText> {
        None
    }

    /// A press of the mouse button, `clicks` in a row (2: a double click), e.g. to select
    /// text; by default, a [`Self::click`].
    fn press(&mut self, p: Point, clicks: u32) -> Option<ViewerAction> {
        let _ = clicks;
        self.click(p)
    }

    /// What it does with typed text and editing keys; `None`: it takes none.
    fn text_editing(&self) -> Option<&dyn TextEditing> {
        None
    }
    /// The same, to tell it something.
    fn text_editing_mut(&mut self) -> Option<&mut dyn TextEditing> {
        None
    }

    /// The mouse dragged with the button pressed (after `click`), e.g. pan. `true` = needs a
    /// redraw.
    fn drag(&mut self, _p: Point) -> bool {
        false
    }
    /// The mouse button released.
    fn release(&mut self) -> bool {
        false
    }

    /// What it says as a modal (`host.open_modal`): its size, icon, footer, buttons, status.
    /// `None`: a modal's defaults (a view that isn't one, or asks nothing of its frame).
    fn modal(&self) -> Option<&dyn ModalView> {
        None
    }

    /// After the app was woken (by [`ViewerPaint::waker`]): `true` if the viewer has
    /// something new to draw (e.g. a finished background decode).
    fn poll(&mut self) -> bool {
        false
    }

    /// An app command sent to the active viewer (e.g. `"search"` on ⌘K).
    fn command(&mut self, _id: &str) -> bool {
        false
    }
    /// What the view tells the user (a change submitted, an export written, why something
    /// couldn't be), taken by the app and shown as its notifications (toasts): a view never
    /// draws them itself.
    fn take_notifications(&mut self) -> Vec<workbench_model::Notification> {
        Vec::new()
    }
    /// Files from the system dragged over it: what it would do with them, said on the card
    /// the app shows over it (`None`: not its kind; they open as tabs, as anywhere). Told
    /// from the paths only, never the disk (it's asked as the pointer moves).
    fn takes_files(&self, _paths: &[std::path::PathBuf]) -> Option<FilesTaken> {
        None
    }
    /// Files it said it takes ([`Self::takes_files`]), let go over it.
    fn files_dropped(&mut self, _paths: Vec<std::path::PathBuf>) {}
    /// An action produced by keys / commands (e.g. editing finished), picked up by the app.
    fn take_action(&mut self) -> Option<ViewerAction> {
        None
    }
    /// Data from the app (e.g. the dependency graph for the canvas), of a type known to the
    /// viewer.
    fn set_data(&mut self, _data: &dyn std::any::Any) {}

    /// The web pages it shows over part of it (a response's HTML, an app): `None` for a view
    /// that never shows one.
    fn web(&self) -> Option<&dyn WebView> {
        None
    }
    /// The same, to tell it what its pages said and take what it has for them.
    fn web_mut(&mut self) -> Option<&mut dyn WebView> {
        None
    }
    /// `true` if something clickable is under the mouse (the cursor becomes a hand) — or,
    /// for a view whose [`Self::hover_tells_changes`] is `true`, if what it shows changed
    /// (its hand then comes from [`Self::cursor_at`]).
    fn hover(&mut self, _p: Point) -> bool {
        false
    }

    /// A key (character) with the viewer focused, e.g. `+`, `-`, `0`, `r`.
    fn key(&mut self, _key: char) -> bool {
        false
    }

    /// Whether it can be locked like a text: `None` for a view that can't (its tab’s lock then follows the text alone).
    fn lock(&self) -> Option<&dyn Lockable> {
        None
    }
    /// The same, to tell it something.
    fn lock_mut(&mut self) -> Option<&mut dyn Lockable> {
        None
    }

    /// The same, to change it.
    fn in_tab_mut(&mut self) -> Option<&mut dyn InTab> {
        None
    }
    /// The same, to change it.
    fn modal_mut(&mut self) -> Option<&mut dyn ModalView> {
        None
    }
    /// What it does as a view of a file (its text given, its moves, its saving): `None` for one that isn't.
    fn file_view(&self) -> Option<&dyn FileView> {
        None
    }
    /// The same, to change it.
    fn file_view_mut(&mut self) -> Option<&mut dyn FileView> {
        None
    }
    /// What it costs and how it moves (memory, work going on, animation): `None` for one that holds little and never moves by itself.
    fn upkeep(&self) -> Option<&dyn Upkeep> {
        None
    }
    /// The same, to change it.
    fn upkeep_mut(&mut self) -> Option<&mut dyn Upkeep> {
        None
    }
    /// What it does with where it stands (shown, active, its window focused, the text's options): `None` for one that needs none of it.
    fn placed(&self) -> Option<&dyn Placed> {
        None
    }
    /// The same, to change it.
    fn placed_mut(&mut self) -> Option<&mut dyn Placed> {
        None
    }
    /// Its zoom: `None` for one that doesn't zoom.
    fn zoomable(&self) -> Option<&dyn Zoomable> {
        None
    }
    /// The same, to change it.
    fn zoomable_mut(&mut self) -> Option<&mut dyn Zoomable> {
        None
    }
    /// Its selection (Copy, ⌘A): `None` for one with nothing to select.
    fn selecting(&self) -> Option<&dyn Selecting> {
        None
    }
    /// The same, to change it.
    fn selecting_mut(&mut self) -> Option<&mut dyn Selecting> {
        None
    }
    /// Its cursor, tooltips, links and pressed modifiers: `None` for one that needs none of it (the arrow, no tooltip, a press as a click).
    fn pointing(&self) -> Option<&dyn Pointing> {
        None
    }
    /// The same, to change it.
    fn pointing_mut(&mut self) -> Option<&mut dyn Pointing> {
        None
    }
}

pub use crate::capabilities::{
    BesideText, FileView, InTab, Lockable, ModalView, Placed, Pointing, Selecting, TextEditing,
    Upkeep, WebView, Zoomable,
};
