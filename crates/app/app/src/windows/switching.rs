//! The projects sharing a window taking turns on its screen: one opened beside another,
//! brought from its own window, moved to one, closed; the whole window closed with every
//! project in it. Who sits where is [`super::groups`]'s; how an app comes on screen and
//! leaves it, `crate::app::EditorApp`'s.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

use kernel::Point;
use kernel::sync::Locked;
use platform_api::{Control, PlatformEvent, Window, WindowId};
use workbench_model::GroupAsk;

use super::AppWindows;
use super::groups::ClosingGroup;
use super::seat::SeatAsk;
use crate::app::{Drawing, EditorApp, Opening, ScreenState, WindowPlace};
use crate::workbench::Workbench;

/// How far from a window's left edge a project let go still joins it (points): its left
/// strip, a little wider.
const JOIN_REACH: f32 = 64.0;

/// Where in a window made by dragging a project out the pointer ends (points from its
/// corner): on its title bar.
const HELD_BY: f32 = 24.0;

/// Asks done in a row after one event at most: each may bring another (a project shown
/// asks its window in front), never without end.
const ASKS_AT_ONCE: usize = 64;

impl AppWindows {
    pub(super) fn index(&self, id: WindowId) -> Option<usize> {
        self.windows.iter().position(|(w, _)| *w == id)
    }

    fn app_mut(&mut self, id: WindowId) -> Option<&mut EditorApp> {
        self.windows.iter_mut().find(|(w, _)| *w == id).map(|(_, app)| app)
    }

    /// The projects open, those already closed with their window (waiting for the others in
    /// it) left out: the last one ends the app.
    pub(super) fn count_windows(&self) {
        let done: usize =
            self.groups.iter().filter_map(|g| g.closing.as_ref()).map(|c| c.done.len()).sum();
        self.shared.windows.set(self.windows.len().saturating_sub(done));
    }

    /// Project `id` on its window's screen, instead of the one there.
    pub(super) fn show_seat(&mut self, id: WindowId) {
        let Some(from) = self.groups.of(id).map(|g| g.shown()) else { return };
        if from == id {
            return;
        }
        let left = self.leave(from);
        self.groups.show(id);
        self.enter(id, left);
    }

    /// Project `id` off its window's screen: its drawing, and whether the window was kept
    /// above the others.
    fn leave(&mut self, id: WindowId) -> (Drawing, bool) {
        let Some(app) = self.app_mut(id) else { return Default::default() };
        let left = catch_unwind(AssertUnwindSafe(|| (app.leave_screen(), app.on_top())));
        left.unwrap_or_else(|_| {
            tracing::error!(?id, "a project crashed leaving the screen");
            Default::default()
        })
    }

    /// Project `id`, whose seat is on screen now, drawn there.
    fn enter(&mut self, id: WindowId, (drawing, on_top): (Drawing, bool)) {
        let Some(heard) = self.groups.of(id).map(|g| g.heard) else { return };
        let state = ScreenState {
            cursor: heard.cursor,
            modifiers: heard.modifiers,
            focused: !heard.unfocused,
            occluded: heard.occluded,
            on_top,
        };
        // real time: a measurement, for the log.
        let started = Instant::now();
        let window = self.groups.of(id).map(|g| Arc::clone(&g.window));
        let Some(app) = self.app_mut(id) else { return };
        if catch_unwind(AssertUnwindSafe(|| app.enter_screen(drawing, state))).is_err()
            && let Some(i) = self.index(id)
        {
            tracing::error!(?id, "a project crashed coming on screen");
            // Its window left empty: nothing would close it any more.
            if matches!(self.window_fell(i, started), Control::Close)
                && let Some(window) = window
            {
                self.let_go(window);
            }
        }
        tracing::debug!(elapsed = ?started.elapsed(), "another project shown in its window");
    }

    /// Project `id` out of its group as its app goes: the next one shown if it was on screen.
    /// `true`: its system window is left empty (or it had none), to be closed.
    pub(super) fn leave_group(&mut self, id: WindowId) -> bool {
        let next = self.groups.of(id).filter(|g| g.shown() == id).and_then(|g| g.neighbour(id));
        if let Some(next) = next {
            self.show_seat(next);
        }
        self.groups.of(id).is_none() || self.groups.remove(id).is_some()
    }

    /// The system window `window` closed at its next event (one is asked for).
    pub(super) fn let_go(&mut self, window: Arc<dyn Window>) {
        self.gone.push(window.id());
        let wake = window.waker();
        wake();
    }

