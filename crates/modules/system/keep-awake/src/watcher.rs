//! Follows the mode the settings say: always while on (the hold taken at once), off (let
//! go), or only while work runs — and the time it was turned on for. While work is watched
//! for or the time ends by itself, at once and every few seconds on the process's clock
//! (`kernel::work::every`: no thread held between two looks), a look on the `keep-awake`
//! pool reads the wall clock (its time not begun: nothing held; up: it turns itself off and
//! the computer sleeps as its own settings say) and asks whether work runs that quitting
//! would stop ([`workbench_model::app_wide::busy`]: a program in a terminal, a transfer, a
//! query), then takes or lets go of the hold; each change is told (a notification) and shown
//! (the windows look again: the button, the status bar). It runs whether the window is shown
//! or not (a locked screen is when it matters), and ends when the mode changes.

use kernel::sync::Locked;
use kernel::work::{Deadline, Work};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use power::{Mode, Phase, PowerError, wants_hold};

use crate::settings::Ended;
use workbench_model::{Notification, app_wide};

/// How often it asks whether work runs, and reads the clock for the time it's on for.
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
    let span = crate::settings::config().span;
    let waiting = span.phase(crate::clock::unix_now()) == Phase::Waiting;
    match mode {
        Mode::Off => keeper.set(None),
        // Held already: held again if the screen is asked now (or no longer).
        Mode::Always if !span.is_timed() => keeper.set(Some(keep)),
        Mode::Always | Mode::WhileWorking => {
            // Its time under way, always: held at once (a refusal said to who turned it on).
            if mode == Mode::Always {
                keeper.set((!waiting).then_some(keep))?;
            }
            // Not in tests: they check one step at a time (`step`).
            if !cfg!(test) {
                kernel::work::run(THREAD, move || look(generation, mode, &app_wide::busy));
                let every = kernel::work::every(EVERY, Work::on(THREAD), move || {
                    look(generation, mode, &app_wide::busy);
                });
                *WATCHING.locked() = Some(every);
            }
            Ok(())
        }
    }
}

/// One look, while its generation is the current one (an older mode's never acts).
fn look(generation: u64, mode: Mode, busy: &dyn Fn() -> bool) {
    if GENERATION.load(Ordering::Acquire) != generation {
        return;
    }
    // Asked only where it matters (always: the clock alone).
    let busy = mode == Mode::WhileWorking && busy();
    let _turn = TURN.locked();
    // The mode changed while it asked: nothing to do.
    if GENERATION.load(Ordering::Acquire) != generation {
        return;
    }
    step(mode, busy);
}

/// One look in `mode`, now: [`step_at`] by the wall clock.
pub fn step(mode: Mode, busy: bool) {
    step_at(crate::clock::unix_now(), mode, busy);
}

/// One look in `mode` at UNIX second `now`: the time it's on for up, it turns itself off; not
/// begun, nothing held; under way, the hold taken (while work runs, `busy`, if that's the
/// mode) — told and shown.
pub fn step_at(now: i64, mode: Mode, busy: bool) {
    if mode == Mode::Off {
        return;
    }
    let config = crate::settings::config();
    let keeper = crate::keeper::keeper();
    let phase = config.span.phase(now);
    if phase == Phase::Over {
        match crate::settings::time_up(config.span) {
            // Turned on anew meanwhile: that one's own look decides.
            Ended::Moved => return,
            // Every day: the hours ended, they come again tomorrow (nothing held till then).
            Ended::NextDay => {
                if keeper.is_held() && keeper.set(None).is_ok() {
                    app_wide::post(Notification::info(i18n::t("keep_awake.ended_hours")));
                }
                app_wide::wake();
                return;
            }
            Ended::Off => {}
        }
        let _ = keeper.set(None);
        // Its looks stop (this one's generation is no longer the current one).
        GENERATION.fetch_add(1, Ordering::AcqRel);
        let watching = WATCHING.locked().take();
        drop(watching);
        tracing::info!("keep awake's time is up");
        app_wide::post(Notification::info(i18n::t("keep_awake.time_up")));
        app_wide::wake();
        return;
    }
    let held = keeper.is_held();
    let want = phase == Phase::Running && wants_hold(mode, busy);
    if want == held {
        return;
    }
    match keeper.set(want.then(|| config.keep())) {
        Ok(()) => {
            let key = match (want, mode) {
                (true, Mode::WhileWorking) => "keep_awake.started_working",
                (false, Mode::WhileWorking) => "keep_awake.ended_working",
                (true, _) => "keep_awake.started_hours",
                // Always, under way: never let go but by its end.
                (false, _) => return,
            };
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
