//! What the search does: a result opened, replaced, all of them replaced.

use super::*;
use indexing_domain::exact::Replace;

impl SearchView {
    /// Every occurrence found replaced, as one refactoring (undone as one); the search closes.
    pub(super) fn replace_all(&mut self) {
        let model = self.search.model();
        let (Some(data), Some(matcher)) = (&self.data, &model.matcher) else { return };
        let regex = self.panel.options.regex;
        let root = data.queries.root();
        let with = self.panel.replace.text();
        let replace = Replace { found: model.found.get(), matcher, with, regex, root: &root };
        let plan = indexing_domain::exact::replace_plan(&replace);
        if plan.files.is_empty() {
            return;
        }
        self.remember();
        self.done = true;
        self.action = Some(ViewerAction::ApplyRefactoring(plan));
    }

    pub(super) fn act(&mut self, action: ProjectSearchAction) {
        let root = self.root().unwrap_or_default();
        match action {
            ProjectSearchAction::Open(i) => {
                let Some(hit) = self.panel.result(i).cloned() else { return };
                self.remember();
                self.done = true;
                let path = root.join(&hit.path);
                self.action = Some(match *self.search.model().place.get() {
                    // As written (1-based), the column too.
                    Some((line, column)) => ViewerAction::OpenFile {
                        path,
                        line: Some(line + 1),
                        column: Some(column + 1),
                    },
                    None => {
                        let line = focus_line(&hit, self.panel.input.text()).0;
                        ViewerAction::OpenAt { path, line }
                    }
                });
            }
            ProjectSearchAction::OpenNamed(i) => {
                let Some(file) = self.panel.named(i).map(|f| f.path.clone()) else { return };
                self.remember();
                self.done = true;
                self.action = Some(ViewerAction::OpenFile {
                    path: root.join(file),
                    line: None,
                    column: None,
                });
            }
            ProjectSearchAction::OpenFolder(i) => {
                let Some(folder) = self.panel.folder(i).map(|f| f.path.clone()) else { return };
                self.remember();
                self.done = true;
                self.action =
                    Some(ViewerAction::Request(AppRequest::ShowFolder(root.join(folder))));
            }
            ProjectSearchAction::Recent(i) => {
                let Some(query) = self.panel.recent(i).map(str::to_owned) else { return };
                self.panel.input.set_text(&query);
                self.refresh();
            }
            ProjectSearchAction::ForgetRecent(i) => {
                self.panel.forget_recent(i);
                self.keep_recent();
            }
            ProjectSearchAction::ClearRecent => {
                self.panel.clear_recent();
                self.keep_recent();
            }
            ProjectSearchAction::EnableSemantic => {
                if let Some(semantic) = self.data.as_ref().and_then(|d| d.semantic.as_ref()) {
                    semantic.enable();
                }
            }
            ProjectSearchAction::ToggleScope => {
                let had = self.panel.scope_prefix();
                self.panel.toggle_scope();
                self.suggest();
                if had != self.panel.scope_prefix() {
                    self.refresh();
                }
            }
            ProjectSearchAction::FocusScope => {
                self.panel.focus_scope(true);
                self.suggest();
            }
            ProjectSearchAction::FocusQuery => self.panel.focus_scope(false),
            ProjectSearchAction::FocusMask => self.panel.focus_mask(true),
            ProjectSearchAction::ToggleReplace => {
                let open = !self.panel.replace_open();
                self.panel.set_replace_open(open);
                self.refresh();
            }
            ProjectSearchAction::FocusReplace => self.panel.focus_replace(true),
            ProjectSearchAction::ReplaceAll => self.replace_all(),
            ProjectSearchAction::Toggle(option) => {
                self.panel.toggle_option(option);
                self.refresh();
            }
            ProjectSearchAction::Suggestion(i) => {
                if self.panel.take_suggestion(Some(i)) {
                    self.typed();
                }
            }
            ProjectSearchAction::Close => {
                self.done = true;
                self.action = Some(ViewerAction::Close);
            }
        }
    }
}
