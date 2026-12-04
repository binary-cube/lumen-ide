//! The terminal's own part of the sleeping (plan 101): programs other modules run in a
//! terminal (an agent's session) are a kind of view that can sleep ([`SESSIONS`]); when and
//! how often is the sleeping module's, never this one's. What is the terminal's:
//!
//! - what keeps a session awake ([`veto`]): its program ended, nobody can resume it (or not
//!   yet: it's starting), something typed isn't sent, its owner's record was written lately
//!   (a turn under way: told by `ResumeLaunch` asked with the idle time);
//! - how it resumes, learned from its owner ([`learn_resumes`], `ResumeLaunch`) at each
//!   window's poll on its project's clock, and every second while a session starts (a
//!   thread of its own, `terminal-start`, wakes those windows);
//! - what each holds (its process with everything it started), measured on a thread
//!   (`terminal-measure`) only while someone asked lately.

use kernel::sync::Locked;
use kernel::work::{Deadline, Work};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use contracts::terminal::ResumeLaunch;
use ui_components::sleep::{self as views, SleepKind, SleepTexts, Veto};

use crate::view::{Asked, NameSlot, asked, keyed};

/// Programs other modules run in a terminal (an agent's session), as a kind of view that can
/// sleep: their hint, their words.
pub(crate) static SESSIONS: SleepKind = SleepKind {
    id: "agent-session",
    viewer: crate::VIEWER,
    hint: Some(crate::SLEEP_HINT),
    texts: &TEXTS,
};

static TEXTS: SleepTexts = SleepTexts {
    asleep_title: "terminal.asleep_title",
    resuming: "terminal.resuming",
    by_hand: "terminal.asleep_by_hand",
    idle: "terminal.asleep_idle",
    freed: "terminal.asleep_freed",
    wake_up: "terminal.wake_up",
    how: "terminal.asleep_how",
    sleep_now: "terminal.sleep_now",
    going_to_sleep: "terminal.going_to_sleep",
    waking_up: "terminal.waking_up",
    cant: "terminal.cant_sleep",
    cant_sleeping: "terminal.cant_sleep_sleeping",
    cant_waking: "terminal.cant_sleep_waking",
};

/// Its program ended (not asleep): nothing to put to sleep.
pub(crate) const ENDED: Veto = Veto {
    id: "not running",
    menu: "terminal.sleep_now",
    refusal: "terminal.cant_sleep",
    by_hand: true,
    never: true,
};
/// Nobody says how it would come back: it can't sleep.
pub(crate) const NO_RESUME: Veto = Veto { id: "nobody can resume it", ..ENDED };
/// Just started: its owner learns how it resumes within a second or two.
pub(crate) const STARTING: Veto = Veto {
    id: "starting",
    menu: "terminal.sleep_now_starting",
    refusal: "terminal.cant_sleep_starting",
    by_hand: true,
    never: false,
};
/// Something typed isn't sent yet (it would be lost).
pub(crate) const TYPED: Veto = Veto {
    id: "text typed, not sent",
    menu: "terminal.sleep_now_typed",
    refusal: "terminal.cant_sleep_typed",
    by_hand: true,
    never: false,
};
/// Its owner's record was written lately (a turn may run): only the idle sleep waits.
pub(crate) const OWNER_BUSY: Veto =
    Veto { id: "its owner is at work", by_hand: false, never: false, ..TYPED };

/// How long a session counts as starting (its owner learning how it resumes, within a second
/// or two): past that, one still not known can't sleep, and isn't asked about often.
pub(crate) const STARTING_WITHIN: Duration = Duration::from_secs(10);

/// What of its own keeps the terminal described by `asked` awake now (`None`: nothing).
pub(crate) fn veto(asked: &Asked, now: Instant) -> Option<Veto> {
    if !asked.running || asked.pid.is_none() {
        return Some(ENDED);
    }
    if asked.resume.is_none() {
        let answered = workbench_model::presence::request::<ResumeLaunch>();
        let fresh =
            asked.started.is_some_and(|at| now.saturating_duration_since(at) < STARTING_WITHIN);
        return Some(if answered && fresh { STARTING } else { NO_RESUME });
    }
    if asked.typed {
        return Some(TYPED);
    }
    asked.owner_busy.then_some(OWNER_BUSY)
}

/// The terminal in `slot` tells its sleeping slot what keeps it awake now (its lock let go
/// first: the slot announces).
pub(crate) fn tell_veto(slot: &NameSlot) {
    let (sleeping, veto) = {
        let asked = asked(slot);
        (asked.sleeping.clone(), veto(&asked, Instant::now()))
    };
    if let Some(sleeping) = sleeping {
        sleeping.set_veto(veto);
    }
}

