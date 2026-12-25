//! A past session's windows reopened one after the other (plan 78).

use std::sync::Arc;

use platform_api::WindowId;

use super::AppWindows;

/// The pause between a reopened window's first frame and the next one.
const REOPEN_PAUSE: std::time::Duration = std::time::Duration::from_millis(300);

/// The shared windows of the session reopening: a project already back in each, the others
/// opened beside it.
#[derive(Debug, Default)]
pub(super) struct Regrouping {
    placed: Vec<(u32, WindowId)>,
    /// The group of the window on its way.
    opening: Option<u32>,
}

impl Regrouping {
    /// The window on its way is `id`.
    pub(super) fn opened(&mut self, id: WindowId) {
        if let Some(group) = self.opening.take() {
            self.placed.push((group, id));
        }
    }

    /// Project `id` of `group` already back, for the tests.
    #[cfg(test)]
    pub(super) fn back(group: u32, id: WindowId) -> Self {
        Self { placed: vec![(group, id)], opening: None }
    }

    /// A project of `group` already back.
    fn of(&self, group: Option<u32>) -> Option<WindowId> {
        self.placed.iter().find(|(g, _)| Some(*g) == group).map(|(_, id)| *id)
    }
}

impl AppWindows {
    /// What each window holds, for the session: the projects sharing one after the other,
    /// by their places, with its number.
    pub(super) fn session_windows(&self) -> Vec<workspace::sessions::SessionWindow> {
        let mut said: Vec<WindowId> = Vec::new();
        let mut all = Vec::with_capacity(self.windows.len());
        for (id, app) in &self.windows {
            let Some(group) = self.groups.of(*id).filter(|g| g.len() > 1) else {
                all.push(app.session_window());
                continue;
            };
            if said.contains(&group.window.id()) {
                continue;
            }
            let number = said.len() as u32;
            said.push(group.window.id());
            for seat in group.seats() {
                let Some((_, app)) = self.windows.iter().find(|(w, _)| *w == seat) else {
                    continue;
                };
                let mut held = app.session_window();
                held.group = Some(number);
                held.shown = group.shown() == seat;
                all.push(held);
            }
        }
        all
    }

    /// A past session's project opened beside those of its shared window already back.
    /// `None`: it has none (or projects don't share windows now).
    pub(super) fn regroup(
        &mut self,
        window: &workspace::sessions::SessionWindow,
        paths: &[std::path::PathBuf],
    ) -> Option<WindowId> {
        self.support.project_groups()?;
        let beside = self.reopen_groups.of(window.group)?;
        let id = self.add_beside(beside, paths)?;
        if window.shown {
            self.show_seat(id);
        }
        Some(id)
    }

    /// A past session's reopening (plan 78): started when asked, stopped when asked, one
    /// window at a time (the asking window first, if it's blank), the progress on the
    /// asking window's status bar, the loop woken when the next step is due.
    pub(super) fn step_reopen(&mut self) {
        self.ask_reopen();
        if self.shared.reopen_stop.take() {
            self.reopen_found = None;
            self.finish_reopen();
            return;
        }
        self.take_reopen_found();
        // Taken while it steps: opening a project here is the windows' own work.
        let Some((mut reopen, asked)) = self.reopen.take() else { return };
        let now = kernel::time::now();
        if let Some(id) = reopen.waiting_for()
            && self.windows.iter().any(|(w, app)| w.0 == id && app.first_frame_drawn())
        {
            reopen.drawn(id, now);
        }
        while let Some(window) = reopen.next(now) {
            let paths = reopen_paths(&window, &self.shared.open_projects.borrow());
            let Some(paths) = paths else {
                reopen.skipped(now);
                continue;
            };
            if let Some(id) = self.regroup(&window, &paths) {
                reopen.appeared(id.0, now);
                reopen.drawn(id.0, now);
                break;
            }
            self.reopen_groups.opening = window.group;
            // The asking window, still blank, takes the first one.
            match self.windows.iter_mut().find(|(w, _)| *w == asked) {
                Some((id, app)) if app.is_blank() => {
                    app.open_initial_paths(&paths);
                    reopen.appeared(id.0, now);
                    reopen.drawn(id.0, now);
                    let id = *id;
                    self.reopen_groups.opened(id);
                }
                _ => match self.windows.first_mut() {
                    Some((_, app)) => app.open_window_with(paths),
                    None => reopen.skipped(now),
                },
            }
            break;
        }
        let (done, progress, deadline) =
            (reopen.is_done(now), reopen.progress(), reopen.deadline());
        self.reopen = Some((reopen, asked));
        if done {
            self.finish_reopen();
            return;
        }
        // Shown when it changes (not on every event: a frame asks for none).
        if self.reopen_shown != Some(progress)
            && let Some((_, app)) = self.windows.iter_mut().find(|(w, _)| *w == asked)
        {
            app.show_reopen_progress(Some(progress));
            self.reopen_shown = Some(progress);
        }
        // Woken when the next step is due (a wait already ending sooner is kept).
        if let (Some(due), Some(waker)) = (deadline, &self.waker)
            && self.reopen_wake.as_ref().is_none_or(|w| w.due() > due || w.due() <= now)
        {
            let waker = Arc::clone(waker);
            self.reopen_wake = kernel::work::Later::run(
                "session-reopen",
                due.saturating_duration_since(now),
                move || waker(),
            );
        }
    }

