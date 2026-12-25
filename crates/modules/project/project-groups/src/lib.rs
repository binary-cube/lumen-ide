//! Several projects in one window, one on screen at a time, each as apart from the others as
//! in a window of its own. While there's more than one, the app shows them on its left as
//! squares with their initials ([`ui_components::project_rail`]); this module says what the
//! squares' menu and the "+" under them offer ([`rail`]), and brings the commands: a project
//! opened in this window, one brought from its own, this one moved to a window of its own,
//! the next and the previous. Who sits where is the app's: asked through the host
//! ([`GroupAsk`]).

mod rail;

use std::sync::Arc;

use command_model::{CommandId, CommandSpec};
use extensions::{Module, ModuleContext, ModuleError, ModuleId, ModuleManifest};
use ui_components::project_rail::ProjectRailProvider;
use workbench_model::windows::group_of_current;
use workbench_model::{
    ChoiceItem, ChoiceList, CommandContribution, CommandHandler, GroupAsk, ProjectWindow,
    WorkbenchHost,
};

static MANIFEST: ModuleManifest = ModuleManifest {
    id: ModuleId::new_static("project.groups"),
    name: "Project groups",
    description: "Several projects in one window, each with everything of its own",
    depends_on: &[],
    info: extensions::ModuleInfo { icon: "layers", ..extensions::ModuleInfo::BUILT_IN },
};

/// Picks a folder and opens its project in this window, beside the ones there.
pub const OPEN: CommandId = CommandId("project_groups.open");
/// Brings a project from its own window to this one.
pub const BRING: CommandId = CommandId("project_groups.bring");
/// Moves this project to a window of its own.
pub const OWN_WINDOW: CommandId = CommandId("project_groups.own_window");
/// Shows the next project of this window, and the previous one.
pub const NEXT: CommandId = CommandId("project_groups.next");
pub const PREVIOUS: CommandId = CommandId("project_groups.previous");

#[derive(Debug, Default)]
pub struct ProjectGroupsModule;

impl Module for ProjectGroupsModule {
    fn manifest(&self) -> &ModuleManifest {
        &MANIFEST
    }

    fn activate(&self, ctx: &mut ModuleContext<'_>) -> Result<(), ModuleError> {
        let mut command = |(id, label), icon, handler: Arc<dyn CommandHandler>| {
            ctx.contribute(CommandContribution {
                spec: CommandSpec { id, label, menu: None, shortcuts: &[] },
                icon: Some(icon),
                handler,
            });
        };
        command((OPEN, "Open Project in This Window…"), "folder-open", Arc::new(OpenHere));
        command((BRING, "Bring a Project to This Window…"), "layers", Arc::new(Bring));
        command(
            (OWN_WINDOW, "Move Project to Its Own Window"),
            "external-link",
            Arc::new(OwnWindow),
        );
        command((NEXT, "Next Project in This Window"), "layers", Arc::new(Step(true)));
        command((PREVIOUS, "Previous Project in This Window"), "layers", Arc::new(Step(false)));
        ctx.contribute::<Arc<dyn ProjectRailProvider>>(Arc::new(rail::Rail));
        Ok(())
    }
}

/// This window's project, if it has one.
fn current(projects: &[ProjectWindow]) -> Option<&ProjectWindow> {
    projects.iter().find(|p| p.current)
}

/// The projects in other windows than `own`'s.
fn elsewhere<'p>(
    projects: &'p [ProjectWindow],
    own: &ProjectWindow,
) -> impl Iterator<Item = &'p ProjectWindow> {
    let group = own.group;
    projects.iter().filter(move |p| p.group != group)
}

/// [`OPEN`]
struct OpenHere;

impl CommandHandler for OpenHere {
    fn run(&self, host: &mut dyn WorkbenchHost) -> bool {
        host.ask_group(GroupAsk::Pick)
    }
}

/// [`BRING`]: the projects of the other windows to choose from.
struct Bring;

impl CommandHandler for Bring {
    fn enabled(&self, host: &dyn WorkbenchHost) -> bool {
        let projects = host.open_projects();
        current(&projects).is_some_and(|own| elsewhere(&projects, own).next().is_some())
    }

    fn run(&self, host: &mut dyn WorkbenchHost) -> bool {
        let projects = host.open_projects();
        let Some(own) = current(&projects) else { return false };
        let offered: Vec<&ProjectWindow> = elsewhere(&projects, own).collect();
        if offered.is_empty() {
            return false;
        }
        let list = ChoiceList {
            title: i18n::t("project_groups.bring_title"),
            subject: own.name.clone(),
            icon: "layers",
            action: i18n::t("project_groups.bring_action"),
            items: offered
                .iter()
                .map(|p| ChoiceItem {
                    icon: "folder",
                    label: p.name.clone(),
                    detail: p.path.display().to_string(),
                })
                .collect(),
        };
        let windows: Vec<u64> = offered.iter().map(|p| p.window).collect();
        let beside = own.window;
        host.choose(
            list,
            Box::new(move |i, host: &mut dyn WorkbenchHost| {
                if let Some(&window) = windows.get(i) {
                    host.ask_group(GroupAsk::Host { window, beside });
                }
            }),
        )
    }
}

/// [`OWN_WINDOW`]: offered while others share the window.
struct OwnWindow;

impl CommandHandler for OwnWindow {
    fn enabled(&self, host: &dyn WorkbenchHost) -> bool {
        group_of_current(&host.open_projects()).len() > 1
    }

    fn run(&self, host: &mut dyn WorkbenchHost) -> bool {
        let projects = host.open_projects();
        let Some(own) = current(&projects) else { return false };
        host.ask_group(GroupAsk::Detach { window: own.window, at: None })
    }
}

/// [`NEXT`] (`true`) and [`PREVIOUS`].
struct Step(bool);

impl Step {
    fn to(&self, projects: &[ProjectWindow]) -> Option<u64> {
        let group: Vec<u64> = group_of_current(projects).iter().map(|p| p.window).collect();
        project_groups_domain::beside(&group, current(projects)?.window, self.0)
    }
}

impl CommandHandler for Step {
    fn enabled(&self, host: &dyn WorkbenchHost) -> bool {
        self.to(&host.open_projects()).is_some()
    }

    fn run(&self, host: &mut dyn WorkbenchHost) -> bool {
        let Some(window) = self.to(&host.open_projects()) else { return false };
        host.focus_project(window)
    }
}

// Its texts: `locales/{ro,en}.toml`.
i18n::module_texts!();

#[cfg(test)]
#[path = "../tests/unit/lib.rs"]
mod tests;