// ---------------------------------------------------------------------------------------
// The windows to wake while a session starts.

// process-wide: the one thread measuring every window's sessions.
static WAKES: Mutex<Vec<(kernel::ProjectId, kernel::Wake)>> = Mutex::new(Vec::new());
/// What wakes each open window, a project in it or not (by a number of its own): a terminal
/// of no project is followed by any window's poll.
// process-wide: the one thread measuring every window's sessions.
static WINDOW_WAKES: Mutex<Vec<(u64, kernel::Wake)>> = Mutex::new(Vec::new());

/// Window wake `wake` kept until the subscription returned ends (the window closed).
pub(crate) fn add_window_wake(wake: kernel::Wake) -> kernel::Subscription {
    // process-wide: ids unique within the process.
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    WINDOW_WAKES.locked().push((id, wake));
    kernel::Subscription::on_end(move || WINDOW_WAKES.locked().retain(|(w, _)| *w != id))
}

/// What wakes project `project`'s window (as it attaches; until [`unset_wake`]).
pub(crate) fn set_wake(project: kernel::ProjectId, wake: kernel::Wake) {
    let mut wakes = WAKES.locked();
    wakes.retain(|(p, _)| *p != project);
    wakes.push((project, wake));
}

/// Project `project`'s window closed: not woken any more.
pub(crate) fn unset_wake(project: kernel::ProjectId) {
    WAKES.locked().retain(|(p, _)| *p != project);
}

/// Project `project` closed: when it last asked how its terminals resume, let go.
pub(crate) fn forget_project(project: kernel::ProjectId) {
    RESUMES_ASKED.locked().retain(|(p, _)| *p != Some(project));
}

/// The windows of `projects` woken (`None`: a terminal of no project — every window, a
/// project in it or not). Called with no lock held.
pub(crate) fn wake_projects(projects: &[Option<kernel::ProjectId>]) {
    let mut wakes: Vec<kernel::Wake> = WAKES
        .locked()
        .iter()
        .filter(|(p, _)| projects.iter().any(|q| q.is_none_or(|q| q == *p)))
        .map(|(_, w)| Arc::clone(w))
        .collect();
    if projects.contains(&None) {
        wakes.extend(WINDOW_WAKES.locked().iter().map(|(_, w)| Arc::clone(w)));
    }
    for wake in wakes {
        wake();
    }
}

// ---------------------------------------------------------------------------------------
// What each session holds: measured while someone asked lately.

/// How often what they hold is measured, and for how long after someone asked.
const MEASURE_EVERY: Duration = Duration::from_secs(10);
const ASKED_WITHIN: Duration = Duration::from_secs(30);
/// The measures every [`MEASURE_EVERY`] while needed: dropped, they stop.
// process-wide: the one measuring of every window's sessions.
static MEASURING: Mutex<Option<Deadline>> = Mutex::new(None);

/// The pool the measures run on (their CPU on the module's row).
const MEASURE_POOL: &str = "terminal-measure";
/// The pool the starting terminals' wakes run on.
const START_POOL: &str = "terminal-start";

/// Whether measuring has work: some keyed terminal lives and someone asked lately.
fn measure_needed() -> bool {
    crate::view::any_keyed() && views::memory_wanted(ASKED_WITHIN)
}

/// The measures started, if they're needed and not going on: at once, then every
/// [`MEASURE_EVERY`] on the process's clock while needed (no thread held between two).
pub(crate) fn ensure_measuring() {
    if !measure_needed() {
        return;
    }
    let mut measuring = MEASURING.locked();
    if measuring.is_some() {
        return;
    }
    // The process trees kept from one measure to the next: the measures' own (one at a time,
    // nobody else takes this lock).
    let trees = Arc::new(Mutex::new(process_stats::ProcessTrees::default()));
    let once = Arc::clone(&trees);
    kernel::work::start(Work::on(MEASURE_POOL).in_background(), move || {
        measure(&mut once.locked());
    });
    let every =
        kernel::work::every(MEASURE_EVERY, Work::on(MEASURE_POOL).in_background(), move || {
            if measure_needed() {
                measure(&mut trees.locked());
                return;
            }
            let mut measuring = MEASURING.locked();
            // Needed again meanwhile: they go on.
            if !measure_needed() {
                *measuring = None;
            }
        });
    *measuring = Some(every);
}

