//! The system's web pages shown over a window: what they get (input, accessibility, menus, edits), what they show, what they tell.

use super::*;

/// A page shown by the system's web engine over a window ([`Window::web_view`]); gone when
/// dropped. Lives on the window's thread.
pub trait WebView: fmt::Debug {
    /// Where it is (physical pixels, in the window).
    fn set_bounds(&self, bounds: Rect);
    fn set_visible(&self, visible: bool);
    /// Another page in its place (an HTML page's; an app's keeps its own).
    fn load_html(&self, html: &str);
    /// The keyboard given back to the window (a click elsewhere in it).
    fn release_focus(&self) {}
    /// A message for an app's page: handed to the function it defines,
    /// `window.__hostReceive(message)` (nothing if it defines none). An HTML page runs no
    /// scripts: nothing reaches it.
    fn send(&self, message: &str) {
        let _ = message;
    }
    /// A picture of what it shows now, given to `done` later on the window's thread (the
    /// window asked for a frame then; `None`: none could be taken). `false`: this engine
    /// takes none, and `done` is never called.
    fn snapshot(&self, done: Box<dyn FnOnce(Option<WebPicture>)>) -> bool {
        drop(done);
        false
    }
    /// The places cut out of it ([`Window::web_view_holes`]): there the app's own drawing
    /// shows through and the mouse reaches the app, not the page (what floats over the page:
    /// a pinned window, a tooltip). Each a rectangle (physical pixels, in the window) with
    /// its corners' radius; none: the page whole. `cut`: the page isn't drawn there either
    /// (else only the mouse goes to the app: what floats is drawn over the page, on the
    /// window's [`FloatingLayer`]).
    fn set_holes(&self, holes: &[(Rect, f32)], cut: bool) {
        let _ = (holes, cut);
    }
    /// Its `corners` ([`Corners`]' bits) rounded by `radius` (physical pixels): as the card
    /// it's in, where it reaches that card's corners. None: square.
    fn set_corners(&self, radius: f32, corners: u8) {
        let _ = (radius, corners);
    }
    /// What it gathered elsewhere (an engine's events, read on another thread) handed over
    /// now, on the window's thread: asked once a frame while it lives. Cheap when there's
    /// nothing.
    fn poll(&self) {}
    /// Whether something the app reads of it changed since it last asked (a menu asked for,
    /// its caret moved, the pointer it asks, it went), taken: the app looks at it then, even
    /// with nothing else new. Read after [`Self::poll`].
    fn take_changed(&self) -> bool {
        false
    }
    /// Its engine went (crashed, ended): its owner lets it go and makes it again.
    fn is_gone(&self) -> bool {
        false
    }
    /// The window's scale changed (a screen of another density): a page the app draws lays
    /// itself out again (one the system shows follows the window by itself).
    fn set_scale(&self, scale: f32) {
        let _ = scale;
    }
    /// It's drawn by the app, so the app hands it the mouse and the keys ([`Self::input`]);
    /// one the system shows over the window gets them from the system.
    fn takes_input(&self) -> bool {
        false
    }
    /// The mouse, the wheel, a key, text or the keyboard's focus, for it.
    fn input(&self, input: PageInput) {
        let _ = input;
    }
    /// The pointer it asks for where the mouse is (`None`: the window's own).
    fn cursor(&self) -> Option<CursorIcon> {
        None
    }
    /// Where its popup is (an open `<select>`'s list: physical pixels in the page), drawn by
    /// the app over it; `None`: none open.
    fn popup(&self) -> Option<Rect> {
        None
    }
    /// Its accessibility tree wanted (a screen reader runs) or not: made by its engine only
    /// while wanted.
    fn set_access(&self, _on: bool) {}
    /// Its accessibility tree as last told (`None`: it tells none: the system's pages are
    /// read by the system itself).
    fn access(&self) -> Option<PageAccess> {
        None
    }
    /// It takes files dragged from the system (an app page that takes files).
    fn takes_files(&self) -> bool {
        false
    }
    /// Where its text being composed is (physical pixels in the page): the input method's
    /// window goes beside it.
    fn caret(&self) -> Option<Rect> {
        None
    }
    /// The menu it asked for since (a right click on it that it doesn't answer itself),
    /// taken: the app shows its own there.
    fn take_menu(&self) -> Option<PageMenuAsk> {
        None
    }
}

/// What the app hands a page it draws ([`WebView::input`]); positions are physical pixels
/// in the page.
#[derive(Debug, Clone, PartialEq)]
pub enum PageInput {
    Mouse(PageMouse),
    Wheel(PageWheel),
    /// A key pressed or let go (its text, if any, comes with the press).
    Key(KeyEvent),
    /// Text typed through the input method.
    Text(String),
    /// Text being composed by the input method (empty: given up, or about to be committed).
    Compose(PageCompose),
    /// It has the keyboard (`true`) or gave it back.
    Focus(bool),
    /// An editing action on what it has selected (the app's Edit menu, its keys).
    Edit(PageEdit),
    /// Files dragged from the system over it (positions: physical pixels in the page).
    Drag(PageDrag),
}

