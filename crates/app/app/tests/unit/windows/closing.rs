use super::*;
use crate::app::{EditorApp, Shared};
use crate::module_manager::tests::alone;
use crate::workbench::Workbench;
use std::rc::Rc;
use std::sync::Arc;

/// A window that fell is made again unless it fell less than a minute before (a fault
/// that comes back at once would loop); another window's fall doesn't count.
#[test]
fn a_window_falling_again_soon_is_closed() {
    let start = Instant::now();
    let fallen = [(WindowId(1), start)];
    assert!(fell_lately(&fallen, (WindowId(1), start + Duration::from_secs(5))));
    assert!(!fell_lately(&fallen, (WindowId(2), start + Duration::from_secs(5))), "another");
    assert!(!fell_lately(&fallen, (WindowId(1), start + FALLS_AGAIN)), "a minute later");
    assert!(!fell_lately(&[], (WindowId(1), start)));
}

/// A window with nothing to be made again in (no system window yet) is closed as before,
/// its app let go, nothing kept as fallen.
#[test]
fn a_window_without_its_system_window_closes_when_it_falls() {
    if !alone("windows::closing::tests::a_window_without_its_system_window_closes_when_it_falls") {
        return;
    }
    let (support, _) = crate::modules::load(&extensions::ModuleSelection::default());
    let themes = crate::themes::Themes::load(&support.themes);
    let syntax = Arc::clone(&support.syntax);
    let fonts =
        std::thread::spawn(|| (text_layout::TextSystem::new(), text_layout::FontFamily::Monospace));
    let shared = Shared::new(
        (themes, syntax, fonts),
        (render_api::RenderOptions::default(), std::time::Instant::now()),
    );
    let support = Arc::new(support);
    let ports = crate::workbench::Ports::local();
    let first = Workbench::new(Arc::clone(&support), ports.clone());
    let sessions = crate::sessions::AppSessions::load();
    let mut windows =
        AppWindows::new((shared, Arc::clone(&support), ports.clone()), (first, false), sessions);
    let app = EditorApp::new(Workbench::new(support, ports), Rc::clone(&windows.shared)).unwrap();
    windows.windows.push((WindowId(3), app));
    // A second window, so the app doesn't end with the first.
    let other = EditorApp::new(
        Workbench::new(Arc::clone(&windows.support), windows.ports.clone()),
        Rc::clone(&windows.shared),
    )
    .unwrap();
    windows.windows.push((WindowId(4), other));
    let control = windows.window_fell(0, Instant::now());
    assert!(matches!(control, Control::Close));
    assert_eq!(windows.windows.len(), 1, "only the fallen one went");
    assert!(windows.fallen.is_empty(), "nothing made again");
}
