//! The modules applied again in this process, as the windows see it: once every window has
//! closed as Quit closes it, their apps go (with their projects and what ran in them), the
//! new load is made on a worker ([`crate::reload`]), and each system window gets an app
//! made from it, reopening the project it had with its tabs. While the load is on its way
//! the windows take no input: there's nothing in them to give it to.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

use platform_api::{Control, Window, WindowId};

use super::AppWindows;
use crate::app::EditorApp;
use crate::reload::{Polled, Reloading};
use crate::workbench::Workbench;

/// A window waiting for the new load: its id, its system window, what it reopens (its
/// project, else its files), what drew into it (kept for the next app).
pub(super) type Kept = (WindowId, Arc<dyn Window>, Vec<PathBuf>, crate::app::Drawing);

/// A load on its way, and the windows waiting for it.
pub(super) struct Waiting {
    load: Reloading,
    windows: Vec<Kept>,
}

impl Waiting {
    /// A window opened meanwhile (asked for before): it waits with the others, `paths`
    /// opened in it once it has its app.
    pub(super) fn join(&mut self, window: Arc<dyn Window>, paths: Vec<PathBuf>) {
        self.windows.push((window.id(), window, paths, crate::app::Drawing::default()));
    }

    /// Project `id` moved to another window meanwhile: what drew it was the old one's.
    pub(super) fn moved(&mut self, id: WindowId) {
        if let Some((.., drawing)) = self.windows.iter_mut().find(|(w, ..)| *w == id) {
            *drawing = crate::app::Drawing::default();
        }
    }
}

/// What the programs of the projects at `roots` started (macOS, as `super::leaving`): none
/// elsewhere, nor without a project.
pub(super) fn projects_leaving(roots: &[PathBuf]) -> Option<process::descendants::Descendants> {
    if !cfg!(target_os = "macos") || roots.is_empty() {
        return None;
    }
    let programs: Vec<(u32, u64)> =
        roots.iter().flat_map(|root| left_behind::project_programs(root, roots)).collect();
    Some(process::descendants::Descendants::under(&programs))
}

/// What a window reopens once it's made again: its project (its tabs with it), else the
/// files it had open.
pub(super) fn reopened(held: &workspace::sessions::SessionWindow) -> Vec<PathBuf> {
    match &held.project {
        Some(project) => vec![project.clone()],
        None => held.files.clone(),
    }
}

impl AppWindows {
    /// The windows closed as Quit closes them (`held`: what each had before, its project
    /// or its files): their apps let go, what their programs started stopped (as Quit
    /// stops it), this load's modules stopped, the new load started.
    pub(super) fn begin_reload(
        &mut self,
        held: Vec<(WindowId, workspace::sessions::SessionWindow)>,
    ) {
        let had = |id: WindowId| held.iter().find(|(w, _)| *w == id).map(|(_, h)| reopened(h));
        let windows: Vec<Kept> = self
            .windows
            .iter_mut()
            .filter_map(|(id, app)| {
                let window = app.system_window()?;
                Some((*id, window, had(*id).unwrap_or_default(), app.hand_drawing()))
            })
            .collect();
        tracing::info!(windows = windows.len(), "the modules applied: loading them again");
        // What the projects' programs started (terminals, servers, agents and what they
        // detached), taken while the tree still hangs together: the app's own (the web
        // engine's host) stays for the next load, as the app does.
        let roots: Vec<PathBuf> = held.iter().filter_map(|(_, h)| h.project.clone()).collect();
        let left = projects_leaving(&roots);
        // The apps (their projects, their renderers) go before the modules they used stop.
        self.windows.clear();
        if let Some(left) = left.filter(|l| !l.is_empty()) {
            super::stop_project_leaving(left);
        }
        // The app's own waker: whatever window gets it, the load is looked at.
        let wake = self.waker.clone().or_else(|| windows.first().map(|(_, w, ..)| w.waker()));
        self.reloading = Some(Waiting { load: Reloading::start(&self.support, wake), windows });
    }

