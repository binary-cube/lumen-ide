//! How a window goes: closed (its going timed, what its project's programs detached
//! stopped), or fallen by a panic in its event and made again in place, with its project
//! and its files, saying so. One that falls again within [`FALLS_AGAIN`] is closed as
//! before: a fault that comes back at once would otherwise loop.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::time::{Duration, Instant};

use platform_api::{Control, WindowId};
use workbench_model::{Notification, NotificationAction};

use super::{AppWindows, leaving, stop_project_leaving};

/// How soon a window made again after a fall may fall once more before it's closed.
const FALLS_AGAIN: Duration = Duration::from_secs(60);

impl AppWindows {
    /// Window `i` fell (a panic in its event, `started` when it began): made again in place
    /// with what it held (its project, else its files), its old app and what it ran let go,
    /// the user told; closed when it can't be (no system window, what it held unreadable,
    /// fallen again within [`FALLS_AGAIN`]).
    pub(super) fn window_fell(&mut self, i: usize, started: Instant) -> Control {
        let id = self.windows[i].0;
        let now = kernel::time::now();
        self.fallen.retain(|(_, at)| now.duration_since(*at) < FALLS_AGAIN);
        let again = fell_lately(&self.fallen, (id, now));
        let app = &mut self.windows[i].1;
        let held = catch_unwind(AssertUnwindSafe(|| app.session_window())).ok();
        let (Some(held), Some(window), false) = (held, app.system_window(), again) else {
            tracing::error!(?id, again, "the window crashed; closing it, the others stay open");
            return self.window_closed(i, (started, true));
        };
        tracing::error!(?id, "the window crashed; made again with its project");
        self.fallen.push((id, now));
        let drawing = app.hand_drawing();
        // Its project's programs as a closed window's (its terminals end with its app).
        let left = self.project_leaving(i);
        let (_, old) = self.windows.remove(i);
        if catch_unwind(AssertUnwindSafe(move || drop(old))).is_err() {
            tracing::error!("a fallen window's app crashed as it went");
        }
        if let Some(left) = left {
            stop_project_leaving(left);
        }
        let reopen = super::reloading::reopened(&held);
        if self.make_again((id, window, reopen, drawing)) {
            workbench_model::app_wide::post(made_again());
        }
        self.count_windows();
        self.windows_changed = true;
        Control::Continue
    }

    /// The window `i` closing while others stay: what its project's programs started (an
    /// agent's helper detached into its own group would outlive it), taken while it still
    /// hangs together under them (macOS, as [`super::leaving`]). Nothing when the same project is
    /// open in another window, nor for a window with no project; a project open inside its
    /// folder keeps what ran there; the programs themselves end with the window as before.
    pub(super) fn project_leaving(&self, i: usize) -> Option<process::descendants::Descendants> {
        if !cfg!(target_os = "macos") {
            return None;
        }
        let root = self.windows.get(i)?.1.project_root()?;
        let others: Vec<std::path::PathBuf> = self
            .windows
            .iter()
            .enumerate()
            .filter(|(j, _)| *j != i)
            .filter_map(|(_, (_, app))| app.project_root())
            .collect();
        if others.contains(&root) {
            return None;
        }
        let programs = left_behind::project_programs(&root, &others);
        let left = process::descendants::Descendants::under(&programs);
        (!left.is_empty()).then_some(left)
    }

    /// The window `i` closed (`crashed`: by a panic; `started`: when its event began): its
    /// going timed (its parts are what a slow close comes from), what its programs detached
    /// stopped on a thread of its own, and the last one ending the session as it should
    /// (unless it crashed: the session stays marked as ended badly).
    pub(super) fn window_closed(
        &mut self,
        i: usize,
        (started, crashed): (std::time::Instant, bool),
    ) -> Control {
        // A window's going is timed: its parts are what a slow close comes from.
        let asked = kernel::time::since(started);
        let gone = kernel::time::now();
        let project_leaving = if self.windows.len() == 1 {
            self.leaving = leaving();
            None
        } else {
            self.project_leaving(i)
        };
        let id = self.windows[i].0;
        let emptied = self.leave_group(id);
        self.windows.retain(|(w, _)| *w != id);
        // Its window gone (its terminals closed): what its programs detached is
        // stopped, on a thread of its own.
        if let Some(left) = project_leaving {
            stop_project_leaving(left);
        }
        if asked + kernel::time::since(gone) >= std::time::Duration::from_millis(100) {
            tracing::info!(?asked, dropped = ?kernel::time::since(gone), "a window's close was slow");
        }
        self.count_windows();
        self.windows_changed = true;
        // The last window closed: the app quits as it should (unless it crashed: the
        // session stays marked as ended badly).
        if self.windows.is_empty() && !crashed {
            self.sessions.end();
        }
        // Others stay in its window: it goes on with the next one.
        if emptied { Control::Close } else { Control::Continue }
    }
}

/// Window `id` fell less than [`FALLS_AGAIN`] before `now` (`fallen`: the falls kept).
fn fell_lately(fallen: &[(WindowId, Instant)], (id, now): (WindowId, Instant)) -> bool {
    fallen.iter().any(|(w, at)| *w == id && now.duration_since(*at) < FALLS_AGAIN)
}

/// What the user is told in a window made again after a fall: what happened, where it's
/// written, the log's folder a click away.
fn made_again() -> Notification {
    let mut told = Notification::warning(i18n::t("window.fell"));
    told.detail = Some(i18n::t("window.fell_detail"));
    told.actions = vec![NotificationAction {
        label: i18n::t("command.help_reveal_log_folder"),
        command: crate::commands::LOG_REVEAL_FOLDER,
    }];
    told
}

#[cfg(test)]
#[path = "../../tests/unit/windows/closing.rs"]
mod tests;
