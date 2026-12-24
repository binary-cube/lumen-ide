//! The views inside the tool windows: kept by key, shown and added, split into groups, closed; what makes new ones.

use super::*;

impl Workbench {
    /// What the bottom windows' views hold (their viewer's id, their memory).
    pub(in crate::workbench) fn panel_views_memory(
        &self,
    ) -> impl Iterator<Item = (&'static str, ui_workbench::ViewMemory)> + '_ {
        self.tools.windows.iter().flat_map(|w| w.views().map(PanelView::memory))
    }

    /// The kind of the bottom window's view, unless one of its fields takes the keys.
    pub(in crate::workbench) fn keyed_panel_view(&self) -> Option<&'static str> {
        let view = self.tools.window()?.group().active_view()?;
        // A view taking the whole keyboard (the terminal) still has its own commands: its
        // keys reach the app only as ⌘ / Ctrl+Shift shortcuts, never as typing.
        (!view.wants_text() || view.viewer.takes_keyboard()).then_some(view.provider)
    }

    /// Shows `view` (made by the viewer of `extension`, given `data`) in tool window `tool`
    /// at the bottom — the view found by `key` again if it's open (in whichever group); a
    /// new one, titled `title`, goes to the current group. `false` if no module shows
    /// `extension`.
    pub(in crate::workbench) fn show_in_panel(
        &mut self,
        (tool, key): (&str, &str),
        (title, extension): (&str, &str),
        data: &dyn std::any::Any,
    ) -> bool {
        let Some((w, g, v)) = self.panel_view((tool, key), (title, extension)) else {
            return false;
        };
        let window = &mut self.tools.windows[w];
        window.current = g;
        window.groups[g].active = v;
        window.groups[g].views[v].viewer.set_data(data);
        self.show_tool_window(tool);
        true
    }

    /// The view `key` made in tool window `tool` (unless it has it) behind the ones shown,
    /// given `data` if made now: nothing shown changes (a fixed tab a session lacked).
    pub(in crate::workbench) fn add_to_panel(
        &mut self,
        (tool, key): (&str, &str),
        (title, extension): (&str, &str),
        data: &dyn std::any::Any,
    ) -> bool {
        if self.tools.windows.iter().any(|w| w.id == tool && w.find(|v| v.key == key).is_some()) {
            return true;
        }
        let Some((w, g, v)) = self.panel_view((tool, key), (title, extension)) else {
            return false;
        };
        self.tools.windows[w].groups[g].views[v].viewer.set_data(data);
        true
    }

    /// Where view `key` is in tool window `tool` (window, group, view), made at the end of
    /// its current group if it has none (the window too). `None`: no view for `extension`.
    pub(super) fn panel_view(
        &mut self,
        (tool, key): (&str, &str),
        (title, extension): (&str, &str),
    ) -> Option<(usize, usize, usize)> {
        let found = self.tools.windows.iter().position(|w| w.id == tool).and_then(|w| {
            let (g, v) = self.tools.windows[w].find(|v| v.key == key)?;
            Some((w, g, v))
        });
        if found.is_some() {
            return found;
        }
        let path = PathBuf::from(format!("{title}.{extension}"));
        let provider = self
            .support
            .viewers
            .iter()
            .find(|p| p.kind(&path) == Some(ui_workbench::ViewerKind::Replace));
        let (Ok(mut viewer), provider) = provider.map(|p| (p.open(&path), p.id()))? else {
            return None;
        };
        self.give_sizes(viewer.as_mut());
        let w = match self.tools.windows.iter().position(|w| w.id == tool) {
            Some(w) => w,
            None => {
                self.tools.windows.push(ToolWindow::new(tool));
                self.tools.windows.len() - 1
            }
        };
        let window = &mut self.tools.windows[w];
        let g = window.current;
        window.groups[g].views.push(PanelView {
            id: ViewId::next(),
            key: key.to_owned(),
            title: title.to_owned(),
            extension: extension.to_owned(),
            pinned: false,
            provider,
            viewer,
            text_told: 0,
            shown: false,
            active: false,
        });
        Some((w, g, window.groups[g].views.len() - 1))
    }

    /// Closes view `i` of the shown window's current group.
    pub(in crate::workbench) fn close_tool_view(&mut self, i: usize) {
        let g = self.tools.window().map_or(0, |w| w.current);
        self.close_tool_views(g, |j, _| j == i);
    }

    /// Closes the views of group `g` of the shown window that `close` picks (by their place
    /// and the view) — never a fixed one; the group goes if it's left empty, the window hides
    /// once it has none.
    pub(in crate::workbench) fn close_tool_views(
        &mut self,
        g: usize,
        close: impl Fn(usize, &PanelView) -> bool,
    ) {
        let empty = self.tools.window_mut().is_some_and(|w| {
            let Some(group) = w.groups.get_mut(g) else { return false };
            let active = group.active_view().map(|v| v.id);
            let mut j = 0;
            group.views.retain(|v| {
                let keep = !v.closable() || !close(j, v);
                j += 1;
                keep
            });
            group.active = active
                .and_then(|id| group.views.iter().position(|v| v.id == id))
                .unwrap_or(group.active)
                .min(group.views.len().saturating_sub(1));
            w.prune();
            w.is_empty()
        });
        if empty {
            self.set_bottom(None);
        }
        self.layout();
    }

    /// The shown window's current group split (`dir`) for its view `i`: moved into the new
    /// group (`move_view`, when it isn't the group's only one), or another view made there
    /// by the window's `new` command (a shell). `false` if neither can be.
    pub(in crate::workbench) fn split_tool_view(
        &mut self,
        i: usize,
        dir: Split,
        move_view: bool,
    ) -> bool {
        let new = self.tool_new_command();
        let Some(window) = self.tools.window_mut() else { return false };
        let count = window.group().views.len();
        if i >= count || (move_view && count < 2) || (!move_view && new.is_none()) {
            return false;
        }
        if move_view {
            let Some(view) = window.group_mut().remove(i) else { return false };
            window.split_current(dir);
            window.group_mut().views.push(view);
        } else if let Some(command) = new {
            window.split_current(dir);
            self.run_tool_command(command_model::CommandId(command));
            // Not made (yet): no empty group is left behind.
            if let Some(window) = self.tools.window_mut() {
                window.prune();
            }
        }
        self.move_focus(Focus::Panel);
        self.layout();
        true
    }

    /// The bottom view has the keyboard and its window makes views (the terminal): another
    /// one (⌘⇧T), in the current group. `false` if not.
    pub fn new_in_panel(&mut self) -> bool {
        if self.focus.owner != Focus::Panel {
            return false;
        }
        self.tool_new_command().is_some_and(|command| {
            self.run_tool_command(command_model::CommandId(command));
            true
        })
    }

    /// The shown window makes views (the terminal: a shell): its `new` command.
    pub(in crate::workbench) fn tool_new_command(&self) -> Option<&'static str> {
        self.tools.bottom.as_deref().and_then(|id| self.tool(id)).and_then(|t| match t.content() {
            ui_workbench::ToolContent::Views { new, .. } => new,
            _ => None,
        })
    }

    /// The shown window makes views (its tabs' menus offer another one in a new group).
    pub fn tool_makes_views(&self) -> bool {
        self.tool_new_command().is_some()
    }
}
