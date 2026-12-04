//! An update asked for by the updates' module (plan 85): already in the app's place (the
//! module put it there), the app started again as it ends, to reopen this run's session —
//! or its installer run (Windows, the app installed by it), which starts the app after.
//! The module puts it in place and asks; only the app quits.

/// The app started again once this process ends, session `session` reopened: `false` if
/// it couldn't be (said in the log; the app just ends, the update in place for its next
/// start).
pub fn restart(staged: &std::path::Path, session: u128) -> bool {
    self_update::install::restart(staged, Some(session))
}

/// What the app does once its windows are closed: an update put in place (the app started
/// again), or the modules loaded again in this process (its windows made again).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Restart {
    /// The update staged in this folder.
    Update(std::path::PathBuf),
    /// The modules loaded again, in this process (`crate::reload`): nothing started.
    Reload,
}

/// The app started again as `restart` says, reopening `session`.
pub fn restart_as(how: &Restart, session: u128) -> bool {
    match how {
        Restart::Update(staged) => restart(staged, session),
        Restart::Reload => false,
    }
}