/// A node of the accessibility tree of a page the app draws (parents before their
/// children).
#[derive(Debug, Clone, PartialEq)]
pub struct PageAccessNode {
    /// The page's id for it: the same while it stays.
    pub id: i64,
    /// The node it's under (`None`: the page itself).
    pub parent: Option<i64>,
    pub role: access::Role,
    pub name: Arc<str>,
    pub value: Option<Arc<str>>,
    pub state: access::State,
    /// A heading's level (from 1).
    pub level: Option<usize>,
    /// Where it is (physical pixels in the page).
    pub bounds: Rect,
}

/// A page's accessibility tree as last told, with a number that changes with it.
#[derive(Debug, Clone, Default)]
pub struct PageAccess {
    pub generation: u64,
    pub nodes: Arc<[PageAccessNode]>,
}

/// Files dragged over a page ([`PageInput::Drag`]).
#[derive(Debug, Clone, PartialEq)]
pub enum PageDrag {
    Enter { files: Vec<PathBuf>, at: Point },
    Over { at: Point },
    Leave,
    Drop { at: Point },
}

/// A page's menu asked for ([`WebView::take_menu`]): where (physical pixels in the page),
/// whether text is selected, whether it's in a field one types in.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PageMenuAsk {
    pub at: Point,
    pub selection: bool,
    pub editable: bool,
}

/// An editing action on a page ([`PageInput::Edit`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageEdit {
    Undo,
    Redo,
    Cut,
    Copy,
    Paste,
    SelectAll,
}

/// The mouse over a page.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PageMouse {
    pub action: PageMouseAction,
    pub at: Point,
    /// The press's count (1, 2 for a double click…).
    pub clicks: u8,
    pub modifiers: Modifiers,
}

/// The wheel over a page.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PageWheel {
    pub at: Point,
    /// How far (physical pixels: positive `y` scrolls up).
    pub delta: (f32, f32),
    pub modifiers: Modifiers,
}

/// Text being composed by the input method in a page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageCompose {
    pub text: String,
    /// The part chosen in it (byte offsets; `None`: the caret at its end).
    pub cursor: Option<(usize, usize)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageMouseAction {
    Move,
    /// The mouse went off it.
    Leave,
    Down(MouseButton),
    Up(MouseButton),
}

/// A page's corners ([`WebView::set_corners`]), as bits.
pub use kernel::Corners;

/// A transparent layer over the window's pages ([`Window::floating_layer`]): what the app
/// draws there (what floats: a window over the bar, notifications, menus, tooltips) is over
/// the pages too, with its shadows and its translucency — nothing cut out of them. The app
/// draws it with its own renderer (its handles); where nothing is drawn, the page or the
/// window under it shows. It never takes the mouse itself: the mouse over what floats
/// reaches the app (the pages' holes, [`WebView::set_holes`], or `set_shapes`). Lives on
/// the window's thread; gone when dropped.
pub trait FloatingLayer: fmt::Debug {
    /// Its native handles, for a renderer (a transparent surface).
    fn handles(&self) -> Arc<dyn WindowHandles>;
    /// Shown or hidden (hidden: nothing of it on screen, nothing taken).
    fn set_visible(&self, visible: bool);
    /// Where something floats now (physical pixels, in the window; each with its corners'
    /// radius, and with `margin` around it for its shadow): where it may draw and where the
    /// mouse is the app's. Where a platform needs it (Windows).
    fn set_shapes(&self, shapes: &[(Rect, f32)], margin: f32) {
        let _ = (shapes, margin);
    }
    /// Put back over every page (a page made after it goes on top).
    fn raise(&self) {}
}

/// A page's picture ([`WebView::snapshot`]): `width` × `height` pixels, RGBA, rows top
/// down.
#[derive(Clone, PartialEq, Eq)]
pub struct WebPicture {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl fmt::Debug for WebPicture {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "WebPicture({}x{})", self.width, self.height)
    }
}

/// What a page shows ([`Window::web_view`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WebSource<'a> {
    /// HTML given (a response's): shown as it is, its scripts don't run, nothing it links to
    /// is followed, it reaches no network.
    Html(&'a str),
    /// A trusted app on this computer: the files of `root` served to it through a scheme of
    /// the app's own (nothing outside the folder), its scripts running, no network; it
    /// talks to the host through messages. `entry`: the page opened first, relative to
    /// `root`, with its query (`index.html?embed=1`).
    App { root: &'a Path, entry: &'a str },
    /// A user's page on this computer (a project's file previewed): the files of `root`
    /// served through the same scheme (nothing outside the folder), what it links to on the
    /// network loaded as a browser would, its scripts running while `scripts`; it goes where a
    /// browser would (its files, the web), a new window it asks for told
    /// ([`WebEvent::OpenLink`]). `entry`: the page, relative to `root`.
    File { root: &'a Path, entry: &'a str, scripts: bool },
}

/// What an app's page tells the host ([`WebInbox`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WebEvent {
    /// A message it sent (`window.ipc.postMessage(text)`).
    Message(String),
    /// A link it wanted opened in a new window: never opened by the engine, the host
    /// decides.
    OpenLink(String),
    /// Its content is drawn (loaded): what the host painted under it while it loaded (a
    /// loader) is covered now.
    Shown,
}

/// Where an app page's events go: called on the window's thread as they arrive (the window
/// is asked for a frame after each). A message longer than [`MAX_WEB_MESSAGE`] never
/// reaches it.
pub type WebInbox = Box<dyn Fn(WebEvent)>;

/// The longest message a page may send the host (bytes): a longer one is dropped (logged).
pub const MAX_WEB_MESSAGE: usize = 64 << 20;
