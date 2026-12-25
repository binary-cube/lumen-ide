//! All windows in a single process.
//!
//! - **Shared:** fonts and the text system, grammars and modules (`LanguageSupport`),
//!   themes, the GPU (device, glyph atlas, textures), the semantic model.
//! - **Isolated per window / project:** the workbench (tabs, documents), the indexer and
//!   `<project dir>/`, terminals, watchers, the render surface.
//! - **Error isolation:** a panic while handling an event touches only its window: it's made
//!   again with its project and says so (closed if it falls again soon); the others keep
//!   going.

use std::collections::HashMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::rc::Rc;
use std::sync::Arc;

use platform_api::{Application, Control, PlatformEvent, Window, WindowId};

use crate::app::{EditorApp, Shared};
use crate::modules::LanguageSupport;
use crate::workbench::{Ports, Workbench};

mod closing;
#[cfg(test)]
#[path = "../tests/unit/windows/fake.rs"]
mod fake;
mod groups;
mod projects;
mod reloading;
mod reopening;
pub(crate) mod seat;
mod switching;

pub struct AppWindows {
    shared: Rc<Shared>,
    support: Arc<LanguageSupport>,
    /// The ports each window's workbench reaches the outside through.
    ports: Ports,
    /// The first window's workbench (prepared in `main`, with the command-line arguments).
    first: Option<Workbench>,
    /// The command line gave only a project: the first window reopens its session.
    first_restores: bool,
    /// Each project's app, by its seat (`seat`): the same when it moves to another window.
    windows: Vec<(WindowId, EditorApp)>,
    /// The system windows and the seats in each.
    groups: groups::Groups,
    /// The system windows left empty (their projects moved or closed): closed at their next
    /// event.
    gone: Vec<WindowId>,
    /// The recent projects' version the app icon's menu shows (`None`: not set yet).
    dock: Option<u64>,
    /// This run's session and the past ones (plan 78).
    sessions: crate::sessions::AppSessions,
    /// A window opened or closed since the session was last recorded.
    windows_changed: bool,
    /// A past session reopening, and the window that asked (its status bar shows it).
    reopen: Option<(workspace::sessions::Reopen, WindowId)>,
    /// The loop woken when the reopening's next step is due.
    reopen_wake: Option<kernel::work::Later>,
    /// A session asked to reopen while what of it still exists is looked at (on a worker),
    /// and the window that asked.
    reopen_found:
        Option<(std::sync::mpsc::Receiver<Vec<workspace::sessions::SessionWindow>>, WindowId)>,
    /// The shared windows a session reopening brings back.
    reopen_groups: reopening::Regrouping,
    /// The progress the asking window shows (changed only when it does).
    reopen_shown: Option<(usize, usize)>,
    waker: Option<Arc<dyn Fn() + Send + Sync>>,
    /// The session to reopen once the first window is there (the app started again after an
    /// update: `--reopen-session`).
    reopen_at_start: Option<u128>,
    /// An update in place (its staged folder): the app started again as it ends.
    update: Option<crate::updating::Restart>,
    /// What the app started, taken as its last window goes (while the tree still hangs
    /// together): stopped as it ends.
    leaving: Option<process::descendants::Descendants>,
    /// The modules applied again: the load on its way and the windows waiting for it.
    reloading: Option<reloading::Waiting>,
    /// The windows made again whose project or files reopen after their first frame.
    reopening: Vec<(WindowId, Vec<std::path::PathBuf>)>,
    /// The windows whose app couldn't start again after the modules were applied: closed
    /// at their next event.
    orphaned: Vec<WindowId>,
    /// The windows that fell lately, and when: one falling again so soon is closed.
    fallen: Vec<(WindowId, std::time::Instant)>,
}

impl AppWindows {
    pub fn new(
        (shared, support, ports): (Shared, Arc<LanguageSupport>, Ports),
        (first, first_restores): (Workbench, bool),
        sessions: crate::sessions::AppSessions,
    ) -> Self {
        Self {
            shared: Rc::new(shared),
            support,
            ports,
            first: Some(first),
            first_restores,
            windows: Vec::new(),
            groups: groups::Groups::default(),
            gone: Vec::new(),
            dock: None,
            sessions,
            windows_changed: false,
            reopen: None,
            reopen_wake: None,
            reopen_found: None,
            reopen_groups: Default::default(),
            reopen_shown: None,
            waker: None,
            reopen_at_start: None,
            update: None,
            leaving: None,
            reloading: None,
            reopening: Vec::new(),
            orphaned: Vec::new(),
            fallen: Vec::new(),
        }
    }

