use super::*;
use std::path::PathBuf;

/// A host with the windows' projects, recording what's asked of them.
#[derive(Default)]
struct Host {
    projects: Vec<ProjectWindow>,
    focused: Option<u64>,
    /// What was asked of the windows.
    group: Vec<GroupAsk>,
    /// The list asked for, and what's done with a row.
    asked: Option<(workbench_model::ChoiceList, workbench_model::OnChoice)>,
    events: kernel::EventBus,
}

impl WorkbenchHost for Host {
    fn project_root(&self) -> Option<PathBuf> {
        None
    }
    fn active_file(&self) -> Option<workbench_model::ActiveFile> {
        None
    }
    fn repository(&self) -> Option<Arc<dyn version_control::Repository>> {
        None
    }
    fn project_storage(&self) -> Option<PathBuf> {
        None
    }
    fn relist(&mut self, _: &std::path::Path) {}
    fn events(&self) -> &kernel::EventBus {
        &self.events
    }
    fn ask_running(&mut self, _: kernel::ProjectId, _: &str, _: workbench_model::OnYes) -> bool {
        false
    }
    fn choose(
        &mut self,
        list: workbench_model::ChoiceList,
        then: workbench_model::OnChoice,
    ) -> bool {
        self.asked = Some((list, then));
        true
    }
    fn spawn(&mut self, _: workbench_model::Job) {}
    fn notify(&mut self, _: workbench_model::Notification) {}
}

impl workbench_model::ViewHost for Host {
    fn open_view(&mut self, _: &str, _: &str, _: &dyn std::any::Any) -> bool {
        false
    }
}
impl workbench_model::EditorHost for Host {}
impl workbench_model::RefactoringHost for Host {}
impl workbench_model::ServicesHost for Host {}
impl workbench_model::SystemHost for Host {
    fn open_projects(&self) -> Vec<ProjectWindow> {
        self.projects.clone()
    }
    fn focus_project(&mut self, window: u64) -> bool {
        self.focused = Some(window);
        true
    }
    fn ask_group(&mut self, ask: GroupAsk) -> bool {
        self.group.push(ask);
        true
    }
}

/// Project `window` in window `group` (`shown`: on its screen).
fn project(window: u64, (group, place): (u64, usize), shown: bool) -> ProjectWindow {
    ProjectWindow {
        window,
        name: format!("project {window}"),
        path: PathBuf::from(format!("/p{window}")),
        group,
        place,
        shown,
        ..Default::default()
    }
}

/// Window 100 with projects 1 (this one) and 2, window 200 with project 3.
fn host() -> Host {
    let own = ProjectWindow { current: true, ..project(1, (100, 0), true) };
    let projects = vec![own, project(2, (100, 1), false), project(3, (200, 0), true)];
    Host { projects, ..Default::default() }
}

#[test]
fn it_activates_with_its_commands_and_its_rail() {
    let mut registry = extensions::ModuleRegistry::default();
    registry.register(Box::new(ProjectGroupsModule));
    let (mut contributions, reports) = registry.activate(&Default::default());
    assert_eq!(reports[0].state, extensions::ModuleState::Active);
    let commands: Vec<CommandId> =
        contributions.take::<CommandContribution>().iter().map(|c| c.spec.id).collect();
    assert_eq!(commands, [OPEN, BRING, OWN_WINDOW, NEXT, PREVIOUS]);
    assert_eq!(contributions.take::<Arc<dyn ProjectRailProvider>>().len(), 1);
}

/// What needs another project is offered only while there is one.
#[test]
fn a_project_alone_is_offered_nothing_that_needs_another() {
    let mut alone = host();
    alone.projects.truncate(1);
    assert!(OpenHere.enabled(&alone));
    assert!(!Bring.enabled(&alone) && !OwnWindow.enabled(&alone));
    assert!(!Step(true).enabled(&alone) && !Step(false).run(&mut alone));
    let two = host();
    assert!(Bring.enabled(&two) && OwnWindow.enabled(&two) && Step(true).enabled(&two));
}

#[test]
fn the_commands_ask_the_windows() {
    let mut host = host();
    assert!(OpenHere.run(&mut host) && OwnWindow.run(&mut host));
    assert_eq!(host.group, [GroupAsk::Pick, GroupAsk::Detach { window: 1, at: None }]);
    assert!(Step(true).run(&mut host));
    assert_eq!(host.focused, Some(2));
    // Brought from its window: only the other windows' projects are listed.
    host.group.clear();
    assert!(Bring.run(&mut host));
    let (list, then) = host.asked.take().unwrap();
    assert_eq!(list.items.iter().map(|i| i.label.as_str()).collect::<Vec<_>>(), ["project 3"]);
    then(0, &mut host);
    assert_eq!(host.group, [GroupAsk::Host { window: 3, beside: 1 }]);
}

/// The menu of a project's square acts on that project, not on the one on screen.
#[test]
fn a_square_s_menu_acts_on_its_project() {
    let mut host = host();
    let rows = rail::Rail.menu(&host.projects[1], &host.projects);
    let ids: Vec<String> = rows
        .iter()
        .flat_map(|r| match r {
            ui_components::ViewMenuEntry::Submenu { entries, .. } => entries.clone(),
            other => vec![other.clone()],
        })
        .filter_map(|r| match r {
            ui_components::ViewMenuEntry::Item { id, .. } => Some(id),
            _ => None,
        })
        .collect();
    assert_eq!(ids, ["show:2", "own-window:2", "join:2:3", "close:2"]);
    for id in &ids {
        assert!(rail::Rail.run(id, &mut host), "{id}");
    }
    assert_eq!(host.focused, Some(2));
    assert_eq!(
        host.group,
        [
            GroupAsk::Detach { window: 2, at: None },
            GroupAsk::Host { window: 2, beside: 3 },
            GroupAsk::Close { window: 2 },
        ]
    );
    assert!(!rail::Rail.run("other:2", &mut host));
    // The one on screen isn't offered to be shown.
    let own = rail::Rail.menu(&host.projects[0], &host.projects);
    assert!(!own.iter().any(
        |r| matches!(r, ui_components::ViewMenuEntry::Item { id, .. } if id.starts_with("show"))
    ));
}
