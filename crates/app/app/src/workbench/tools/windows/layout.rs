//! Where a tool window's parts are: its header, its groups and their views' areas, what is under a point (a tab, a view, a button), its tooltips and its view's menu.

use super::*;

impl Workbench {
    pub(super) fn tool_header_height(&self) -> f32 {
        (34.0 * self.scale).round()
    }

    /// The shown window's groups in the bottom area, following its split tree (one: the
    /// whole card), with the separators between them.
    pub(in crate::workbench) fn layout_tool_groups(&mut self) {
        let (b, scale) = (self.tools.bottom_bounds, self.scale);
        let gap = (SPLIT_GAP * scale).round();
        let palette = self.palette.clone();
        let Some(window) = self.tools.window_mut() else { return };
        let rects = window.split.layout(&window.tree, (b, gap), (scale, &palette));
        for (g, rect) in rects {
            if let Some(group) = window.groups.get_mut(g) {
                group.bounds = rect;
            }
        }
    }

    /// Where group `bounds`' view is drawn: under its header, inside the card's border.
    pub(super) fn tool_group_view_bounds(&self, bounds: Rect) -> Rect {
        let header = self.tool_header_height();
        let inset = self.scale.round().max(1.0);
        Rect::new(
            (bounds.min_x() + inset, bounds.min_y() + header + inset),
            (
                (bounds.size.width - 2.0 * inset).max(0.0),
                (bounds.size.height - header - 2.0 * inset).max(0.0),
            ),
        )
    }

    /// Where the current group's view is drawn.
    #[cfg(feature = "snapshot")]
    pub(super) fn tool_view_bounds(&self) -> Rect {
        let bounds = self.tools.window().map_or(self.tools.bottom_bounds, |w| w.group().bounds);
        self.tool_group_view_bounds(bounds)
    }

    /// The group of the shown window whose view is under `p`.
    pub(super) fn tool_group_at(&self, p: Point) -> Option<usize> {
        let window = self.tools.window()?;
        window.groups.iter().position(|g| self.tool_group_view_bounds(g.bounds).contains(p))
    }

    /// What the bottom window's view under `p` says of it (its buttons' tooltips, a name
    /// cut short).
    pub(in crate::workbench) fn tool_view_tooltip(&self, p: Point) -> Option<ui_workbench::Tip> {
        if !self.tools.bottom_bounds.contains(p) {
            return None;
        }
        let g = self.tool_group_at(p)?;
        self.tools.window()?.groups[g].active_view()?.viewer.tooltip_at(p)
    }

    /// The active viewer of the group under `p`.
    pub(super) fn tool_viewer_at(
        &mut self,
        p: Point,
    ) -> Option<&mut Box<dyn ui_workbench::Viewer>> {
        let g = self.tool_group_at(p)?;
        self.tools.window_mut()?.groups[g].active_view_mut().map(PanelView::viewer_mut)
    }

    /// The shown window's view `i` (of its current group): its title, and its tab as its
    /// menu sees it (pinned, closable, how many views the group has).
    pub(in crate::workbench) fn tool_view_at(
        &self,
        i: usize,
    ) -> Option<(String, crate::commands::ToolTab)> {
        let group = self.tools.window()?.group();
        let v = group.views.get(i)?;
        let tab = crate::commands::ToolTab {
            index: i,
            count: group.views.len(),
            pinned: v.pinned,
            closable: v.closable(),
        };
        Some((v.title.clone(), tab))
    }

    /// The shown window's tab under `p` (a right click): its group becomes current; the tab
    /// as its menu sees it.
    pub fn tool_tab_menu_at(&mut self, p: Point) -> Option<crate::commands::ToolTab> {
        let (g, i) = self.tool_tab_at(p)?;
        self.focus_tool_group(g);
        Some(self.tool_view_at(i)?.1)
    }

    /// The tab of the shown window under `p`: its group and place.
    pub(in crate::workbench) fn tool_tab_at(&self, p: Point) -> Option<(usize, usize)> {
        self.tools.hits.iter().find_map(|(r, hit)| match hit {
            ToolHit::View(g, i) if r.contains(p) => Some((*g, *i)),
            _ => None,
        })
    }

    /// What's under `p` in the window's headers: the topmost (a tab's ×, drawn over its tab,
    /// was registered after it).
    pub(super) fn tool_hit_at(&self, p: Point) -> Option<ToolHit> {
        self.tools.hits.iter().rev().find(|(r, _)| r.contains(p)).map(|(_, h)| *h)
    }

    /// The comparison for the bottom window, in the editor (the last one it opened replaced).
    pub(super) fn compare_above(&mut self, input: diff::CompareInput, title: &str) {
        let dir = input.right.0.parent().map(Path::to_path_buf).unwrap_or_default();
        let path = dir.join(format!("{title}.{}", diff::COMPARE_VIEW));
        let opened = workbench_model::ViewHost::compare(self, input, title);
        if let Some(old) = self.file_work.beside_compare.take().filter(|old| *old != path)
            && let Some(i) = self.tabs.iter().position(|t| t.doc.path() == Some(old.as_path()))
        {
            self.close_tab(i);
        }
        if opened {
            self.file_work.beside_compare = Some(path);
        }
        // The window keeps the keyboard (↑ ↓ through its list).
        self.move_focus(Focus::Panel);
    }

    /// The right-click menu of the bottom window's view at `p` (`None`: not over one, or it
    /// has none): its rows' ids made the app's ([`TOOL_VIEW_MENU`] + the view's id). Its
    /// group becomes current and the window gets the keyboard.
    pub fn tool_view_menu_at(&mut self, p: Point) -> Option<Vec<ui_workbench::MenuEntry>> {
        if !self.tool_window_shown() {
            return None;
        }
        let g = self.tool_group_at(p)?;
        self.focus_tool_group(g);
        let viewer = self.tools.panel_viewer()?;
        let entries = viewer.context_menu(p)?;
        let on = (viewer.menu_targets(), viewer.menu_domain());
        self.move_focus(Focus::Panel);
        let entries = super::viewers::prefixed_menu(entries, TOOL_VIEW_MENU);
        Some(self.with_target_menus(entries, on))
    }

    /// Where the bottom window's current view is drawn, when it's shown (snapshots point
    /// into it).
    #[cfg(feature = "snapshot")]
    pub fn tool_view_area(&self) -> Option<Rect> {
        self.tool_window_shown().then(|| self.tool_view_bounds())
    }

    /// A row of the bottom view's menu chosen: sent to the view, what it asks done.
    pub fn run_tool_view_menu(&mut self, text: &mut TextSystem, id: &str) -> bool {
        let used = self.tools.panel_viewer().is_some_and(|v| v.command(id));
        if let Some(action) = self.tools.panel_viewer().and_then(|v| v.take_action()) {
            match self.panel_action(text, action) {
                MouseResult::None | MouseResult::Redraw => {}
                request => self.actions.request = Some(request),
            }
        }
        // A row that opens another menu under the view's button.
        self.open_asked_tool_view_menu();
        used
    }
}
