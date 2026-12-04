//! The Node runtime the projects' Node tools run on when the system has none in `PATH`:
//! the app's own (the language servers' Node, bundled or downloaded), told here by the
//! module that has it when it starts and let go when it's turned off — no module names
//! another.

use kernel::sync::RwLocked;
use std::path::PathBuf;
use std::sync::{Arc, RwLock};

/// Where the app's Node is (`None`: it has none now).
pub type NodeFinder = Arc<dyn Fn() -> Option<PathBuf> + Send + Sync>;

// process-wide: what the module with a Node tells, set as it starts, let go when it stops.
static NODE: RwLock<Option<NodeFinder>> = RwLock::new(None);

/// How the app's Node is found (the app's wiring; `None`: it has none).
pub fn use_node(finder: Option<NodeFinder>) {
    *NODE.write_locked() = finder;
}

/// Whether a module told how its Node is found (it may still find none on disk).
pub fn told() -> bool {
    NODE.read_locked().is_some()
}

/// The app's Node program, if it has one (asked off the UI thread: it may look at the disk).
pub fn node() -> Option<PathBuf> {
    let finder = NODE.read_locked().clone()?;
    finder()
}
