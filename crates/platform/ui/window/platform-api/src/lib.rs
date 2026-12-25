//! Platform contracts: window, input, application lifecycle.
//!
//! The app implements [`Application`]; a concrete platform (winit or another)
//! implements [`Platform`] and translates native events into [`PlatformEvent`].

mod input;
pub use input::*;
mod menus;
pub use menus::*;
mod web;
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
pub use web::*;

pub mod access;

use kernel::{PhysicalSize, Point, Rect, Size};
use raw_window_handle::{HasDisplayHandle, HasWindowHandle};

/// The window's native handles, for the render driver.
/// Reads the clipboard's image (width, height, straight-alpha RGBA) where it's run: on a
/// worker, so the decoding never holds the window's thread.
pub type ImageReader = Box<dyn FnOnce() -> Option<(usize, usize, Vec<u8>)> + Send>;

pub trait WindowHandles: HasWindowHandle + HasDisplayHandle + Send + Sync + fmt::Debug {}

impl<T: HasWindowHandle + HasDisplayHandle + Send + Sync + fmt::Debug + ?Sized> WindowHandles
    for T
{
}

/// Identifier of a window (unique within the process).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct WindowId(pub u64);

/// The app window, seen independently of the windowing library.
pub trait Window: fmt::Debug {
    fn id(&self) -> WindowId;
    /// The system wants this window's accessibility tree (a screen reader runs): the app
    /// makes one with each frame ([`access`]). The number changes each time the system asks
    /// anew (the whole tree is told then); `None`: not wanted, or no such system.
    fn access_asked(&self) -> Option<u64> {
        None
    }
    /// The window's accessibility tree, as the last frame made it (told only when it
    /// changed): only what changed since `previous` (the tree told last), or whole (`None`).
    fn update_access(&self, frame: &access::Frame, previous: Option<&access::Frame>) {
        let _ = (frame, previous);
    }
    /// Opens another window in the same process (with the first window's options); it
    /// reaches the app via [`Application::window_opened`].
    fn open_window(&self);
    fn inner_size(&self) -> PhysicalSize;
    fn scale_factor(&self) -> f64;
    /// Where the window's content is on the screen (physical pixels); `None`: the system
    /// doesn't say (Wayland).
    fn screen_position(&self) -> Option<Point> {
        None
    }
    /// Moves the window so its content starts at `at` on the screen (physical pixels);
    /// nothing where the system places windows itself.
    fn set_screen_position(&self, at: Point) {
        let _ = at;
    }
    fn request_redraw(&self);
    /// The time between two refreshes of the display the window is on (`None`: not known).
    fn refresh_interval(&self) -> Option<std::time::Duration> {
        None
    }
    /// How long the computer has gone without input in any program (`None`: not known).
    fn system_idle(&self) -> Option<std::time::Duration> {
        None
    }
    /// Requests a redraw at `at` (e.g. the next caret blink), without a thread and without
    /// frames in between; the earliest pending request per window wins.
    fn request_redraw_at(&self, at: std::time::Instant);
    /// Requests a new size (physical pixels); the result arrives as [`PlatformEvent::Resized`].
    fn request_inner_size(&self, size: PhysicalSize);
    fn set_title(&self, title: &str);
    fn handles(&self) -> Arc<dyn WindowHandles>;

    /// `true` if the shortcuts in [`WindowOptions::menus`] are handled by a native menu (they
    /// arrive as [`PlatformEvent::Command`]); otherwise the app handles them from the keyboard.
    fn has_native_menu(&self) -> bool;

    /// Native file picker dialog. Blocks until the dialog closes.
    fn pick_file(&self, start_dir: Option<&Path>) -> Option<PathBuf>;

    /// Native folder picker dialog. Blocks until the dialog closes.
    fn pick_folder(&self, start_dir: Option<&Path>) -> Option<PathBuf>;

    /// Native "Save As" dialog.
    fn pick_save_path(&self, start_dir: Option<&Path>, file_name: &str) -> Option<PathBuf>;

    fn clipboard_text(&self) -> Option<String>;
    fn set_clipboard_text(&self, text: &str);
    /// Puts an image on the system clipboard: `width` × `height` straight-alpha RGBA.
    fn set_clipboard_image(&self, _width: usize, _height: usize, _rgba: &[u8]) {}
    /// Files / folders on the system clipboard (copied in the file manager).
    fn clipboard_files(&self) -> Vec<PathBuf> {
        Vec::new()
    }
    /// Puts files / folders on the system clipboard (pasteable in the file manager).
    fn set_clipboard_files(&self, _paths: &[PathBuf]) {}
    /// What reads the image on the system clipboard (its width, its height, its
    /// straight-alpha RGBA), to run on a worker: a screenshot is decoded there, never on the
    /// window's thread. `None`: no clipboard here.
    fn clipboard_image_reader(&self) -> Option<ImageReader> {
        None
    }