    /// While a load is on its way, the event goes nowhere (`None`); once it's there, the
    /// windows made from it and the event goes on (`Some(Continue)`); a load that failed
    /// ends the app as Quit does (`Some(Exit)`).
    pub(super) fn poll_reload(&mut self) -> Option<Control> {
        let waiting = self.reloading.as_ref()?;
        match waiting.load.poll() {
            Polled::Waiting => None,
            Polled::Failed => {
                tracing::error!("the modules couldn't load again: the app ends");
                self.reloading = None;
                self.sessions.end();
                Some(Control::Exit)
            }
            Polled::Done(load) => {
                let Some(waiting) = self.reloading.take() else {
                    return Some(Control::Continue);
                };
                self.take_load(*load, waiting.windows);
                Some(Control::Continue)
            }
        }
    }

    /// The new load in use: what the process takes from it, then every window's app made
    /// from it, each reopening its project.
    fn take_load(
        &mut self,
        (support, themes): (crate::modules::LanguageSupport, crate::themes::Themes),
        windows: Vec<Kept>,
    ) {
        let support = Arc::new(support);
        crate::reload::settle(&support);
        self.shared.take_load(themes, Arc::clone(&support.syntax));
        support.manager.start();
        self.support = Arc::clone(&support);
        for kept in windows {
            self.make_again(kept);
        }
        self.count_windows();
        self.windows_changed = true;
        tracing::info!(windows = self.windows.len(), "the windows made again");
        self.part_groups();
    }

    /// Nothing shows the projects sharing a window any more (its module turned off): each
    /// goes to a window of its own.
    pub(super) fn part_groups(&mut self) {
        if self.support.project_groups().is_some() {
            return;
        }
        let hidden: Vec<WindowId> =
            self.groups.iter().flat_map(|g| g.seats().filter(|s| *s != g.shown())).collect();
        for id in hidden {
            self.detach(id, None);
        }
    }

    /// A system window given an app made from the load in use (its drawing handed over),
    /// reopening `reopen` after its first frame. `false`: it couldn't start (closed at its
    /// next event).
    pub(super) fn make_again(&mut self, (id, window, reopen, drawing): Kept) -> bool {
        let workbench = Workbench::new(Arc::clone(&self.support), self.ports.clone());
        let mut app = match EditorApp::new(workbench, Rc::clone(&self.shared)) {
            Ok(app) => app,
            Err(e) => {
                tracing::error!(error = %e, "a window couldn't start again");
                self.orphaned.push(id);
                window.waker()();
                return false;
            }
        };
        // Beside the one its window shows: its drawing comes as it's shown.
        let away = !self.groups.is_shown(id);
        if away {
            app.start_away();
        }
        app.take_drawing(drawing);
        // The menu bar has the load's commands.
        window.set_menus(crate::commands::menus());
        let redraw = Arc::clone(&window);
        if catch_unwind(AssertUnwindSafe(|| app.window_opened(window))).is_err() {
            tracing::error!("a window crashed starting again");
            self.orphaned.push(id);
            redraw.waker()();
            return false;
        }
        self.windows.push((id, app));
        // What it had reopened once the window has shown itself made again (never the
        // old picture kept while a project opens).
        if !reopen.is_empty() {
            self.reopening.push((id, reopen));
        }
        // One off screen draws none.
        if away {
            self.reopen_after_frame(id);
        }
        redraw.request_redraw();
        true
    }

    /// Window `id` drew its first frame made again: what it had reopened (its project with
    /// its tabs, else its files).
    pub(super) fn reopen_after_frame(&mut self, id: WindowId) {
        let Some(at) = self.reopening.iter().position(|(w, _)| *w == id) else { return };
        let (_, paths) = self.reopening.swap_remove(at);
        let Some((_, app)) = self.windows.iter_mut().find(|(w, _)| *w == id) else { return };
        let opened = catch_unwind(AssertUnwindSafe(|| app.open_initial_paths(&paths)));
        if opened.is_err() {
            tracing::error!("a window crashed reopening its project");
        }
        self.windows_changed = true;
    }
}

#[cfg(test)]
#[path = "../../tests/unit/windows/reloading.rs"]
mod tests;
