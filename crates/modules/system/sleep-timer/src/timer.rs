//! The timer: a look at every view that can sleep once a minute (idle times are minutes long),
//! on the process's clock (`kernel::work::every`, the look on the `sleep-watch` pool: no thread
//! held between looks), while some lives and some kind's sleeping is on.
//! For each: an order never taken let go; why it stays awake written to the log when that
//! changes; one left alone long enough ordered to sleep, its window woken (its view takes the
//! order at its poll). Nothing else: it knows no view, and holds no lock while it logs or
//! wakes.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use kernel::sync::Locked;
use kernel::work::{Deadline, Work};

use ui_components::sleep::{self as views, Slot};

/// How often it looks.
const LOOK_EVERY: Duration = Duration::from_secs(60);

/// The pool its looks run on (their CPU on the module's row).
const POOL: &str = "sleep-watch";

/// The looks every [`LOOK_EVERY`] while they're needed: dropped, they stop.
// process-wide: the one sleep timer of the app.
static LOOKS: Mutex<Option<Deadline>> = Mutex::new(None);

/// Whether there's work: some view lives and some kind's sleeping is on.
fn needed() -> bool {
    views::any() && views::any_on()
}

/// The looks started if they're needed and not going on (a view registered, a kind turned
/// on); nobody waits for them (in the background).
pub(crate) fn ensure_running() {
    if !needed() {
        return;
    }
    let mut looks = LOOKS.locked();
    if looks.is_some() {
        return;
    }
    *looks = Some(kernel::work::every(LOOK_EVERY, Work::on(POOL).in_background(), tick));
}

/// One tick: a look while needed; not needed any more, the looks stop (started again by
/// `ensure_running` when they are).
fn tick() {
    if needed() {
        look(Instant::now());
        return;
    }
    let mut looks = LOOKS.locked();
    // Needed again meanwhile: they go on.
    if !needed() {
        *looks = None;
    }
}

/// The looks stop (the module stopped): no deadline of its left on the clock.
pub(crate) fn stop() {
    LOOKS.locked().take();
}

/// Its looks are on the clock (the tests: none once the module stopped).
#[cfg(test)]
pub(crate) fn looking() -> bool {
    LOOKS.locked().is_some()
}

/// One look at every view (see the module).
pub(crate) fn look(now: Instant) {
    for slot in views::slots() {
        slot.drop_stale_order(now);
        let (kind, facts) = {
            let state = slot.lock();
            (state.kind, state.facts())
        };
        let Some(idle) = views::idle_for(kind.id) else {
            tell_awake(&slot, Some("its kind's sleeping is off"));
            continue;
        };
        let awake = sleep::awake_because(&facts, idle, now);
        tell_awake(&slot, awake);
        if awake.is_none() {
            slot.sleep_idle(idle);
        }
    }
}

/// Why the view in `slot` stays awake (`None`: it may sleep), written to the log only when that
/// changed since it last was (the lock let go first).
fn tell_awake(slot: &Slot, awake: Option<&'static str>) {
    let told = {
        let mut state = slot.lock();
        if state.told_awake == Some(awake) {
            return;
        }
        state.told_awake = Some(awake);
        (state.kind.id, state.key.clone())
    };
    let (kind, key) = told;
    tracing::debug!(kind, key, awake = awake.unwrap_or("no: may sleep"), "a view's sleep");
}

#[cfg(test)]
#[path = "../tests/unit/timer.rs"]
mod tests;
