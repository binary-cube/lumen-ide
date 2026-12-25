use super::*;
use crate::app::Shared;
use crate::module_manager::tests::alone;

/// The modules applied: the load in use stopped at once, the events wait while the new one
/// comes, then it's the one in use (its modules running), nothing left waiting.
#[test]
fn applying_the_modules_puts_a_new_load_in_use() {
    if !alone("windows::reloading::tests::applying_the_modules_puts_a_new_load_in_use") {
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
        AppWindows::new((shared, Arc::clone(&support), ports), (first, false), sessions);
    windows.begin_reload(Vec::new());
    assert!(support.manager.stopped(), "the old load's modules stopped first");
    let control = kernel::eventually::found(
        "the load never came",
        std::time::Duration::from_secs(120),
        || windows.poll_reload(),
    );
    assert!(matches!(control, Control::Continue));
    assert!(windows.reloading.is_none());
    assert!(!Arc::ptr_eq(&windows.support, &support), "the new load in use");
    assert!(!windows.support.manager.stopped());
}

/// A window made again reopens its project (its tabs with it), else the files it had open.
#[test]
fn a_window_reopens_its_project_else_its_files() {
    use workspace::sessions::SessionWindow;
    let project = std::path::PathBuf::from("/work/app");
    let file = std::path::PathBuf::from("/notes/todo.md");
    let with = SessionWindow {
        project: Some(project.clone()),
        files: vec![file.clone()],
        ..Default::default()
    };
    assert_eq!(reopened(&with), vec![project]);
    let loose = SessionWindow { project: None, files: vec![file.clone()], ..Default::default() };
    assert_eq!(reopened(&loose), vec![file]);
    assert!(
        reopened(&SessionWindow { project: None, files: Vec::new(), ..Default::default() })
            .is_empty()
    );
}

/// A window whose app couldn't start again is closed at its next event (never left on the
/// old picture, deaf to its close button).
#[test]
fn a_window_without_its_app_closes_at_its_next_event() {
    if !alone("windows::reloading::tests::a_window_without_its_app_closes_at_its_next_event") {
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
    let mut windows = AppWindows::new((shared, support, ports), (first, false), sessions);
    let id = WindowId(7);
    windows.orphaned.push(id);
    let control =
        platform_api::Application::event(&mut windows, id, platform_api::PlatformEvent::Wake);
    assert!(matches!(control, Control::Close));
    assert!(windows.orphaned.is_empty(), "once");
}
