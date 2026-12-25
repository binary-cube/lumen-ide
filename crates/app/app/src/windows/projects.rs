//! The windows' projects as the app and its modules see them: which are open, their names
//! and numbers, what an earlier run left of them.

use platform_api::WindowId;

use super::AppWindows;
use crate::app::EditorApp;

impl AppWindows {
    /// Each window's project noted (a recent one already open is brought to the front);
    /// the app icon's menu follows the recent projects.
    pub(super) fn sync_projects(&mut self) {
        let open: Vec<(WindowId, std::path::PathBuf)> =
            self.windows.iter().filter_map(|(id, app)| Some((*id, app.project_root()?))).collect();
        if *self.shared.open_projects.borrow() != open {
            *self.shared.open_projects.borrow_mut() = open;
        }
        let names: Vec<(kernel::ProjectId, String)> =
            self.windows.iter().filter_map(|(_, app)| app.project_identity()).collect();
        if *self.shared.project_names.borrow() != names {
            *self.shared.project_names.borrow_mut() = names;
        }
        self.sync_project_windows();
        let generation = crate::recent::generation();
        if self.dock != Some(generation)
            && let Some((_, app)) = self.windows.first()
        {
            app.show_recent_in_dock();
            self.dock = Some(generation);
        }
    }

    /// What an earlier run left running, asked about in the window of its project (those
    /// of no project in the first window): only while something is still to ask about.
    pub(super) fn offer_left_behind(&mut self) {
        if !left_behind::pending() {
            return;
        }
        for (i, (_, app)) in self.windows.iter_mut().enumerate() {
            app.offer_left_behind(i == 0);
        }
    }

    /// Where project `id` sits: its window, its place there, whether it's on screen.
    fn seat_of(&self, id: WindowId) -> workbench_model::ProjectWindow {
        let app = self.windows.iter().find(|(w, _)| *w == id).map(|(_, app)| app);
        let group = self.groups.of(id);
        workbench_model::ProjectWindow {
            group: group.map_or(id.0, |g| g.window.id().0),
            place: group.and_then(|g| g.seats().position(|s| s == id)).unwrap_or_default(),
            shown: group.is_none_or(|g| g.shown() == id),
            attention: app.is_some_and(EditorApp::wants_attention),
            ..Default::default()
        }
    }

    /// The windows' projects as modules see them (their numbers kept while open): told to
    /// every window when they change, each marking its own.
    fn sync_project_windows(&mut self) {
        let shown: Vec<(u64, String, std::path::PathBuf)> = self
            .windows
            .iter()
            .filter_map(|(id, app)| Some((id.0, app.project_identity()?.1, app.project_root()?)))
            .collect();
        let previous: Vec<(u64, u8)> = self
            .shared
            .project_windows
            .borrow()
            .iter()
            .filter_map(|p| Some((p.window, p.number?)))
            .collect();
        // Each project's preferred number (taken when it opens, if free); the ones just
        // chosen (they swap with whoever had them).
        let open: Vec<(u64, Option<u8>)> = shown
            .iter()
            .map(|(w, ..)| {
                let app = self.windows.iter().find(|(id, _)| id.0 == *w).map(|(_, a)| a);
                (*w, app.and_then(EditorApp::preferred_number))
            })
            .collect();
        let asks = std::mem::take(&mut *self.shared.number_asks.borrow_mut());
        let numbers = workbench_model::windows::numbered(&open, &previous, &asks);
        // A choice moved numbers: each moved project keeps its new one as its preference.
        if !asks.is_empty() {
            for (id, app) in &mut self.windows {
                let now = numbers.iter().find(|(w, _)| *w == id.0).map(|(_, n)| *n);
                let before = previous.iter().find(|(w, _)| *w == id.0).map(|(_, n)| *n);
                if let Some(now) = now.filter(|n| Some(*n) != before) {
                    app.save_preferred_number(now);
                }
            }
        }
        let mut all: Vec<workbench_model::ProjectWindow> = shown
            .into_iter()
            .map(|(window, name, path)| workbench_model::ProjectWindow {
                window,
                name,
                path,
                number: numbers.iter().find(|(w, _)| *w == window).map(|(_, n)| *n),
                current: false,
                ..self.seat_of(WindowId(window))
            })
            .collect();
        all.sort_by_key(|p| (p.number.is_none(), p.number));
        // The pictures of windows whose project closed go with it.
        let open: Vec<u64> = all.iter().map(|p| p.window).collect();
        workbench_model::pictures::keep_only(&open);
        if *self.shared.project_windows.borrow() == all {
            return;
        }
        *self.shared.project_windows.borrow_mut() = all.clone();
        for (id, app) in &mut self.windows {
            let own = all
                .iter()
                .cloned()
                .map(|p| workbench_model::ProjectWindow { current: p.window == id.0, ..p })
                .collect();
            app.set_project_windows(own);
        }
    }
}
