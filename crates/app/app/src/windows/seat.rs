//! A project's place in a window. Several projects' apps may share one system window
//! ([`super::groups`]), one on screen at a time: each is given a [`SeatWindow`], a proxy of
//! the system window it sits in now, with an identity that stays when it moves to another.
//! While its project isn't on screen nothing of it reaches the system window (a frame, the
//! pointer's shape, the title, the menus); its background work still wakes it, and only it.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use kernel::sync::Locked;
use kernel::{PhysicalSize, Point, Rect};
use platform_api::{
    CursorIcon, FileManager, FloatingLayer, IconMenu, ImageReader, Menu, MenuItem,
    SystemAppearance, SystemSign, WebInbox, WebSource, WebView, Window, WindowHandles, WindowId,
    access,
};

/// What a seat asks of the windows, done after the event it was asked in.
#[derive(Debug, Clone, PartialEq)]
pub enum SeatAsk {
    /// The project in seat `0` shown in its window, that window brought to the front.
    Show(WindowId),
    /// The window seat `0` sits in closed, with every project in it.
    CloseWindow(WindowId),
    /// What a module asks of the window's projects (the first: the seat asking).
    Group(WindowId, workbench_model::GroupAsk),
}

/// The asks waiting, in order (shared by every seat).
pub type Asks = Arc<Mutex<Vec<SeatAsk>>>;

type Waker = Arc<dyn Fn() + Send + Sync>;

/// The system window a seat's workers wake: another once the seat moves.
#[derive(Clone)]
struct WakeTarget(Arc<Mutex<Waker>>);

impl std::fmt::Debug for WakeTarget {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("WakeTarget")
    }
}

impl WakeTarget {
    fn wake(&self) {
        // Called after the lock is let go.
        let wake = Arc::clone(&self.0.locked());
        wake();
    }
}

/// What the seats of the app share: their asks, and how many times every one was woken.
#[derive(Debug, Clone, Default)]
pub struct Common {
    pub asks: Asks,
    /// Counts the wakes meant for every window ([`Window::app_waker`]).
    pub everyone: Arc<AtomicU64>,
}

/// The window as a project's app sees it: a proxy of the system window it sits in.
#[derive(Debug)]
pub struct SeatWindow {
    id: WindowId,
    within: Mutex<Arc<dyn Window>>,
    shown: AtomicBool,
    /// The title it has, put on the window each time it's shown.
    title: Mutex<Option<String>>,
    wake_target: WakeTarget,
    /// Its background work finished something since it was last polled.
    woken: Arc<AtomicBool>,
    common: Common,
}

impl SeatWindow {
    /// Seat `id` in the system window `within`, not on screen yet.
    pub fn new(id: WindowId, within: Arc<dyn Window>, common: Common) -> Self {
        let wake_target = WakeTarget(Arc::new(Mutex::new(within.waker())));
        Self {
            id,
            within: Mutex::new(within),
            shown: AtomicBool::new(false),
            title: Mutex::default(),
            wake_target,
            woken: Arc::default(),
            common,
        }
    }

    /// The system window it sits in.
    pub fn within(&self) -> Arc<dyn Window> {
        Arc::clone(&self.within.locked())
    }

    /// It sits in `window` from now on: what wakes it wakes that one.
    pub fn move_to(&self, window: Arc<dyn Window>) {
        *self.wake_target.0.locked() = window.waker();
        *self.within.locked() = window;
    }

    /// On screen or not; shown, the window takes its title.
    pub fn set_shown(&self, shown: bool) {
        self.shown.store(shown, Ordering::Relaxed);
        if shown && let Some(title) = &*self.title.locked() {
            self.within().set_title(title);
        }
    }

    pub fn is_shown(&self) -> bool {
        self.shown.load(Ordering::Relaxed)
    }

    /// Whether its background work woke it since the last call.
    pub fn take_woken(&self) -> bool {
        self.woken.swap(false, Ordering::AcqRel)
    }

    /// The window, while its project is on screen.
    fn on_screen(&self) -> Option<Arc<dyn Window>> {
        self.is_shown().then(|| self.within())
    }