/// Each keyed terminal's program measured with everything it started, told to its slot.
fn measure(trees: &mut process_stats::ProcessTrees) {
    let slots = keyed();
    let pids: Vec<u32> = slots.iter().filter_map(|(_, s)| asked(s).pid).collect();
    let used = trees.sample(&pids);
    for (_, slot) in &slots {
        let (sleeping, memory) = {
            let asked = asked(slot);
            (asked.sleeping.clone(), asked.pid.and_then(|pid| used.get(&pid)).map(|u| u.memory))
        };
        if let Some(sleeping) = sleeping {
            sleeping.set_memory(memory);
        }
    }
}

// ---------------------------------------------------------------------------------------
// How each session resumes, learned from its owner.

/// How often the keyed terminals' owners are asked how they resume (what the menus offer),
/// and how often while one runs not knowing it yet (a session just started: its owner learns
/// its id within a second or two, the menus follow then).
const RESUMES_EVERY: Duration = Duration::from_secs(5);
const RESUMES_SOON: Duration = Duration::from_secs(1);
/// How much earlier than [`RESUMES_SOON`] a window may ask again: its poll comes a moment after
/// the wake that called it, so a second's wakes give polls a little under or over a second
/// apart (without it, every other one would be skipped).
const RESUMES_SLACK: Duration = Duration::from_millis(200);
/// When each project's window last asked (`None`: terminals of no project).
type ResumesAsked = Vec<(Option<kernel::ProjectId>, Instant)>;
// process-wide: the one thread measuring every window's sessions.
static RESUMES_ASKED: Mutex<ResumesAsked> = Mutex::new(Vec::new());

/// Whether a window should ask again now, `last` asked when it did (`None`: never): every
/// [`RESUMES_EVERY`], or every [`RESUMES_SOON`] while `unknown` (one of its terminals is
/// starting, not knowing how it resumes; looked at only then).
pub(crate) fn resumes_due(
    last: Option<Instant>,
    now: Instant,
    unknown: impl FnOnce() -> bool,
) -> bool {
    let Some(last) = last else { return true };
    let since = now.saturating_duration_since(last);
    since >= RESUMES_EVERY || (since + RESUMES_SLACK >= RESUMES_SOON && unknown())
}

/// When project `project`'s window last asked (each project on its own clock: another
/// window's asking never holds this one back).
pub(crate) fn resumes_asked_at(
    asked: &ResumesAsked,
    project: Option<kernel::ProjectId>,
) -> Option<Instant> {
    asked.iter().find(|(p, _)| *p == project).map(|(_, at)| *at)
}

/// Project `project`'s window asked at `now`.
pub(crate) fn note_resumes_asked(
    asked: &mut ResumesAsked,
    project: Option<kernel::ProjectId>,
    now: Instant,
) {
    match asked.iter_mut().find(|(p, _)| *p == project) {
        Some((_, at)) => *at = now,
        None => asked.push((project, now)),
    }
}

/// The keyed terminals just started, their owner not having said yet how they resume: each
/// with its project and until when it's followed ([`STARTING_WITHIN`] after its start).
type Starting = Vec<(std::sync::Weak<NameSlot>, Option<kernel::ProjectId>, Instant)>;
// process-wide: the one thread measuring every window's sessions.
static STARTING_LIST: Mutex<Starting> = Mutex::new(Vec::new());
/// The wakes every [`RESUMES_SOON`] while some terminal starts: dropped, they stop.
// process-wide: the one follower of every window's starting terminals.
static STARTING_WAKES: Mutex<Option<Deadline>> = Mutex::new(None);

/// A keyed terminal of `project` just started: its window woken every [`RESUMES_SOON`] while
/// it's starting (its poll asks how it resumes, the menus follow), even a quiet one that
/// nothing else wakes — for [`STARTING_WITHIN`] at most (and once more after, so its menus
/// stop saying "starting"), by a thread that ends with the last.
pub(crate) fn follow_start(slot: &Arc<NameSlot>, project: Option<kernel::ProjectId>) {
    let until = Instant::now() + STARTING_WITHIN;
    STARTING_LIST.locked().push((Arc::downgrade(slot), project, until));
    let mut wakes = STARTING_WAKES.locked();
    if wakes.is_none() {
        *wakes = Some(kernel::work::every(RESUMES_SOON, Work::on(START_POOL), wake_starting));
    }
}

/// Whether the terminal described by `asked` is starting: running, its owner not having said
/// yet how it resumes, within [`STARTING_WITHIN`] of its start.
fn starting(asked: &Asked, now: Instant) -> bool {
    veto(asked, now) == Some(STARTING)
}

