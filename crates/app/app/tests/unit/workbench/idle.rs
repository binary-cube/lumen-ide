//! A module's command started after a while without input: once a spell, only in the
//! frontmost window (focused or not), shown, with nothing open over it; input starts the
//! wait again. Relax mode
//! is the one: off by default, started after the minutes its settings say.

use std::time::Duration;

use super::*;

fn window() -> Workbench {
    let (support, _) = crate::modules::load(&extensions::ModuleSelection::default());
    let mut wb = Workbench::new(Arc::new(support), Ports::local());
    wb.forget_projects();
    wb.resize(PhysicalSize::new(1200, 800), 1.0);
    wb
}

/// The tests needing a module of their own (plan 109).
#[path = "../../integration/workbench/idle.rs"]
mod integration;
