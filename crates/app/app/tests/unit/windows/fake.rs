//! A system window that isn't one: what it was asked is written down.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use kernel::sync::Locked;
use kernel::{PhysicalSize, Point, Rect};
use platform_api::{
    CursorIcon, FileManager, MenuItem, SystemAppearance, Window, WindowHandles, WindowId,
};
use raw_window_handle::{
    DisplayHandle, HandleError, HasDisplayHandle, HasWindowHandle, WindowHandle,
};

/// What a window was asked, kept outside it.
#[derive(Debug, Default)]
pub struct Told {
    pub title: Mutex<String>,
    /// The windows it brought in front.
    pub focused: Mutex<Vec<u64>>,
    pub position: Mutex<Option<Point>>,
    pub redraws: AtomicUsize,
    pub wakes: Arc<AtomicUsize>,
    pub opened: AtomicUsize,
}

#[derive(Debug)]
pub struct Fake {
    id: u64,
    pub told: Arc<Told>,
}

/// System window `id` and what it's told.
pub fn window(id: u64) -> (Arc<dyn Window>, Arc<Told>) {
    let told = Arc::new(Told::default());
    (Arc::new(Fake { id, told: Arc::clone(&told) }), told)
}

/// No system window behind it: nothing can draw in it.
#[derive(Debug)]
struct NoHandles;

impl HasWindowHandle for NoHandles {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        Err(HandleError::Unavailable)
    }
}

impl HasDisplayHandle for NoHandles {
    fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
        Err(HandleError::Unavailable)
    }
}

impl Window for Fake {
    fn id(&self) -> WindowId {
        WindowId(self.id)
    }
    fn open_window(&self) {
        self.told.opened.fetch_add(1, Ordering::SeqCst);
    }
    fn inner_size(&self) -> PhysicalSize {
        PhysicalSize::new(1000, 700)
    }
    fn scale_factor(&self) -> f64 {
        1.0
    }
    fn screen_position(&self) -> Option<Point> {
        *self.told.position.locked()
    }
    fn set_screen_position(&self, at: Point) {
        *self.told.position.locked() = Some(at);
    }
    fn request_redraw(&self) {
        self.told.redraws.fetch_add(1, Ordering::SeqCst);
    }
    fn request_redraw_at(&self, _: std::time::Instant) {}
    fn request_inner_size(&self, _: PhysicalSize) {}
    fn set_title(&self, title: &str) {
        *self.told.title.locked() = title.to_owned();
    }
    fn handles(&self) -> Arc<dyn WindowHandles> {
        Arc::new(NoHandles)
    }
    fn has_native_menu(&self) -> bool {
        false
    }
    fn pick_file(&self, _: Option<&Path>) -> Option<PathBuf> {
        None
    }
    fn pick_folder(&self, _: Option<&Path>) -> Option<PathBuf> {
        None
    }
    fn pick_save_path(&self, _: Option<&Path>, _: &str) -> Option<PathBuf> {
        None
    }
    fn clipboard_text(&self) -> Option<String> {
        None
    }
    fn set_clipboard_text(&self, _: &str) {}
    fn set_ime_cursor_area(&self, _: Rect) {}
    fn set_cursor_icon(&self, _: CursorIcon) {}
    fn show_context_menu(&self, _: &[MenuItem], _: Point) -> bool {
        false
    }
    fn drag_window(&self) {}
    fn toggle_maximize(&self) {}
    fn titlebar_inset(&self) -> f32 {
        0.0
    }
    fn reveal_in_file_manager(&self, _: &Path) {}
    fn open_url(&self, _: &str) {}
    fn file_manager(&self) -> FileManager {
        FileManager::Other
    }
    fn system_appearance(&self) -> Option<SystemAppearance> {
        None
    }
    fn focus_window(&self, id: WindowId) {
        self.told.focused.locked().push(id.0);
    }
    fn waker(&self) -> Arc<dyn Fn() + Send + Sync> {
        let wakes = Arc::clone(&self.told.wakes);
        Arc::new(move || {
            wakes.fetch_add(1, Ordering::SeqCst);
        })
    }
}
