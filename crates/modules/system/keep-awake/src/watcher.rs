//! Follows the mode the settings say: always while on (the hold taken at once), off (let
//! go), or only while work runs — then, at once and every few seconds on the process's
//! clock (`kernel::work::every`: no thread held between two looks), a look on the
//! `keep-awake` pool asks whether work runs that quitting would stop
//! ([`workbench_model::app_wide::busy`]: a program in a terminal, a transfer, a query) and
//! takes or lets go of the hold; each change is told (a notification) and shown (the windows
//! look again: the button, the status bar). It runs whether the window is shown or not (a
//! locked screen is when it matters), and ends when the mode changes.

use kernel::sync::Locked;
use kernel::work::{Deadline, Work};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use power::{Mode, PowerError, wants_hold};
use workbench_model::{Notification, app_wide};

/// How often it asks whether work runs.
pub const EVERY: Duration = Duration::from_secs(5);
/// Its thread's name (its CPU on the module's row in the Task Manager).
pub const THREAD: &str = "keep-awake";

/// Bumped at each mode followed: a thread of an older one ends.
// process-wide: the system's power assertion, one for the app.
static GENERATION: AtomicU64 = AtomicU64::new(0);
/// Held while the mode changes and while a look acts: an older thread's look never undoes
/// what a newer mode did.
// process-wide: the system's power assertion, one for the app.
static TURN: Mutex<()> = Mutex::new(());
/// The looks every [`EVERY`] while work runs is the mode: dropped, they stop.
// process-wide: the system's power assertion, one for the app.
static WATCHING: Mutex<Option<Deadline>> = Mutex::new(None);

/// Follows `mode`: the hold taken or let go now (always / off), or watched for (while work
/// runs). `Err`: the system wouldn't keep awake (nothing held).
pub fn follow(mode: Mode) -> Result<(), PowerError> {
    let _turn = TURN.locked();
    let generation = GENERATION.fetch_add(1, Ordering::AcqRel) + 1;
    let keeper = crate::keeper::keeper();
    let keep = crate::settings::config().keep();
    // An older mode's looks stop (one already given to the pool sees the new generation).
    *WATCHING.locked() = None;
    match mode {
        Mode::Off => keeper.set(None),
        // Held already: held again if the screen is asked now (or no longer).
        Mode::Always => keeper.set(Some(keep)),
        Mode::WhileWorking => {
            // Not in tests: they check one step at a time (`step`).
            if !cfg!(test) {
                kernel::work::run(THREAD, move || look(generation, &app_wide::busy));
                let every = kernel::work::every(EVERY, Work::on(THREAD), move || {
                    look(generation, &app_wide::busy);
                });
                *WATCHING.locked() = Some(every);
            }
            Ok(())
        }
    }
}

/// One look, while its generation is the current one (an older mode's never acts).
fn look(generation: u64, busy: &dyn Fn() -> bool) {
    if GENERATION.load(Ordering::Acquire) != generation {
        return;
    }
    let busy = busy();
    let _turn = TURN.locked();
    // The mode changed while it asked: nothing to do.
    if GENERATION.load(Ordering::Acquire) != generation {
        return;
    }
    step(busy);
}

/// One look: the hold taken while work runs (`busy`), let go once it ends — told and shown.
pub fn step(busy: bool) {
    let keeper = crate::keeper::keeper();
    let held = keeper.is_held();
    let want = wants_hold(Mode::WhileWorking, busy);
    if want == held {
        return;
    }
    match keeper.set(want.then(|| crate::settings::config().keep())) {
        Ok(()) => {
            let key = if want { "keep_awake.started_working" } else { "keep_awake.ended_working" };
            app_wide::post(Notification::info(i18n::t(key)));
        }
        Err(why) => {
            let text = i18n::tr!("keep_awake.failed", why = why.to_string().as_str());
            app_wide::post(Notification::warning(text));
        }
    }
    app_wide::wake();
}

#[cfg(test)]
#[path = "../tests/unit/watcher.rs"]
mod tests;