    /// Session `id` reopened once the first window is there (started again after an update).
    pub fn reopen_at_start(mut self, id: Option<u128>) -> Self {
        self.reopen_at_start = id;
        self
    }
}

impl Application for AppWindows {
    /// Opened as a later start's (the first window's, once there's one).
    fn paths_opened(&mut self, paths: Vec<std::path::PathBuf>) {
        crate::instance::hand_in(paths);
        self.open_handed();
    }

    fn window_opened(&mut self, window: Arc<dyn Window>) {
        // The modules loading again: this window waits for the new load with the others
        // (an app made now would run on the stopped one's modules).
        if self.reloading.is_some() {
            return self.join_reload(window);
        }
        let (workbench, paths, restore) = match self.first.take() {
            Some(workbench) => (workbench, Vec::new(), std::mem::take(&mut self.first_restores)),
            None => {
                let paths = match self.shared.take_pending() {
                    crate::app::Opening::Seat(id, place) => {
                        return self.seat_opened(window, (id, place));
                    }
                    crate::app::Opening::Paths(paths) => paths,
                };
                let workbench = Workbench::new(Arc::clone(&self.support), self.ports.clone());
                (workbench, paths, false)
            }
        };
        let mut app = match EditorApp::new(workbench, Rc::clone(&self.shared)) {
            Ok(app) => app,
            Err(e) => {
                tracing::error!(error = %e, "the window couldn't start");
                return;
            }
        };
        let window: Arc<dyn Window> = self.groups.open(window);
        let id = window.id();
        if self.windows.is_empty() {
            self.first_window(&window);
        }
        let opened = catch_unwind(AssertUnwindSafe(|| {
            app.window_opened(window);
            app.open_initial_paths(&paths);
            if restore {
                app.restore_session();
            }
            crate::startup::mark("window's paths opened");
        }));
        match opened {
            Ok(()) => {
                tracing::info!(windows = self.windows.len() + 1, "window opened");
                self.windows.push((id, app));
                self.count_windows();
                self.windows_changed = true;
                if let Some((reopen, _)) = &mut self.reopen {
                    reopen.appeared(id.0, std::time::Instant::now());
                    self.reopen_groups.opened(id);
                }
                self.reopen_after_update(id);
            }
            Err(_) => {
                tracing::error!("the new window crashed on start");
                self.orphaned.push(id);
            }
        }
    }

    fn event(&mut self, window: WindowId, event: PlatformEvent) -> Control {
        // Its projects moved or closed: the empty window goes.
        if let Some(at) = self.gone.iter().position(|w| *w == window) {
            self.gone.swap_remove(at);
            return Control::Close;
        }
        let mut seats = self.groups.route(window, &event);
        // A window with no seat (none could be made): known by its own identity.
        if self.groups.at(window).is_none() {
            seats.push(window);
        }
        if self.close_orphaned(&mut seats) {
            return Control::Close;
        }
        // The modules loading again: nothing to give the event to until they're there.
        if self.reloading.is_some() {
            match self.poll_reload() {
                None => return Control::Continue,
                Some(Control::Continue) => {}
                Some(control) => return control,
            }
        }
        let drawn = matches!(event, PlatformEvent::RedrawRequested);
        let _busy = crate::watchdog::busy(event_name(&event));
        let closing = matches!(event, PlatformEvent::CloseRequested);
        let mut control = Control::Continue;
        if closing && self.groups.at(window).is_some_and(|g| g.len() > 1) {
            control = self.close_group(window);
        } else {
            // The last window asked to close: the session as it is, before its tabs go.
            if self.windows.len() == 1 && closing {
                self.record_session(true);
            }
            for id in &seats {
                match self.seat_event(*id, event.clone()) {
                    Control::Continue => {}
                    asked => control = asked,
                }
            }
        }
        self.after_event();
        if drawn && !self.reopening.is_empty() {
            for id in seats {
                self.reopen_after_frame(id);
            }
        }
        if matches!(control, Control::Continue) {
            control = self.follow_closing(window);
        }
        control
    }

    /// The settings still being written behind reach the disk; after an update (in place
    /// already), the app started again (it waits for this process to end, then reopens
    /// this session).
    fn exiting(&mut self) {
        crate::watchdog::exiting();
        storage::settings::flush();
        // Before the app starts again after an update: that one isn't among them.
        if let Some(left) = self.leaving.take().or_else(leaving) {
            stop_leaving(&left);
        }
        if let Some(restart) = self.update.take() {
            tracing::info!(session = %kernel::id::uuid_text(self.sessions.id), "started again");
            crate::updating::restart_as(&restart, self.sessions.id);
        }
    }
}

