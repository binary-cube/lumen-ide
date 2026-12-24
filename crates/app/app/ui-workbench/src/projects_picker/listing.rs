//! What the list holds, made from the projects and the filter: the actions, the past
//! sessions, the current project, the groups' tree (or, while filtering, the projects
//! found, each with its group's path); for an open project, its actions and files.

use super::*;

impl ProjectsPicker {
    /// The list for an open project: the actions and the files (recent or found).
    pub(super) fn rebuild_project(&mut self, files: &[HomeFile], searching: bool) {
        let filter = ui_kit::ListFilter::new(self.query.text());
        let matches = |s: &str| filter.matches(s);
        let mut items = Vec::new();
        let actions = [
            (
                i18n::t("home.search_project"),
                "search",
                shortcut(true, true, "F"),
                PickerAction::SearchProject,
            ),
            (i18n::t("home.open_file"), "file", shortcut(true, false, "O"), PickerAction::OpenFile),
            (i18n::t("home.new_file"), "plus", shortcut(true, false, "N"), PickerAction::NewFile),
        ];
        for (label, icon, shortcut, action) in actions {
            if matches(&label) {
                items.push(Item::Action { label, icon, shortcut, action });
            }
        }
        if !files.is_empty() {
            let title = if searching { "home.files" } else { "home.recent_files" };
            items.push(Item::Header(i18n::t(title)));
            items.extend(files.iter().cloned().map(Item::File));
        }
        self.items = items;
        // With a filter, the first found file is chosen (Enter opens it directly).
        self.files_first = searching;
    }

    /// The list made from the projects and the filter.
    pub(super) fn rebuild(&mut self, current: Option<&RecentProject>, recent: &RecentList) {
        let filter = ui_kit::ListFilter::new(self.query.text());
        let matches = |s: &str| filter.matches(s);
        let mut items = Vec::new();
        let actions = picker_actions(current);
        for (label, icon, shortcut, action) in actions {
            if matches(&label) {
                items.push(Item::Action { label, icon, shortcut, action });
            }
        }
        if filter.is_empty() {
            self.push_sessions(&mut items, &recent.sessions);
        }
        let model = &recent.model;
        let place = |p: &RecentProject| {
            let names = model.path_of(model.group_of(&p.path));
            let names: Vec<String> = names.iter().map(|n| group_name(n)).collect();
            Some(names.join(" / "))
        };
        if let Some(c) = current.filter(|c| matches(&c.name) || matches(&c.display)) {
            items.push(Item::Header(i18n::t("home.current")));
            let place = if filter.is_empty() { None } else { place(c) };
            items.push(Item::Project {
                project: c.clone(),
                current: true,
                depth: 0,
                group: None,
                place,
            });
        }
        let others: HashMap<&Path, &RecentProject> = recent
            .projects
            .iter()
            .filter(|r| Some(&r.path) != current.map(|c| &c.path))
            .map(|r| (r.path.as_path(), r))
            .collect();
        if filter.is_empty() {
            // The groups' tree (the recent projects in their own).
            if !others.is_empty() || model.groups.len() > 1 {
                items.push(Item::HistoryHeader(i18n::t("home.all_projects")));
                if !self.folded.contains(&Section::Projects) {
                    push_tree(&mut items, (model, &others), (None, 0));
                }
            }
        } else {
            let found: Vec<Item> = recent
                .projects
                .iter()
                .filter(|p| others.contains_key(p.path.as_path()))
                .filter_map(|p| {
                    let place = place(p);
                    let hit = matches(&p.name)
                        || matches(&p.display)
                        || place.as_deref().is_some_and(matches);
                    hit.then(|| Item::Project {
                        project: p.clone(),
                        current: false,
                        depth: 0,
                        group: None,
                        place,
                    })
                })
                .collect();
            if !found.is_empty() {
                items.push(Item::Header(i18n::t("home.recent")));
                items.extend(found);
            }
        }
        self.groups.clone_from(&model.groups);
        self.items = items;
        self.files_first = false;
    }
}

/// The actions on top: open a project, a remote one (while something opens them), a
/// file, a new file; a project open here: its kind's settings, and closing it.
fn picker_actions(current: Option<&RecentProject>) -> Vec<PickerActionRow> {
    let mut actions = vec![
        (
            i18n::t("home.open_project"),
            "folder-open",
            shortcut(true, true, "O"),
            PickerAction::OpenProject,
        ),
        (i18n::t("home.open_remote"), "server", String::new(), PickerAction::OpenRemote),
        (i18n::t("home.open_file"), "file", shortcut(true, false, "O"), PickerAction::OpenFile),
        (i18n::t("home.new_file"), "plus", shortcut(true, false, "N"), PickerAction::NewFile),
    ];
    if !workbench_model::presence::command(workbench_model::OPEN_REMOTE_PROJECT) {
        actions.retain(|(_, _, _, action)| !matches!(action, PickerAction::OpenRemote));
    }
    // A project open here (the top bar's list): its kind's settings (a remote one's
    // connection), and it can be closed from it.
    if let Some(c) = current
        && let Some(edit) = c.kind.as_ref().and_then(|k| k.edit.as_ref())
    {
        let action = PickerAction::EditProject(c.path.clone());
        actions.push((edit.label.clone(), edit.icon, String::new(), action));
    }
    if current.is_some() {
        let label = i18n::t("home.close_project");
        actions.push((label, "folder-x", String::new(), PickerAction::CloseProject));
    }
    actions
}

/// An action's row: its label, its icon, its shortcut, what it does.
type PickerActionRow = (String, &'static str, String, PickerAction);