    /// Area (physical pixels) next to which the system shows the IME composition window.
    fn set_ime_cursor_area(&self, area: Rect);

    fn set_cursor_icon(&self, icon: CursorIcon);

    /// Shows a native context menu at `position` (physical pixels, relative to the
    /// window). The selection arrives as [`PlatformEvent::Command`]. `false` if the platform
    /// has no native context menus (the app can draw its own).
    fn show_context_menu(&self, items: &[MenuItem], position: Point) -> bool;

    /// Starts moving the window with the mouse (click on an empty area of the top bar).
    fn drag_window(&self);

    /// Maximizes the window or restores it to its previous size.
    fn toggle_maximize(&self);

    /// Space (logical pixels) taken by the window buttons on the left of the top bar,
    /// when the title bar is unified (macOS); otherwise 0.
    fn titlebar_inset(&self) -> f32;

    /// The app draws the minimize / maximize / close buttons in its top bar (Windows, the
    /// system's title bar gone); `false` where the system draws them.
    fn window_controls(&self) -> bool {
        false
    }

    fn minimize(&self) {}

    /// Full screen (the whole screen, no system bars) or back to the window as it was.
    fn toggle_fullscreen(&self) {}

    /// Kept above every other window, other programs' too (`true`), or back among them.
    /// Where the system can't ([`Self::can_keep_on_top`]), nothing happens.
    fn set_always_on_top(&self, on: bool) {
        let _ = on;
    }

    /// The system can keep this window above the others (not Wayland's, which lets no
    /// program choose): what offers it asks this first.
    fn can_keep_on_top(&self) -> bool {
        false
    }

    /// The mouse is over the app's maximize button while the system has it there (Windows'
    /// snap layouts): the app draws its hover from this.
    fn maximize_hovered(&self) -> bool {
        false
    }

    fn is_fullscreen(&self) -> bool {
        false
    }

    /// The screen the window is on, as every process names it (its name and where it is
    /// among the screens); `None`: not known.
    fn display_id(&self) -> Option<String> {
        None
    }

    fn is_maximized(&self) -> bool {
        false
    }

    /// Where the app's maximize button is (physical pixels, in the window), so the system
    /// treats it as its own (Windows: the snap layouts on hover); `None`: none drawn.
    fn set_maximize_button(&self, rect: Option<Rect>) {
        let _ = rect;
    }

    /// Reveals the file in the system file manager (Finder, Explorer…).
    fn reveal_in_file_manager(&self, path: &Path);

    /// Opens a URL (`https://…`, `mailto:…`) in the system's default application.
    fn open_url(&self, url: &str);

    /// Opens a page the app wrote (an `.html` file; nothing else) in the system's browser.
    fn open_in_browser(&self, path: &Path) {
        let _ = path;
    }

    /// Whether its pages can have holes ([`WebView::set_holes`]): what floats over a page
    /// then shows through it; else the page is made shorter, or hidden, under it.
    fn web_view_holes(&self) -> bool {
        false
    }

