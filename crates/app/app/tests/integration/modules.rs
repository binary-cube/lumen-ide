//! The tests needing a module of their own (plan 109): the app with that module, apart from
//! the app's own tests (which name none).

use super::*;

/// A hidden module still answers what the others ask (the terminal running an agent's
/// session), while its window's button, its commands and its menu rows are gone.
#[test]
fn a_hidden_module_still_answers_requests() {
    let (support, _) =
        load(&ModuleSelection { hidden: vec!["terminal".into()], ..Default::default() });
    assert!(support.answers.has::<contracts::terminal::RunInTerminal>());
    assert!(support.answers.has::<contracts::terminal::RenameTerminal>());
    assert!(!support.tools.iter().any(|t| t.id() == "terminal"));
    assert!(!support.commands.iter().any(|c| c.spec.id == terminal_panel::NEW));
    let (shown, _) = load(&ModuleSelection::default());
    assert!(shown.tools.iter().any(|t| t.id() == "terminal"));
    assert!(shown.commands.iter().any(|c| c.spec.id == terminal_panel::NEW));
}
