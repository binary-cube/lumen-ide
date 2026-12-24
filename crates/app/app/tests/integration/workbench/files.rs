//! The tests needing a module of their own (plan 109): the app with that module, apart from
//! the app's own tests (which name none).

use super::*;

/// Closing the project (its tabs closed first, as the app does) lets go of everything it
/// held — its data, its services (its language servers' registry), its watcher, its windows
/// and panels, the Task Manager's row — and the window shows the start screen, titled with
/// the app's name alone.
#[test]
fn closing_the_project_lets_go_of_it_and_shows_the_start_screen() {
    let (dir, _dir_held) = project("drop");
    let mut wb = workbench();
    wb.open_project(&dir).unwrap();
    wb.open_file(&dir.join("a.php")).unwrap();
    let id = wb.data.id;
    let generations = Arc::downgrade(&wb.data.generations);
    let symbols = Arc::downgrade(&wb.data.symbols);
    let settings = wb.data.settings.as_ref().map(Arc::downgrade).unwrap();
    assert!(language_servers::projects::project(id).is_some());
    assert!(wb.watchers.tree.is_some());
    assert!(!wb.tools.sides.is_empty(), "the project panel shows");
    wb.refresh_task_data();
    assert!(wb.task.data.snapshot().projects.iter().any(|p| p.id == id));

    wb.freeze_session();
    while wb.tab_count() > 0 {
        wb.close_tab(wb.tab_count() - 1);
    }
    wb.close_project();

    assert!(wb.project_root().is_none());
    assert!(generations.upgrade().is_none(), "the project's data is dropped");
    assert!(settings.upgrade().is_none(), "its own settings are dropped");
    assert!(language_servers::projects::project(id).is_none(), "its servers are let go");
    assert!(eventually(|| symbols.upgrade().is_none()), "its symbol index is let go");
    assert_ne!(wb.data.id, id);
    assert!(wb.watchers.tree.is_none());
    assert!(wb.tools.sides.is_empty() && wb.tools.parked.is_empty());
    assert!(wb.tools.windows.is_empty() && wb.tools.bottom.is_none());
    assert!(wb.task.data.snapshot().projects.is_empty(), "the Task Manager no longer lists it");
    assert!(wb.home_visible());
    assert_eq!(wb.title(), kernel::brand::NAME);
    assert!(!wb.command_applies(crate::commands::CLOSE_PROJECT));
    kernel::scratch::remove_all(&dir);
}