    fn ask(&self, ask: SeatAsk) {
        self.common.asks.locked().push(ask);
        // Acted on after an event: one comes even when none is on its way.
        self.wake_target.wake();
    }
}

impl Window for SeatWindow {
    fn id(&self) -> WindowId {
        self.id
    }
    fn access_asked(&self) -> Option<u64> {
        self.on_screen()?.access_asked()
    }
    fn update_access(&self, frame: &access::Frame, previous: Option<&access::Frame>) {
        if let Some(w) = self.on_screen() {
            w.update_access(frame, previous);
        }
    }
    fn open_window(&self) {
        self.within().open_window();
    }
    fn inner_size(&self) -> PhysicalSize {
        self.within().inner_size()
    }
    fn scale_factor(&self) -> f64 {
        self.within().scale_factor()
    }
    fn screen_position(&self) -> Option<Point> {
        self.within().screen_position()
    }
    fn set_screen_position(&self, at: Point) {
        if let Some(w) = self.on_screen() {
            w.set_screen_position(at);
        }
    }
    fn request_redraw(&self) {
        if let Some(w) = self.on_screen() {
            w.request_redraw();
        }
    }
    fn refresh_interval(&self) -> Option<Duration> {
        self.within().refresh_interval()
    }
    fn system_idle(&self) -> Option<Duration> {
        self.within().system_idle()
    }
    fn request_redraw_at(&self, at: Instant) {
        if let Some(w) = self.on_screen() {
            w.request_redraw_at(at);
        }
    }
    fn request_inner_size(&self, size: PhysicalSize) {
        if let Some(w) = self.on_screen() {
            w.request_inner_size(size);
        }
    }
    fn set_title(&self, title: &str) {
        *self.title.locked() = Some(title.to_owned());
        if let Some(w) = self.on_screen() {
            w.set_title(title);
        }
    }
    fn handles(&self) -> Arc<dyn WindowHandles> {
        self.within().handles()
    }
    fn has_native_menu(&self) -> bool {
        self.within().has_native_menu()
    }
    fn pick_file(&self, start_dir: Option<&Path>) -> Option<PathBuf> {
        self.within().pick_file(start_dir)
    }
    fn pick_folder(&self, start_dir: Option<&Path>) -> Option<PathBuf> {
        self.within().pick_folder(start_dir)
    }
    fn pick_save_path(&self, start_dir: Option<&Path>, file_name: &str) -> Option<PathBuf> {
        self.within().pick_save_path(start_dir, file_name)
    }
    fn clipboard_text(&self) -> Option<String> {
        self.within().clipboard_text()
    }
    fn set_clipboard_text(&self, text: &str) {
        self.within().set_clipboard_text(text);
    }
    fn set_clipboard_image(&self, width: usize, height: usize, rgba: &[u8]) {
        self.within().set_clipboard_image(width, height, rgba);
    }
    fn clipboard_files(&self) -> Vec<PathBuf> {
        self.within().clipboard_files()
    }
    fn set_clipboard_files(&self, paths: &[PathBuf]) {
        self.within().set_clipboard_files(paths);
    }
    fn clipboard_image_reader(&self) -> Option<ImageReader> {
        self.within().clipboard_image_reader()
    }
    fn set_ime_cursor_area(&self, area: Rect) {
        if let Some(w) = self.on_screen() {
            w.set_ime_cursor_area(area);
        }
    }
    fn set_cursor_icon(&self, icon: CursorIcon) {
        if let Some(w) = self.on_screen() {
            w.set_cursor_icon(icon);
        }
    }
    fn show_context_menu(&self, items: &[MenuItem], position: Point) -> bool {
        self.on_screen().is_some_and(|w| w.show_context_menu(items, position))
    }
    fn drag_window(&self) {
        if let Some(w) = self.on_screen() {
            w.drag_window();
        }
    }
    fn toggle_maximize(&self) {
        if let Some(w) = self.on_screen() {
            w.toggle_maximize();
        }
    }
    fn titlebar_inset(&self) -> f32 {
        self.within().titlebar_inset()
    }
    fn window_controls(&self) -> bool {
        self.within().window_controls()
    }
    fn minimize(&self) {
        if let Some(w) = self.on_screen() {
            w.minimize();
        }
    }
    fn toggle_fullscreen(&self) {
        if let Some(w) = self.on_screen() {
            w.toggle_fullscreen();
        }
    }
    fn set_always_on_top(&self, on: bool) {
        if let Some(w) = self.on_screen() {
            w.set_always_on_top(on);
        }
    }
    fn can_keep_on_top(&self) -> bool {
        self.within().can_keep_on_top()
    }
    fn maximize_hovered(&self) -> bool {
        self.on_screen().is_some_and(|w| w.maximize_hovered())
    }
    fn is_fullscreen(&self) -> bool {
        self.within().is_fullscreen()
    }
    fn display_id(&self) -> Option<String> {
        self.within().display_id()
    }
    fn is_maximized(&self) -> bool {
        self.within().is_maximized()
    }
    fn set_maximize_button(&self, rect: Option<Rect>) {
        if let Some(w) = self.on_screen() {
            w.set_maximize_button(rect);
        }
    }
    fn reveal_in_file_manager(&self, path: &Path) {
        self.within().reveal_in_file_manager(path);
    }
    fn open_url(&self, url: &str) {
        self.within().open_url(url);
    }
    fn open_in_browser(&self, path: &Path) {
        self.within().open_in_browser(path);
    }
    fn web_view_holes(&self) -> bool {
        self.within().web_view_holes()
    }
    fn web_view(
        &self,
        page: (WebSource<'_>, Rect),
        kept: (&Path, WebInbox),
    ) -> Option<Box<dyn WebView>> {
        self.on_screen()?.web_view(page, kept)
    }
    fn floating_layer(&self) -> Option<Box<dyn FloatingLayer>> {
        self.on_screen()?.floating_layer()
    }
    fn file_manager(&self) -> FileManager {
        self.within().file_manager()
    }
    fn sample_screen_color(&self) -> bool {
        self.on_screen().is_some_and(|w| w.sample_screen_color())
    }
    fn set_menus(&self, menus: Vec<Menu>) {
        if let Some(w) = self.on_screen() {
            w.set_menus(menus);
        }
    }
    fn set_menu_states(&self, disabled: Vec<String>) {
        if let Some(w) = self.on_screen() {
            w.set_menu_states(disabled);
        }
    }
    fn set_icon_menu(&self, menu: IconMenu) {
        self.within().set_icon_menu(menu);
    }
    fn set_system_sign(&self, sign: Option<SystemSign>) {
        self.within().set_system_sign(sign);
    }
    /// `id` is a seat's: its project shown where it sits, then its window in front.
    fn focus_window(&self, id: WindowId) {
        self.ask(SeatAsk::Show(id));
    }
    fn can_sample_screen_color(&self) -> bool {
        self.within().can_sample_screen_color()
    }
    fn system_appearance(&self) -> Option<SystemAppearance> {
        self.within().system_appearance()
    }
    fn reduce_motion(&self) -> bool {
        self.within().reduce_motion()
    }
    fn power_saving(&self) -> bool {
        self.within().power_saving()
    }
    /// Wakes this seat wherever it sits by then: a worker started before it moved wakes
    /// the window it's in now.
    fn waker(&self) -> Arc<dyn Fn() + Send + Sync> {
        let (woken, target) = (Arc::clone(&self.woken), self.wake_target.clone());
        Arc::new(move || {
            woken.store(true, Ordering::Release);
            target.wake();
        })
    }
    fn app_waker(&self) -> Arc<dyn Fn() + Send + Sync> {
        let everyone = Arc::clone(&self.common.everyone);
        let wake = self.within().app_waker();
        Arc::new(move || {
            everyone.fetch_add(1, Ordering::AcqRel);
            wake();
        })
    }
}

#[cfg(test)]
#[path = "../../tests/unit/windows/seat.rs"]
mod tests;