/// The terminals still starting kept (those known, gone or past their time let go: one past
/// its time told what keeps it awake now, no longer "starting"), and their projects.
pub(crate) fn still_starting(list: &mut Starting, now: Instant) -> Vec<Option<kernel::ProjectId>> {
    let mut projects: Vec<Option<kernel::ProjectId>> = Vec::new();
    list.retain(|(slot, project, until)| {
        let Some(slot) = slot.upgrade() else { return false };
        if now >= *until {
            tell_veto(&slot);
            return false;
        }
        let keep = starting(&asked(&slot), now);
        if keep && !projects.contains(project) {
            projects.push(*project);
        }
        keep
    });
    projects
}

/// One wake of the windows of the terminals starting (every [`RESUMES_SOON`]); none left, the
/// wakes stop (started again by the next one).
fn wake_starting() {
    {
        // Taken out and looked at without the list's lock (each slot has its own).
        let mut list = std::mem::take(&mut *STARTING_LIST.locked());
        let projects = still_starting(&mut list, Instant::now());
        let left = {
            let mut kept = STARTING_LIST.locked();
            // Started meanwhile: kept with them.
            list.append(&mut kept);
            *kept = list;
            !kept.is_empty()
        };
        if !projects.is_empty() {
            wake_projects(&projects);
        }
        if left {
            return;
        }
        let mut wakes = STARTING_WAKES.locked();
        // One started meanwhile: they go on.
        if STARTING_LIST.locked().is_empty() {
            *wakes = None;
        }
    }
}

/// The measures and the wakes leave the clock (the module stopped): no deadline of its left.
pub(crate) fn stop() {
    MEASURING.locked().take();
    STARTING_WAKES.locked().take();
}

/// Its measures or wakes are on the clock (the tests: none once stopped).
#[cfg(test)]
pub(crate) fn on_the_clock() -> bool {
    MEASURING.locked().is_some() || STARTING_WAKES.locked().is_some()
}

/// Each running keyed terminal of the window's project told how it resumes, as its owner says
/// now (asked off the menus, which read only this; nobody answers: it can't sleep), and
/// whether its owner is at work (asked again with the idle time, while sleeping is on).
fn learn_resumes(host: &mut dyn workbench_model::WorkbenchHost) {
    if !crate::view::any_keyed() {
        return;
    }
    let project = host.project_id();
    let now = Instant::now();
    // Some terminal of its project is starting (memory only; a short while, then it's asked
    // at the usual pace).
    let unknown = || {
        keyed().iter().any(|(_, slot)| {
            let asked = asked(slot);
            asked.project.is_none_or(|p| Some(p) == project) && starting(&asked, now)
        })
    };
    // When it last asked, read and let go: deciding looks at the terminals (their locks),
    // never under this one.
    let last = resumes_asked_at(&RESUMES_ASKED.locked(), project);
    if !resumes_due(last, now, unknown) {
        return;
    }
    note_resumes_asked(&mut RESUMES_ASKED.locked(), project, now);
    let idle = views::idle_for(SESSIONS.id);
    for (key, slot) in keyed() {
        let ours = {
            let asked = asked(&slot);
            asked.pid.is_some() && asked.project.is_none_or(|p| Some(p) == project)
        };
        if !ours {
            continue;
        }
        // Asked outside the slot's lock (it reaches another module).
        let resume = host.ask(ResumeLaunch { key: key.clone(), idle: Duration::ZERO }).flatten();
        let owner_busy = match idle {
            Some(idle) if resume.is_some() => {
                host.ask(ResumeLaunch { key: key.clone(), idle }).flatten().is_none()
            }
            _ => false,
        };
        {
            let mut asked = asked(&slot);
            asked.resume = resume;
            asked.owner_busy = owner_busy;
        }
        tell_veto(&slot);
    }
}

/// The terminal's part of each window's poll: how its sessions resume, learned; their
/// memory measured while someone shows it.
#[derive(Debug)]
pub(crate) struct Sleeper;

impl workbench_model::ProjectService for Sleeper {
    fn attach(&self, project: &workbench_model::ProjectContext<'_>) -> Vec<kernel::Subscription> {
        set_wake(project.id, Arc::clone(&project.wake));
        let (id, root) = (project.id, project.root.to_path_buf());
        // Closed: not woken any more, its terminals' history store let go.
        vec![kernel::Subscription::on_end(move || {
            unset_wake(id);
            forget_project(id);
            pty::spill::release(&root);
        })]
    }

    /// A window, a project in it or not: woken for a terminal of no project.
    fn window_opened(&self, wake: &Arc<dyn Fn() + Send + Sync>) -> Vec<kernel::Subscription> {
        vec![add_window_wake(Arc::clone(wake))]
    }

    fn poll(&self, host: &mut dyn workbench_model::WorkbenchHost) -> bool {
        learn_resumes(host);
        ensure_measuring();
        false
    }
}

#[cfg(test)]
#[path = "../tests/unit/sleep.rs"]
mod tests;