    /// What the projects asked of the windows since the last event.
    pub(super) fn follow_asks(&mut self) {
        for _ in 0..ASKS_AT_ONCE {
            let asks = std::mem::take(&mut *self.groups.common.asks.locked());
            let more = std::mem::take(&mut *self.shared.seat_asks.locked());
            if asks.is_empty() && more.is_empty() {
                return;
            }
            // What a project asked first; then what it brings in front.
            for ask in more.into_iter().chain(asks) {
                self.follow_ask(ask);
            }
        }
    }

    fn follow_ask(&mut self, ask: SeatAsk) {
        match ask {
            SeatAsk::Show(id) => {
                self.show_seat(id);
                if let Some(group) = self.groups.of(id) {
                    group.window.focus_window(group.window.id());
                }
            }
            SeatAsk::CloseWindow(id) => {
                let Some(window) = self.groups.of(id).map(|g| Arc::clone(&g.window)) else {
                    return;
                };
                if matches!(self.close_group(window.id()), Control::Close) {
                    self.let_go(window);
                }
            }
            // Its folder is picked by the app that asked (`EditorApp::window_result`).
            SeatAsk::Group(_, GroupAsk::Pick) => {}
            SeatAsk::Group(by, GroupAsk::Open(path)) => self.open_beside(by, &path),
            SeatAsk::Group(_, GroupAsk::Host { window, beside }) => {
                self.host(WindowId(window), WindowId(beside));
            }
            SeatAsk::Group(by, GroupAsk::Detach { window, at }) => {
                let at = at.map(|(x, y)| (by, Point::new(x as f32, y as f32)));
                self.detach(WindowId(window), at);
            }
            SeatAsk::Group(_, GroupAsk::Place { window, place }) => {
                self.groups.place(WindowId(window), place);
                self.windows_changed = true;
            }
            SeatAsk::Group(_, GroupAsk::Close { window }) => self.close_seat(WindowId(window)),
        }
    }

    /// Whether projects can sit beside `id`'s: it has a project, or nothing (its place is then
    /// theirs). Files open alone have no square to come back by, so they share no window.
    fn takes_projects(&self, id: WindowId) -> bool {
        self.windows
            .iter()
            .any(|(w, app)| *w == id && (app.project_root().is_some() || app.is_blank()))
    }

    /// The project at `path` opened in the window of `by`: in `by` itself while it's blank,
    /// brought from its own window if it's open already, else in an app of its own. In a
    /// window of its own when `by` holds files alone.
    fn open_beside(&mut self, by: WindowId, path: &Path) {
        // As the open projects keep theirs: one picked through a link is the same project.
        let real = self.ports.disk.canonical(path).map(kernel::paths::simplified);
        let real = real.unwrap_or_else(|_| path.to_path_buf());
        let open = self.shared.open_projects.borrow().iter().find(|(_, p)| *p == real).cloned();
        if let Some((id, _)) = open {
            self.host(id, by);
            return self.follow_ask(SeatAsk::Show(id));
        }
        let paths = vec![path.to_path_buf()];
        if !self.takes_projects(by) {
            if let Some(app) = self.app_mut(by) {
                app.open_window_with(paths);
            }
            return;
        }
        if let Some(app) = self.app_mut(by).filter(|app| app.is_blank()) {
            app.open_initial_paths(&paths);
            return;
        }
        if let Some(id) = self.add_beside(by, &paths) {
            self.show_seat(id);
        }
    }

    /// An app of its own for `paths` in the window of `by`, off screen.
    pub(super) fn add_beside(&mut self, by: WindowId, paths: &[PathBuf]) -> Option<WindowId> {
        let workbench = Workbench::new(Arc::clone(&self.support), self.ports.clone());
        let mut app = match EditorApp::new(workbench, Rc::clone(&self.shared)) {
            Ok(app) => app,
            Err(e) => {
                tracing::error!(error = %e, "a project couldn't start beside another");
                return None;
            }
        };
        let seat = self.groups.add(by)?;
        let id = seat.id();
        app.start_away();
        let opened = catch_unwind(AssertUnwindSafe(|| {
            app.window_opened(seat);
            app.open_initial_paths(paths);
        }));
        if opened.is_err() {
            tracing::error!("a project crashed starting beside another");
            self.groups.remove(id);
            return None;
        }
        self.windows.push((id, app));
        self.count_windows();
        self.windows_changed = true;
        tracing::info!(windows = self.windows.len(), "a project opened beside another");
        Some(id)
    }