impl AppWindows {
    /// The projects among `seats` whose app couldn't start again after the modules were
    /// applied closed and taken out of `seats` (the others still hear the event). `true`:
    /// their window is left empty.
    fn close_orphaned(&mut self, seats: &mut Vec<WindowId>) -> bool {
        if self.orphaned.is_empty() {
            return false;
        }
        let (gone, kept) = seats.iter().partition(|s| self.orphaned.contains(s));
        *seats = kept;
        let gone: Vec<WindowId> = gone;
        self.orphaned.retain(|w| !gone.contains(w));
        let mut emptied = false;
        for id in gone {
            emptied |= self.leave_group(id);
        }
        emptied
    }

    /// `event` handled by project `id`'s app. `Close`: its window is left empty.
    fn seat_event(&mut self, id: WindowId, event: PlatformEvent) -> Control {
        let Some(i) = self.index(id) else { return Control::Continue };
        let app = &mut self.windows[i].1;
        let started = std::time::Instant::now();
        match catch_unwind(AssertUnwindSafe(|| app.event(event))) {
            // Its whole window closes: it waits for the others there.
            Ok(Control::Close) if self.done_closing(id) => Control::Continue,
            Ok(Control::Close) => self.window_closed(i, (started, false)),
            // Quitting the app: each window closes its documents (asking about changes); if one
            // cancels, the app stays open.
            Ok(Control::Exit) => self.quit_asked(i),
            Ok(Control::Continue) => Control::Continue,
            Err(_) => self.window_fell(i, started),
        }
    }

    /// What follows every event: what the projects asked of the windows, what they share told
    /// to all, the session, what waits to be opened.
    fn after_event(&mut self) {
        self.follow_asks();
        self.share_everywhere();
        for (_, app) in &mut self.windows {
            app.sync_shared();
        }
        self.hand_app_notifications();
        self.sync_projects();
        let changed = std::mem::take(&mut self.windows_changed);
        self.record_session(changed);
        self.step_reopen();
        self.open_handed();
        self.offer_left_behind();
    }

    /// The first window is on its way: what wakes the whole app wakes it from now on.
    fn first_window(&mut self, window: &Arc<dyn Window>) {
        // Later starts' paths wake the loop.
        crate::instance::set_waker(window.app_waker());
        crate::recent::set_waker(window.app_waker());
        workbench_model::app_wide::set_waker(window.app_waker());
        crate::peers::set_waker(window.app_waker());
        left_behind::set_waker(window.app_waker());
        self.waker = Some(window.app_waker());
        // Diagnostic: `EDITOR_DEBUG_WINDOWS=N` opens N windows at startup (shared memory).
        if let Some(n) =
            std::env::var("EDITOR_DEBUG_WINDOWS").ok().and_then(|n| n.parse::<usize>().ok())
        {
            for _ in 1..n {
                self.shared.pending.borrow_mut().push_back(Default::default());
                window.open_window();
            }
        }
    }

    /// Started again after an update: the windows of the session before it, asked by `id`.
    fn reopen_after_update(&mut self, id: WindowId) {
        // Started again after an update: the windows of the session before it.
        if let Some(asked) = self.reopen_at_start.take() {
            // Not written before the app ended (another instance's file, a crash):
            // the newest one there instead of a blank window.
            let past = crate::sessions::past();
            let session = match past.get(asked) {
                Some(_) => Some(asked),
                None => past.past(self.sessions.id).next().map(|s| s.id),
            };
            tracing::info!(
                asked = %kernel::id::uuid_text(asked),
                found = session == Some(asked),
                "the session before the update reopened"
            );
            if let Some(session) = session {
                self.shared.reopen_ask.set(Some((session, id)));
            }
        }
    }

    /// A window opened while the modules load again: it waits for the new load with the
    /// others, a project moved to it meanwhile staying as it was.
    fn join_reload(&mut self, window: Arc<dyn Window>) {
        let opening = self.shared.take_pending();
        if let crate::app::Opening::Seat(id, place) = opening {
            // Closed meanwhile: a window for nothing.
            if self.groups.of(id).is_none() {
                return self.let_go(window);
            }
            place.put(&*window);
            if let Some(emptied) = self.groups.detach(id, window) {
                self.let_go(emptied);
            }
            if let Some(waiting) = &mut self.reloading {
                waiting.moved(id);
            }
            return;
        }
        let seat = self.groups.open(window);
        if let Some(waiting) = &mut self.reloading {
            waiting.join(seat, opening.into_paths());
        }
    }
}

