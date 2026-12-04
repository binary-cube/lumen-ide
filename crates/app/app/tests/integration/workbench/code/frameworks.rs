//! The tests needing a module of their own (plan 109): the app with that module, apart from
//! the app's own tests (which name none).

use super::*;

/// A choice in one of a module's blocks reaches its module even when another of its blocks
/// is the one saying how (the terminal's "Behavior" block, handed over by its "Shell"
/// block's `apply`): every block of the page is applied after a choice.
#[test]
fn a_choice_reaches_its_module_whichever_block_it_s_in() {
    let (support, _) = crate::modules::load(&extensions::ModuleSelection::default());
    let mut wb = Workbench::new(Arc::new(support), Ports::local());
    // The terminal's configuration is the process's (each test thread has its own
    // settings): no other test's window applies its defaults over it meanwhile.
    let _alone = crate::modules::hold_process();
    let copying = || terminal_panel::config::current().copy_on_select;
    assert!(!copying(), "off by default");
    wb.settings_choose("terminal-behavior", "copy_on_select", 1);
    assert!(copying(), "on as soon as it's chosen");
    wb.settings_choose("terminal-behavior", "copy_on_select", 0);
    assert!(!copying());
}
