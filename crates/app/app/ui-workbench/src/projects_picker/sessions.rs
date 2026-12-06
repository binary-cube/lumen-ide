//! The past sessions in the list (plan 78): each a tree — the session (when, how many
//! windows and files, whether it ended badly, a "Reopen" button), its windows (the project,
//! or the files opened alone), their files. Expanded and collapsed here; collapsed at
//! first (a row each), so the projects below stay near.

use super::*;

impl ProjectsPicker {
    /// The past sessions' rows, under their title.
    pub(super) fn push_sessions(&mut self, items: &mut Vec<Item>, sessions: &[HomeSession]) {
        if sessions.is_empty() {
            return;
        }
        items.push(Item::FoldHeader(i18n::t("home.sessions"), Section::Sessions));
        if self.folded.contains(&Section::Sessions) {
            return;
        }
        for session in sessions {
            let files: usize = session.windows.iter().map(|w| w.files.len()).sum();
            let expanded = self.sessions_open.contains(&session.id);
            items.push(Item::Session {
                id: session.id,
                when: session.when.clone(),
                detail: i18n::tr!(
                    "home.session_detail",
                    windows = session.windows.len() as i64,
                    files = files as i64
                ),
                crashed: session.crashed,
                expanded,
            });
            if !expanded {
                continue;
            }
            for (index, window) in session.windows.iter().enumerate() {
                let open = self.session_windows_open.contains(&(session.id, index));
                let expanded = open && !window.files.is_empty();
                items.push(Item::SessionWindow {
                    session: session.id,
                    index,
                    name: window.name.clone(),
                    detail: window.detail.clone(),
                    project: window.project,
                    path: window.path.clone(),
                    count: window.files.len(),
                    expanded,
                });
                if expanded {
                    items.extend(window.files.iter().cloned().map(Item::SessionFile));
                }
            }
        }
    }

    /// A past session's row or one of its windows expanded or collapsed, or a section
    /// folded or opened (`false`: `action` isn't one of these).
    pub fn toggle_fold(&mut self, action: &PickerAction) -> bool {
        match *action {
            PickerAction::ToggleSession(id) => {
                if !self.sessions_open.remove(&id) {
                    self.sessions_open.insert(id);
                }
            }
            PickerAction::ToggleSessionWindow(id, index) => {
                if !self.session_windows_open.remove(&(id, index)) {
                    self.session_windows_open.insert((id, index));
                }
            }
            PickerAction::ToggleSection(section) => {
                self.set_folded(section, !self.is_folded(section));
            }
            _ => return false,
        }
        true
    }

    /// ← / → on the selected past session or one of its windows (with files): collapsed or
    /// expanded. `false`: neither is selected (the key is someone else's).
    pub fn fold_selected_session(&mut self, collapse: bool) -> bool {
        let (toggle, open) = match self.chosen_item() {
            Some(Item::Session { id, expanded, .. }) => {
                (PickerAction::ToggleSession(*id), *expanded)
            }
            Some(Item::SessionWindow { session, index, count, expanded, .. }) if *count > 0 => {
                (PickerAction::ToggleSessionWindow(*session, *index), *expanded)
            }
            _ => return false,
        };
        if open == collapse {
            self.toggle_fold(&toggle);
        }
        true
    }
}