/// What this app started and what those started (macOS): taken while they still hang
/// together under it. An agent's helper that detached into its own process group would
/// otherwise outlive the app, and the system, counting it as the app's, would show the app
/// as running in the background and then close it itself, asking the user about it.
/// Elsewhere nothing is taken (a browser a file was opened in can be a child there).
fn leaving() -> Option<process::descendants::Descendants> {
    if !cfg!(target_os = "macos") {
        return None;
    }
    Some(process::descendants::Descendants::of(std::process::id()))
}

impl AppWindows {
    /// What was told the whole app since the last event, each handed to one window
    /// (`crate::app_notifications`); with no window, it waits for one.
    fn hand_app_notifications(&mut self) {
        if self.windows.is_empty() {
            return;
        }
        let told = workbench_model::app_wide::take_told();
        if told.is_empty() {
            return;
        }
        use crate::app_notifications::{Candidate, Handing, hand};
        let handing = Handing {
            look: |(_, app): &(WindowId, EditorApp), id| Candidate {
                focus_turn: app.focus_turn(),
                shows: app.shows_notification(id),
            },
            take: |(_, app): &mut (WindowId, EditorApp), told| app.take_app_told(told),
        };
        hand(told, &mut self.windows, handing);
    }
}

/// How long a closed project's helpers have, once asked, to end by themselves.
const PROJECT_GRACE: std::time::Duration = std::time::Duration::from_secs(2);

/// Stops what [`AppWindows::project_leaving`] took, on a thread of its own (the window
/// already gone), saying what in the log.
fn stop_project_leaving(left: process::descendants::Descendants) {
    let spawned = std::thread::Builder::new().name("project-leaving".into()).spawn(move || {
        let started = std::time::Instant::now();
        let forced = left.stop(PROJECT_GRACE);
        tracing::info!(
            programs = left.len(),
            forced,
            took = ?started.elapsed(),
            "a closed project's helpers stopped"
        );
    });
    if let Err(e) = spawned {
        tracing::warn!(error = %e, "can't stop a closed project's helpers");
    }
}

/// How long what the app started has, once asked, to end by itself.
const LEAVING_GRACE: std::time::Duration = std::time::Duration::from_millis(500);

/// Stops what [`leaving`] took (each still the same program), saying what in the log.
fn stop_leaving(left: &process::descendants::Descendants) {
    if left.is_empty() {
        return;
    }
    let started = std::time::Instant::now();
    let forced = left.stop(LEAVING_GRACE);
    tracing::info!(
        programs = left.len(),
        forced,
        took = ?started.elapsed(),
        "the programs the app started stopped as it ends"
    );
}

impl AppWindows {
    /// Quitting the app, asked from the window `i`: each window closes its documents (asking
    /// about changes); if one cancels, the app stays open (an update asked for: not now).
    fn quit_asked(&mut self, i: usize) -> Control {
        // The windows as they are before their documents close.
        self.record_session(true);
        // Each window's project and files, kept for the modules applied again.
        let held: Vec<_> =
            self.windows.iter_mut().map(|(id, app)| (*id, app.reload_session())).collect();
        let cancelled =
            self.windows.iter_mut().find_map(|(id, app)| (!app.prepare_quit()).then_some(*id));
        if let Some(asking) = cancelled {
            // Its question is seen: on its window's screen.
            self.show_seat(asking);
            // Asked for an update: not now (the user kept a window open).
            for (_, app) in &mut self.windows {
                app.take_update();
            }
            Control::Continue
        } else {
            // Only the window that quit: an update asked for in another and cancelled
            // there is never put in place by this Quit.
            self.update = self.windows.get_mut(i).and_then(|(_, app)| app.take_update());
            for (_, app) in &mut self.windows {
                app.take_update();
            }
            // The modules applied: the windows made again here, the app stays.
            if self.update == Some(crate::updating::Restart::Reload) {
                self.update = None;
                self.begin_reload(held);
                return Control::Continue;
            }
            self.sessions.end();
            Control::Exit
        }
    }

    /// Shared changes (theme, language, a view over every window) made in one window reach
    /// all of them, and the app's other instances.
    fn share_everywhere(&mut self) {
        let mut told = None;
        for (_, app) in &mut self.windows {
            told = app.publish_everywhere().or(told);
        }
        match told {
            // Opened or closed here: the app's other instances too.
            Some(wanted) => crate::peers::tell(wanted),
            // Opened or closed in another instance: every window here follows.
            None => {
                if let Some(wanted) = crate::peers::take() {
                    let mut everywhere = self.shared.everywhere.borrow_mut();
                    everywhere.0 += 1;
                    everywhere.1 = wanted;
                }
            }
        }
    }

