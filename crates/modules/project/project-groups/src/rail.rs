//! What the rail offers: the "+" and a project's menu (shown, moved to a window of its own
//! or to another project's, closed).

use project_groups_domain::RailRow;
use ui_components::ViewMenuEntry;
use ui_components::project_rail::ProjectRailProvider;
use workbench_model::{GroupAsk, ProjectWindow, WorkbenchHost};

/// The rail's provider: it keeps nothing.
#[derive(Debug)]
pub struct Rail;

/// A row of the menu.
fn row(row: RailRow, label: String, icon: &'static str) -> ViewMenuEntry {
    ViewMenuEntry::Item {
        id: row.id(),
        label,
        shortcut: None,
        icon: Some(icon),
        look: Default::default(),
    }
}

impl ProjectRailProvider for Rail {
    fn add(&self) -> (&'static str, String) {
        (crate::OPEN.0, i18n::t("project_groups.add"))
    }

    fn menu(&self, project: &ProjectWindow, open: &[ProjectWindow]) -> Vec<ViewMenuEntry> {
        let own = project.window;
        let mut rows = Vec::new();
        if !project.shown {
            rows.push(row(RailRow::Show(own), i18n::t("project_groups.show"), "folder"));
        }
        rows.push(row(
            RailRow::OwnWindow(own),
            i18n::t("project_groups.own_window"),
            "external-link",
        ));
        // The other windows, each by the project it shows.
        let others: Vec<ViewMenuEntry> = open
            .iter()
            .filter(|p| p.group != project.group && p.shown)
            .map(|p| {
                row(RailRow::Join { project: own, beside: p.window }, p.name.clone(), "folder")
            })
            .collect();
        if !others.is_empty() {
            rows.push(ViewMenuEntry::Submenu {
                label: i18n::t("project_groups.join"),
                icon: Some("layers"),
                entries: others,
            });
        }
        rows.push(ViewMenuEntry::Separator);
        rows.push(row(RailRow::Close(own), i18n::t("project_groups.close"), "x"));
        rows
    }

    fn run(&self, id: &str, host: &mut dyn WorkbenchHost) -> bool {
        match RailRow::parse(id) {
            Some(RailRow::Show(window)) => host.focus_project(window),
            Some(RailRow::OwnWindow(window)) => {
                host.ask_group(GroupAsk::Detach { window, at: None })
            }
            Some(RailRow::Close(window)) => host.ask_group(GroupAsk::Close { window }),
            Some(RailRow::Join { project, beside }) => {
                host.ask_group(GroupAsk::Host { window: project, beside })
            }
            None => false,
        }
    }
}