    /// Project `id` brought, as it is, to the window of `beside`, on its screen (in the place
    /// of `beside` while that's blank).
    fn host(&mut self, id: WindowId, beside: WindowId) {
        if !self.takes_projects(beside) {
            return;
        }
        let (Some(from), Some(to)) = (self.groups.of(id), self.groups.of(beside)) else { return };
        if from.window.id() == to.window.id() || from.closing.is_some() || to.closing.is_some() {
            return;
        }
        match from.neighbour(id) {
            Some(next) if from.shown() == id => self.show_seat(next),
            Some(_) => {}
            // Alone: what draws in its window goes with that window.
            None => drop(self.leave(id)),
        }
        let emptied = self.groups.host(id, beside);
        if let Some(app) = self.app_mut(id) {
            app.window_changed();
        }
        if let Some(window) = emptied {
            self.let_go(window);
        }
        self.windows_changed = true;
        self.follow_ask(SeatAsk::Show(id));
        if let Some(blank) = self.index(beside).filter(|i| self.windows[*i].1.is_blank()) {
            // Never the window's last: the project just came beside it.
            let _ = self.window_closed(blank, (kernel::time::now(), false));
        }
    }

    /// Project `id` moved, as it is, out of its group: to the window it was let go over
    /// (`at`, in the window of the project beside it: over that one's left strip), else to a
    /// window of its own, opened there. Alone in its window it stays.
    pub(super) fn detach(&mut self, id: WindowId, at: Option<(WindowId, Point)>) {
        let on_screen = at.and_then(|(by, at)| {
            let corner = self.groups.of(by)?.window.screen_position()?;
            Some(Point::new(corner.x + at.x, corner.y + at.y))
        });
        if let Some(beside) = on_screen.and_then(|p| self.joined_at(id, p)) {
            return self.host(id, beside);
        }
        let Some(group) = self.groups.of(id).filter(|g| g.len() > 1 && g.closing.is_none()) else {
            return;
        };
        let held = HELD_BY * group.window.scale_factor() as f32;
        let place = WindowPlace {
            size: group.window.inner_size(),
            at: on_screen.map(|p| Point::new(p.x - held, p.y - held)),
        };
        let window = Arc::clone(&group.window);
        self.shared.pending.borrow_mut().push_back(Opening::Seat(id, place));
        window.open_window();
    }

    /// The project on screen in another window than `id`'s whose left strip is seen at `p`
    /// (on the screen, physical pixels): under `id`'s own window, or another's, it isn't.
    fn joined_at(&self, id: WindowId, p: Point) -> Option<WindowId> {
        let own = self.groups.of(id)?.window.id();
        let turn = |seat: WindowId| {
            self.windows.iter().find(|(w, _)| *w == seat).map_or(0, |(_, app)| app.focus_turn())
        };
        // Where `p` is from the left edge of each window it's over; the front one's counts
        // (the one dragged from is in front of all).
        let (group, from_left) = self
            .groups
            .iter()
            .filter(|g| !g.heard.occluded)
            .filter_map(|g| {
                let (corner, size) = (g.window.screen_position()?, g.window.inner_size());
                let (x, y) = (p.x - corner.x, p.y - corner.y);
                let over =
                    (0.0..size.width as f32).contains(&x) && (0.0..size.height as f32).contains(&y);
                over.then_some((g, x))
            })
            .max_by_key(|(g, _)| (g.window.id() == own, turn(g.shown())))?;
        let reach = JOIN_REACH * group.window.scale_factor() as f32;
        let joins = group.window.id() != own && from_left < reach;
        Some(group.shown()).filter(|seat| joins && self.takes_projects(*seat))
    }

    /// The system window just opened for project `id`: it goes there, as it is.
    pub(super) fn seat_opened(
        &mut self,
        window: Arc<dyn Window>,
        (id, place): (WindowId, WindowPlace),
    ) {
        // Closed meanwhile: a window for nothing.
        if self.index(id).is_none() {
            return self.let_go(window);
        }
        place.put(&*window);
        let Some(group) = self.groups.of(id) else { return };
        let was_shown = group.shown() == id;
        match group.neighbour(id) {
            Some(next) if was_shown => self.show_seat(next),
            Some(_) => {}
            None => drop(self.leave(id)),
        }
        if let Some(emptied) = self.groups.detach(id, window) {
            self.let_go(emptied);
        }
        if let Some(app) = self.app_mut(id) {
            app.window_changed();
        }
        self.enter(id, Default::default());
        self.windows_changed = true;
    }