    /// The session's windows recorded (at most once a second, unless `force`: a window
    /// opened or closed), front first.
    fn record_session(&mut self, force: bool) {
        if !self.sessions.due(force) {
            return;
        }
        let windows = self.session_windows();
        let kept = crate::config::settings().get(&crate::settings::SESSIONS_KEPT);
        self.sessions.record(windows, usize::try_from(kept).unwrap_or(1));
    }

    /// What later starts handed over (the jump list, the app started again, macOS' "Open
    /// With"): files as tabs of a window already open (`instance::window_for`), the last
    /// one's window brought to the front; a project as before (its window to the front, or
    /// a new one).
    fn open_handed(&mut self) {
        if self.windows.is_empty() {
            return;
        }
        for handed in crate::instance::take() {
            self.open_start(handed);
        }
    }

    /// What one later start handed over; its window keeps the project it shows.
    fn open_start(&mut self, handed: Vec<crate::instance::Handed>) {
        if !handed.is_empty() && handed.iter().all(|h| !h.is_dir) {
            return self.open_handed_files(&handed);
        }
        let Some(first) = self.windows.first().map(|(id, _)| *id) else { return };
        let shown = self.groups.of(first).map_or(first, |g| g.shown());
        if let Some((_, app)) = self.windows.iter_mut().find(|(id, _)| *id == shown) {
            app.open_handed(handed);
        }
    }

    /// Each handed file to its window: the one of its project, else the frontmost.
    fn open_handed_files(&mut self, files: &[crate::instance::Handed]) {
        // Each window's project, by its window (cloned: opening a file may note a project).
        let roots: HashMap<WindowId, std::path::PathBuf> =
            self.shared.open_projects.borrow().iter().cloned().collect();
        let candidates: Vec<crate::instance::Candidate<'_, WindowId>> = self
            .windows
            .iter()
            .map(|(id, app)| crate::instance::Candidate {
                window: *id,
                root: roots.get(id).map(|r| r.as_path()),
                focus_turn: app.focus_turn(),
            })
            .collect();
        // Files by their window (each window opens its own at once); the last file's window
        // is the one brought to the front.
        let mut routed: HashMap<WindowId, Vec<std::path::PathBuf>> = HashMap::new();
        let mut last = None;
        for file in files {
            let Some(id) = crate::instance::window_for(&file.real, &candidates) else { continue };
            routed.entry(id).or_default().push(file.path.clone());
            last = Some(id);
        }
        for (id, app) in &mut self.windows {
            if let Some(its) = routed.get(id) {
                app.open_handed_files(its);
            }
        }
        if let Some((_, app)) = self.windows.iter().find(|(w, _)| Some(*w) == last) {
            app.bring_to_front();
        }
    }
}

/// The event's name (for the watchdog: what was blocking the loop, if it hangs).
fn event_name(event: &PlatformEvent) -> &'static str {
    match event {
        PlatformEvent::Resized(_) => "resize",
        PlatformEvent::ScaleFactorChanged(_) => "scale",
        PlatformEvent::RedrawRequested => "redraw",
        PlatformEvent::CloseRequested => "close",
        PlatformEvent::Focused(_) => "focus",
        PlatformEvent::Occluded(_) => "occluded",
        PlatformEvent::Key(_) => "key",
        PlatformEvent::Scroll(_) => "scroll",
        PlatformEvent::Pinch(_) => "pinch",
        PlatformEvent::CursorMoved(_) => "cursor",
        PlatformEvent::CursorLeft => "cursor-left",
        PlatformEvent::ModifiersChanged(_) => "modifiers",
        PlatformEvent::MouseDown { .. } => "mouse-down",
        PlatformEvent::MouseUp { .. } => "mouse-up",
        PlatformEvent::Command(_) => "command",
        PlatformEvent::Ime(_) => "ime",
        PlatformEvent::Access(_) => "access",
        PlatformEvent::SystemAppearanceChanged(_) => "appearance",
        PlatformEvent::Wake => "wake",
        PlatformEvent::MenuOpening => "menu-opening",
        PlatformEvent::ScreenColor(_) => "screen-color",
        PlatformEvent::FilesHovered { .. } => "files-hovered",
        PlatformEvent::FilesHoverCancelled => "files-hover-cancelled",
        PlatformEvent::FilesDropped { .. } => "files-dropped",
    }
}