    /// A reopening asked: another one under way ends here, and what of the session still
    /// exists is looked at on a worker (a click reads no disk).
    fn ask_reopen(&mut self) {
        let Some((session, asked)) = self.shared.reopen_ask.take() else { return };
        self.finish_reopen();
        self.shared.reopen_stop.set(false);
        let past = crate::sessions::past();
        let Some(session) = past.get(session) else { return };
        let windows = session.windows.clone();
        let (send, receive) = std::sync::mpsc::channel();
        let waker = self.waker.clone();
        kernel::work::run(crate::sessions::THREAD, move || {
            let _ = send.send(existing(windows));
            if let Some(waker) = waker {
                waker();
            }
        });
        self.reopen_found = Some((receive, asked));
    }

    /// The session's windows that still exist, come from the worker: the reopening starts,
    /// as many at once as the setting says.
    fn take_reopen_found(&mut self) {
        if let Some((receive, asked)) = &self.reopen_found
            && let Ok(windows) = receive.try_recv()
        {
            let asked = *asked;
            self.reopen_found = None;
            let limit = crate::config::settings().get(&crate::settings::SESSIONS_REOPEN);
            let limit = usize::try_from(limit).unwrap_or(0);
            let reopen = workspace::sessions::Reopen::new(
                windows,
                (limit, REOPEN_PAUSE, kernel::time::now()),
            );
            self.reopen = Some((reopen, asked));
            self.reopen_shown = None;
        }
    }

    /// The reopening ended or stopped: what's open stays; its progress goes.
    fn finish_reopen(&mut self) {
        self.reopen_wake = None;
        self.reopen_shown = None;
        self.reopen_groups = Regrouping::default();
        let Some((_, asked)) = self.reopen.take() else { return };
        if let Some((_, app)) = self.windows.iter_mut().find(|(w, _)| *w == asked) {
            app.show_reopen_progress(None);
        }
    }
}

/// A past session's windows that still have something to open (on a worker: it reads the
/// disk): a project whose folder exists, the files alone that still exist.
fn existing(
    windows: Vec<workspace::sessions::SessionWindow>,
) -> Vec<workspace::sessions::SessionWindow> {
    windows
        .into_iter()
        .filter_map(|mut window| match &window.project {
            Some(project) => project.is_dir().then_some(window),
            None => {
                window.files.retain(|f| f.is_file());
                (!window.files.is_empty()).then_some(window)
            }
        })
        .collect()
}

/// What a past session's window opens with (what still exists, [`existing`]): its project
/// (its own session brings back its tabs), or its files alone. `None`: nothing to open (the
/// project is already open, no files).
fn reopen_paths(
    window: &workspace::sessions::SessionWindow,
    open: &[(WindowId, std::path::PathBuf)],
) -> Option<Vec<std::path::PathBuf>> {
    match &window.project {
        Some(project) => (!open.iter().any(|(_, p)| p == project)).then(|| vec![project.clone()]),
        None => (!window.files.is_empty()).then(|| window.files.clone()),
    }
}

#[cfg(test)]
#[path = "../../tests/unit/windows/reopening.rs"]
mod tests;