    /// Project `id` closed as its window's close button would, shown first if it has
    /// something to ask.
    fn close_seat(&mut self, id: WindowId) {
        let Some(window) = self.groups.of(id).map(|g| Arc::clone(&g.window)) else { return };
        let last = self.shared.windows.get() <= 1;
        if self.app_mut(id).is_some_and(|app| app.asks_before_closing(last)) {
            self.show_seat(id);
        }
        if matches!(self.seat_event(id, PlatformEvent::CloseRequested), Control::Close) {
            self.let_go(window);
        }
        self.show_waiting(id);
    }

    /// Project `id` on screen if its closing waits on something (an answer, its programs
    /// ending): never unseen.
    fn show_waiting(&mut self, id: WindowId) {
        if self.app_mut(id).is_some_and(|app| app.closing_waits()) {
            self.show_seat(id);
        }
    }

    /// The system window `window` closing with every project in it: each closes its files in
    /// turn, those with something to ask first (shown as they ask); one that says no keeps
    /// them all. `Close`: all are closed.
    pub(super) fn close_group(&mut self, window: WindowId) -> Control {
        let last = self.groups.len() <= 1;
        let Some(group) = self.groups.at_mut(window) else { return Control::Continue };
        // Asked again while one of them is still asked about.
        if group.closing.is_some() {
            return Control::Continue;
        }
        group.closing = Some(ClosingGroup::default());
        if last {
            self.record_session(true);
        }
        self.follow_closing(window)
    }

    /// The closing of the system window `window` taken further, if one is under way: the
    /// next project asked, all let go once each is done, or all kept as one said no.
    pub(super) fn follow_closing(&mut self, window: WindowId) -> Control {
        loop {
            let Some(group) = self.groups.at(window) else { return Control::Continue };
            let Some(closing) = &group.closing else { return Control::Continue };
            let left: Vec<WindowId> = group.seats().filter(|s| !closing.done.contains(s)).collect();
            if let Some(asked) = closing.asked.filter(|a| left.contains(a)) {
                let waits = self.app_mut(asked).is_some_and(|app| app.closing_waits());
                if !waits {
                    self.keep_group(window);
                }
                return Control::Continue;
            }
            // The app's last project asks about the whole app's work too.
            let last = self.shared.windows.get() <= 1;
            let asks = |id: &WindowId| {
                self.windows.iter().any(|(w, app)| w == id && app.asks_before_closing(last))
            };
            let Some(next) = left.iter().find(|id| asks(id)).or(left.first()).copied() else {
                return self.end_group(window);
            };
            if asks(&next) {
                self.show_seat(next);
            }
            if let Some(closing) = self.groups.at_mut(window).and_then(|g| g.closing.as_mut()) {
                closing.asked = Some(next);
            }
            match self.seat_event(next, PlatformEvent::CloseRequested) {
                Control::Continue => self.show_waiting(next),
                // The app ends, or its last project fell as it closed: the window goes.
                ended => return ended,
            }
        }
    }

    /// Project `id` closed its files while its whole window closes: kept till the others
    /// have too. `false`: it closes alone.
    pub(super) fn done_closing(&mut self, id: WindowId) -> bool {
        let Some(closing) = self.groups.of_mut(id).and_then(|g| g.closing.as_mut()) else {
            return false;
        };
        if !closing.done.contains(&id) {
            closing.done.push(id);
        }
        closing.asked = None;
        self.count_windows();
        true
    }

    /// One project of the window said no: those already closed are back as they were.
    fn keep_group(&mut self, window: WindowId) {
        let Some(closing) = self.groups.at_mut(window).and_then(|g| g.closing.take()) else {
            return;
        };
        for id in closing.done {
            if let Some(app) = self.app_mut(id) {
                app.take_back_closing();
            }
        }
        self.count_windows();
    }

    /// Every project of the window is done: they go, the one on screen last.
    fn end_group(&mut self, window: WindowId) -> Control {
        let Some(group) = self.groups.at_mut(window) else { return Control::Continue };
        group.closing = None;
        let shown = group.shown();
        let mut seats: Vec<WindowId> = group.seats().collect();
        seats.sort_by_key(|s| *s == shown);
        let mut control = Control::Continue;
        for id in seats {
            if let Some(i) = self.index(id) {
                control = self.window_closed(i, (kernel::time::now(), false));
            }
        }
        control
    }
}

#[cfg(test)]
#[path = "../../tests/unit/windows/switching.rs"]
mod tests;