    /// A page shown by the system's web engine over the window, at `bounds` (physical
    /// pixels, in the window): its own surface, above the app's (nothing the app draws goes
    /// over it — the app hides it while something is). It goes when it's dropped. `data`:
    /// the folder the engine keeps its own files in (the app's, writable: never beside the
    /// program). `inbox`: where an app page's events go (an HTML page sends none). `None`:
    /// the system has none here (the page is opened in the browser instead).
    fn web_view(
        &self,
        (source, bounds): (WebSource<'_>, Rect),
        (data, inbox): (&Path, WebInbox),
    ) -> Option<Box<dyn WebView>> {
        let _ = (source, bounds, data, inbox);
        None
    }

    /// A transparent layer over the pages ([`FloatingLayer`]); `None` where there's none
    /// (what floats then goes in holes cut out of the pages).
    fn floating_layer(&self) -> Option<Box<dyn FloatingLayer>> {
        None
    }

    /// The system's file manager, for the action above's label.
    fn file_manager(&self) -> FileManager;

    /// Starts picking a color anywhere on screen (an eyedropper with a magnifier). The
    /// result arrives as [`PlatformEvent::ScreenColor`] (`None`: cancelled). `false` if the
    /// platform can't do it (the app then hides the eyedropper).
    fn sample_screen_color(&self) -> bool {
        false
    }

    /// Replaces the app's menus (e.g. the shortcuts changed with the keymap preset). The
    /// native menu bar (macOS) is rebuilt; elsewhere the app handles shortcuts itself.
    fn set_menus(&self, _menus: Vec<Menu>) {}

    /// The menus' rows that don't apply now (their ids): greyed out in the native menu bar
    /// (macOS), the others enabled; kept over a [`Window::set_menus`].
    fn set_menu_states(&self, _disabled: Vec<String>) {}

    /// The app icon's menu: the recent projects (macOS: a submenu of the Dock's, under the
    /// open windows, sending each one's command as [`PlatformEvent::Command`]; Windows: the
    /// taskbar's jump list, starting the app with the project's path).
    fn set_icon_menu(&self, _menu: IconMenu) {}

    /// The app's sign outside its windows (`None`: gone) — see [`SystemSign`]. One for the
    /// whole app, whichever window sets it.
    fn set_system_sign(&self, _sign: Option<SystemSign>) {}

    /// Brings window `id` of this app to the front (unminimized).
    fn focus_window(&self, _id: WindowId) {}

    /// Whether [`Window::sample_screen_color`] is available.
    fn can_sample_screen_color(&self) -> bool {
        false
    }

    /// The system appearance (light / dark), if the platform reports it.
    fn system_appearance(&self) -> Option<SystemAppearance>;

    /// The user asked the system for less motion (accessibility): what only decorates
    /// stays still. Asked now and then, not on every frame.
    fn reduce_motion(&self) -> bool {
        false
    }

    /// The system is saving power (battery saver, Low Power Mode): what only decorates
    /// stays still.
    fn power_saving(&self) -> bool {
        false
    }

    /// Function that, called from any thread, wakes this window with
    /// [`PlatformEvent::Wake`] (e.g. a result from background parsing): only it looks at
    /// what finished — another window's project never makes it work.
    fn waker(&self) -> Arc<dyn Fn() + Send + Sync>;

    /// Like [`Self::waker`], for what every window shows (the settings, the resources):
    /// wakes them all.
    fn app_waker(&self) -> Arc<dyn Fn() + Send + Sync> {
        self.waker()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SystemAppearance {
    Light,
    Dark,
}

/// The system's file manager (the app names the "reveal" action after it).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileManager {
    Finder,
    Explorer,
    /// Linux and others: "open the containing folder".
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CursorIcon {
    Default,
    Text,
    Pointer,
    /// Horizontal resize (the separator between panels).
    ResizeHorizontal,
    /// Vertical resize (the separator above the terminal).
    ResizeVertical,
    /// What a page asks (a diagram's tools).
    Crosshair,
    Move,
    Grab,
    Grabbing,
    NotAllowed,
    Wait,
    Progress,
    Help,
    /// Diagonal resizes: ↖↘ and ↗↙.
    ResizeDiagonal,
    ResizeAntiDiagonal,
}

/// Input method (IME) events: character composition (diacritics via
/// dead keys, Chinese, Japanese, etc.).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImeEvent {
    /// Text being composed; `cursor` is the highlighted byte range within it.
    Preedit { text: String, cursor: Option<(usize, usize)> },
    /// Final text, to insert.
    Commit(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct WindowOptions {
    pub title: String,
    /// Initial size, in logical pixels.
    pub size: Size,
    pub min_size: Size,
    pub menus: Vec<Menu>,
    /// Title bar unified with the app bar, of the given height (logical pixels):
    /// on macOS the content extends under the title bar, and the window buttons are centered
    /// on it; on Windows the system's title bar goes (the app draws the window's buttons:
    /// [`Window::window_controls`]). On other platforms the native bar remains.
    pub unified_titlebar: Option<f32>,
    /// The window shows what's behind it where the app leaves it transparent (Windows: its
    /// corners, cut by the app; drawn through DirectComposition, no system shadow).
    pub transparent: bool,
    /// The app's icon as a PNG, for the windows on Linux and the Dock on macOS when run
    /// outside the app bundle (`cargo run`). Windows takes the icon from the executable's
    /// resources instead; a bundle, from its own.
    pub icon: Option<&'static [u8]>,
}

impl Default for WindowOptions {
    fn default() -> Self {
        Self {
            title: kernel::brand::NAME.into(),
            size: Size::new(1280.0, 800.0),
            min_size: Size::new(400.0, 300.0),
            menus: Vec::new(),
            unified_titlebar: None,
            transparent: false,
            icon: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum PlatformEvent {
    Resized(PhysicalSize),
    /// What a screen reader asked of a node of the window's accessibility tree.
    Access(access::Request),
    /// The color picked with the screen eyedropper (`None`: cancelled).
    ScreenColor(Option<kernel::Rgba>),
    ScaleFactorChanged(f64),
    RedrawRequested,
    CloseRequested,
    Focused(bool),
    /// `true` when the window becomes fully hidden, `false` when it becomes visible again.
    Occluded(bool),
    Key(KeyEvent),
    Scroll(ScrollDelta),
    /// Trackpad pinch gesture: how much it zoomed in (positive) or out
    /// (negative) since the previous step, e.g. `0.05` = +5%.
    Pinch(f32),
    /// Mouse cursor position, in physical pixels.
    CursorMoved(Point),
    /// The mouse cursor left the window (moves come again as it returns).
    CursorLeft,
    /// The held modifier keys changed.
    ModifiersChanged(Modifiers),
    /// Button pressed, at the current cursor position (physical pixels).
    MouseDown {
        button: MouseButton,
        position: Point,
        modifiers: Modifiers,
    },
    MouseUp {
        button: MouseButton,
        position: Point,
    },
    /// Command from the native menu (see [`MenuItem::Command`]).
    Command(String),
    Ime(ImeEvent),
    /// The user changed the system theme.
    SystemAppearanceChanged(SystemAppearance),
    /// A background task has results (see [`Window::waker`]).
    Wake,
    /// The native menu bar is about to show (macOS): the rows' states it should have now
    /// (`Window::set_menu_states`), read again whatever changed.
    MenuOpening,
    /// Files or folders from the system's file manager are dragged over the window: all the
    /// items, once, as the drag enters, with the pointer (physical pixels). While the drag
    /// stays over the window the pointer's moves come as [`PlatformEvent::CursorMoved`]
    /// (where the system tells; otherwise the last known position stays).
    FilesHovered {
        paths: Vec<PathBuf>,
        position: Point,
    },
    /// That drag left the window or was cancelled: nothing was dropped.
    FilesHoverCancelled,
    /// Files or folders were dropped on the window: all the items, in order, at the pointer
    /// (physical pixels). Ends the hover (no [`PlatformEvent::FilesHoverCancelled`] follows).
    FilesDropped {
        paths: Vec<PathBuf>,
        position: Point,
    },
}

/// What the platform does after the app has handled an event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Control {
    Continue,
    /// Closes the window that received the event (the app exits after the last one).
    Close,
    /// Closes all windows and exits the app.
    Exit,
}

/// The app, as the platform sees it. All windows run in the same process, on
/// the main thread; events arrive with the window they belong to.
pub trait Application {
    /// A new window was created and can be used for rendering.
    fn window_opened(&mut self, window: Arc<dyn Window>);

    fn event(&mut self, window: WindowId, event: PlatformEvent) -> Control;

    /// The process ends (quit, the system's own quit too): what's still to write, written.
    fn exiting(&mut self) {}

    /// The system asked the app to open `paths` (macOS: Finder's "Open With", a file dropped
    /// on the Dock's icon), before its first window too.
    fn paths_opened(&mut self, _paths: Vec<std::path::PathBuf>) {}
}

#[derive(Debug, thiserror::Error)]
pub enum PlatformError {
    #[error("can't start the event loop: {0}")]
    EventLoop(String),
    #[error("can't create the window: {0}")]
    Window(String),
    /// What makes the app (see [`Platform::run_prepared`]) failed.
    #[error("{0}")]
    Start(String),
}

/// Makes the first window's options and the app, once the event loop exists (see
/// [`Platform::run_prepared`]); an error ends the start.
pub type Prepare = Box<dyn FnOnce() -> Result<(WindowOptions, Box<dyn Application>), String>>;

/// The concrete platform implementation.
pub trait Platform: Sized {
    /// Runs the event loop until the app closes.
    fn run(self, options: WindowOptions, app: Box<dyn Application>) -> Result<(), PlatformError> {
        self.run_prepared(Box::new(move || Ok((options, app))))
    }

    /// Runs the event loop until the app closes, with the options and the app `prepare`
    /// makes once the loop is built: the system's part of starting (the loop, the app's
    /// object) and the app's own (on other threads meanwhile) go side by side.
    fn run_prepared(self, prepare: Prepare) -> Result<(), PlatformError>;
}

#[cfg(test)]
#[path = "../tests/unit/lib.rs"]
mod tests;
