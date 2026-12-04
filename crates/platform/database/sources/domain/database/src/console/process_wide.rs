//! This file's process-wide state, each with why it's the process's (`check-deps`: no new
//! one without a reason).

use super::*;

/// The open projects' ports.
// process-wide: each open project's, let go when it closes.
pub(super) static ACCESS: Mutex<Vec<(ProjectId, Arc<dyn ConsoleAccess>)>> = Mutex::new(Vec::new());

/// Who tells documents' dialects (the consoles' module, while it's on).
// process-wide: what the modules contributed, registered by the app at startup.
pub(super) static FLAVORS: Mutex<Option<FlavorOf>> = Mutex::new(None);

/// The console asked for, waiting for [`JUMP_COMMAND`] (or [`NEW_COMMAND`]).
// process-wide: the console asked for, waiting for its command.
pub(super) static PENDING: Mutex<Option<JumpRequest>> = Mutex::new(None);
