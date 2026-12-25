//! The window's projects at the top of the left strip, in the project panel's button's
//! place while there's more than one (a module offers it: [`ProjectRailProvider`]): a click
//! shows a project — the one on screen, its panel —, a drag moves it.

use ui_workbench::project_rail::{ProjectRailProvider, RailEvent};
use workbench_model::GroupAsk;

use super::super::*;

/// The prefix of the rows' ids of a project's menu among the app's menu commands.
pub const RAIL_MENU: &str = "rail-menu:";

impl Workbench {
    /// Who offers projects sharing a window, if a module does.
    pub fn project_groups(&self) -> Option<Arc<dyn ProjectRailProvider>> {
        self.support.project_groups()
    }

    /// The rail's projects as they are now: this window's, while there's more than one.
    pub(in crate::workbench) fn sync_rail(&mut self) {
        let projects = &self.following.project_windows;
        let group = workbench_model::windows::group_of_current(projects);
        let offered = (group.len() > 1).then(|| self.project_groups()).flatten();
        match offered {
            Some(offered) => {
                let (_, tip) = offered.add();
                let group = group.into_iter().cloned().collect();
                self.tools.rail.set(group, tip);
            }
            None => self.tools.rail.set(Vec::new(), String::new()),
        }
        let head = self.tools.rail.lay(self.tools.strip.bounds(), self.scale);
        self.tools.strip.set_head(head);
    }

    /// A press on the rail; `None`: not there.
    pub(in crate::workbench) fn press_rail(&mut self, p: Point) -> Option<MouseResult> {
        if self.tools.rail.add_at(p) {
            let (command, _) = self.project_groups()?.add();
            self.run_tool_command(command_model::CommandId(command));
            return Some(self.actions.request.take().unwrap_or(MouseResult::Redraw));
        }
        self.tools.rail.press(p).then_some(MouseResult::Redraw)
    }

    /// The square held let go: its project shown (the one on screen: its panel shown or
    /// hidden), put elsewhere in the group or taken out of the window. `false`: none held.
    pub(in crate::workbench) fn release_rail(&mut self) -> bool {
        if !self.tools.rail.held() {
            return false;
        }
        let group = match self.tools.rail.release() {
            None | Some(RailEvent::Add) => return true,
            Some(RailEvent::Chosen(window)) => {
                if self.this_window() == Some(window) {
                    self.toggle_project_panel();
                } else {
                    self.actions.request = Some(MouseResult::FocusWindow(window));
                }
                return true;
            }
            Some(RailEvent::Placed { window, place }) => GroupAsk::Place { window, place },
            Some(RailEvent::Out { window, at }) => {
                GroupAsk::Detach { window, at: Some((at.x.round() as i32, at.y.round() as i32)) }
            }
        };
        self.actions.request = Some(MouseResult::Group(group));
        true
    }

    /// The square held put back where it was (Esc, the mouse gone to another program).
    /// `false`: none held.
    pub fn cancel_rail(&mut self) -> bool {
        self.tools.rail.cancel()
    }

    /// The menu of the project's square at `p` (a right click). `false`: none there.
    pub fn rail_menu_at(&mut self, p: Point) -> bool {
        let Some((rect, project)) = self.tools.rail.project_at(p) else { return false };
        let Some(offered) = self.project_groups() else { return false };
        let entries = offered.menu(project, &self.following.project_windows);
        if entries.is_empty() {
            return false;
        }
        let at = Point::new(rect.max_x() + 6.0 * self.scale, rect.min_y());
        self.open_context_menu(super::super::tools::side_panel::own_menu(RAIL_MENU, entries), at);
        true
    }

    /// A row of a project's menu chosen: back to the module that offered it.
    pub fn run_rail_menu(&mut self, _: &mut TextSystem, row: &str) -> bool {
        let Some(offered) = self.project_groups() else { return false };
        offered.run(row, self)
    }
}
