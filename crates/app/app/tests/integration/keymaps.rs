//! The tests needing a module of their own (plan 109): the app with that module, apart from
//! the app's own tests (which name none).

use super::*;

/// The modules' places, specs and shortcuts only grow: modules loaded again without some
/// (another window's selection, a test's) never take away what the others registered — a
/// console's ⌘↵ stays the console's (the race the console's key tests once lost).
#[test]
fn modules_loaded_again_without_some_keep_the_others_places() {
    let _ = crate::modules::load(&extensions::ModuleSelection::default());
    let sql = editor_language("sql");
    assert!(sql.is_some(), "the console's place");
    let run = crate::commands::spec_of(database_console::RUN).expect("its spec");
    let without = extensions::ModuleSelection {
        disabled: vec![database_console::MODULE_ID.into(), "lang.html".into()],
        ..Default::default()
    };
    let _ = crate::modules::load(&without);
    assert_eq!(editor_language("sql"), sql, "kept");
    assert_eq!(crate::commands::spec_of(database_console::RUN), Some(run));
}
