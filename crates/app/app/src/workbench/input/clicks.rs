//! A press in the window: its overlays, its chrome, the editor.

use super::*;

impl Workbench {
    /// A click on the empty screen, the top / status bar (no overlay is open). `None`: not handled here.
    pub(super) fn click_overlays(
        &mut self,
        _text: &mut TextSystem,
        p: Point,
        clicks: u32,
    ) -> Option<MouseResult> {
        // The hidden top bar, come over the content (full screen): its buttons first.
        if self.chrome.top_bar_hides()
            && let Some(result) = self.click_top_bar(p, clicks)
        {
            return Some(result);
        }
        // The empty screen: a click there gives it the keyboard (its search field), taking it
        // from the project panel's file search.
        if self.home_visible() && self.editor_area.contains(p) {
            self.move_focus(Focus::Editor);
            if let Some(action) = self.home.picker.hit(p) {
                return Some(self.picker_action(action, false));
            }
            // A press on a project or a group: a click or a drag, known on release.
            if self.home.picker.pressed() {
                return Some(MouseResult::StartDrag);
            }
            return Some(MouseResult::Redraw);
        }
        if let Some(result) = self.click_top_bar(p, clicks) {
            return Some(result);
        }
        if let Some(action) = self.status.hit(p) {
            // The `…`: what didn't fit, as rows doing what they do in the bar.
            // The resources: pinned (their pills in the editor's corner) or unpinned, as
            // their window's pin does.
            // A double click's second press does nothing more (pinned, not pinned and
            // unpinned again).
            if action == super::status::RESOURCES {
                if clicks < 2 {
                    self.toggle_resources_pin();
                }
                return Some(MouseResult::Redraw);
            }
            if action == super::status::FILE_DETAILS {
                self.click_status_popover(action);
                return Some(MouseResult::Redraw);
            }
            if action == ui_workbench::STATUS_MORE {
                self.open_status_more();
                return Some(MouseResult::Redraw);
            }
            return Some(MouseResult::Command(action));
        }
        None
    }

    /// A click on the parts around the editor: split dividers, color swatches, breadcrumbs,
    /// side panel, terminal, tool strips, project panel, tabs. `None`: not handled here.
    pub(super) fn click_chrome(
        &mut self,
        text: &mut TextSystem,
        (p, clicks, mods): (Point, u32, ui_workbench::PressMods),
    ) -> Option<MouseResult> {
        // The separator between groups: resizing by dragging.
        if self.editors.split.begin_drag(p).is_some() {
            return Some(MouseResult::StartDrag);
        }
        // Click in another editor group: it becomes the current group, then the click continues.
        self.focus_group_at(p);
        if self.open_color_picker_at(p) {
            return Some(MouseResult::Redraw);
        }
        if let Some(i) = self.breadcrumbs.hit(p) {
            match self.crumbs.value().and_then(|(_, targets)| targets.get(i).copied().flatten()) {
                Some(offset) => {
                    self.reveal_offset(text, offset);
                }
                None => {
                    self.reveal_in_project(self.active);
                }
            }
            return Some(MouseResult::Redraw);
        }
        if let Some(side) = self.tools.side_at(p) {
            // Its header's buttons (when the app draws its header).
            if side.header.contains(p) {
                let hit = side.header.hit_rect(p);
                let tool = side.id;
                // A bottom panel's size and hide buttons (the app's own).
                use super::tools::windows::BottomSize;
                match hit.map(|(_, id)| id) {
                    Some(super::window::menu::WINDOW_MORE) => {
                        if let Some((at, _)) = hit {
                            self.open_window_menu(tool, at);
                        }
                        return Some(MouseResult::Redraw);
                    }
                    Some(tools::side_panel::BOTTOM_HIDE) => {
                        self.close_side_panel(tool);
                        self.layout();
                        return Some(MouseResult::Redraw);
                    }
                    Some(tools::side_panel::BOTTOM_HALF) => {
                        self.toggle_bottom_size(BottomSize::Half);
                        return Some(MouseResult::Redraw);
                    }
                    Some(tools::side_panel::BOTTOM_FULL) => {
                        self.toggle_bottom_size(BottomSize::Full);
                        return Some(MouseResult::Redraw);
                    }
                    _ => {}
                }
                let before = side.panel.wants_text();
                let action = hit.and_then(|(_, id)| side.panel.header_action(id));
                // A button that started a name to type (a new item named in its row): the
                // keyboard goes to the panel, never left with the editor. A panel already
                // waiting for text before the click (a search left open) keeps it where it is.
                let (naming, dock) = (!before && side.panel.wants_text(), side.dock);
                if naming {
                    self.move_focus(Focus::Side(dock));
                }
                match action {
                    // Its own menu, under the button.
                    Some(ui_workbench::ToolPanelAction::Menu(entries)) => {
                        if let Some((rect, _)) = hit {
                            self.open_panel_menu(
                                tool,
                                entries,
                                crate::workbench::viewers::menu_under(rect, self.scale),
                            );
                        }
                    }
                    Some(action) => self.side_action(text, action),
                    None => {}
                }
                return Some(MouseResult::Redraw);
            }
            side.dragging = true;
            // A left one (in the project panel's place) or one that takes text gets the keyboard.
            let dock = side.dock;
            if dock == ui_workbench::Dock::Left
                || side.panel.wants_text()
                || side.panel.takes_keys()
            {
                self.move_focus(Focus::Side(dock));
            }
            if let Some(action) =
                self.tools.side_at(p).and_then(|s| s.panel.press_with(p, clicks, mods))
            {
                let focus = self.focus;
                self.side_action(text, action);
                // A file opened from its rows: the keyboard stays with it (as it was).
                let keeps = self.tools.side_at(p).is_some_and(|s| s.panel.keeps_keyboard());
                if keeps && focus == Focus::Side(dock) {
                    self.move_focus(focus);
                }
            }
            return Some(MouseResult::Redraw);
        }
        // A dock's separator: dragged, or back to its default size (a double click).
        if let Some(result) = self.press_divider(p, clicks) {
            return Some(result);
        }
        if let Some((_, id)) = self.tools.strip.hit_rect(p) {
            // A registered button on the left: its window at the bottom shown / hidden, or —
            // none yet, or the app's own — its command (Git's log, the project panel).
            let id = id.to_owned();
            if self.toggle_tool_window(&id) {
                return Some(MouseResult::Redraw);
            }
            if let Some(command) = self.tool_command(&id) {
                self.run_tool_command(command);
                return Some(match self.request.take() {
                    Some(request) => request,
                    None => MouseResult::Redraw,
                });
            }
        }
        if let Some(id) = self.tools.strip.hit(p).or_else(|| self.tools.right_strip.hit(p)) {
            return Some(self.tool_button(id));
        }

        if let Some(hit) = self.tab_bar.hit(p) {
            return Some(match hit {
                TabHit::Activate(i) => {
                    self.activate(i);
                    // A double click on a provisional tab keeps it (plan 117).
                    if clicks >= 2 {
                        self.keep_tab(i);
                    }
                    // The tab can be dragged (into another group or to another position).
                    self.editors.tab_press = Some((i, p));
                    MouseResult::StartDrag
                }
                TabHit::Close(i) => MouseResult::CloseTab(i),
                TabHit::Maximize => {
                    self.toggle_editor_full(true, true);
                    MouseResult::Redraw
                }
                TabHit::MoreLeft | TabHit::MoreRight => {
                    self.tab_bar.page(hit == TabHit::MoreRight);
                    MouseResult::Redraw
                }
                TabHit::Back | TabHit::Forward => {
                    let target = if hit == TabHit::Forward {
                        self.active + 1
                    } else {
                        self.active.wrapping_sub(1)
                    };
                    if target < self.tabs.len() {
                        self.activate(target);
                        MouseResult::Redraw
                    } else {
                        MouseResult::None
                    }
                }
            });
        }
        None
    }

    /// A click in the active tab: its viewer, its find bar, the editor (selection, folds,
    /// markers).
    pub(super) fn click_editor(
        &mut self,
        text: &mut TextSystem,
        (p, clicks): (Point, u32),
        (shift, alt, primary): (bool, bool, bool),
    ) -> MouseResult {
        // A module's bar above the text (a console's Run, Stop…).
        if let Some(result) = self.click_toolbar(text, p) {
            return result;
        }
        // The separator between a preview's halves: over both of them.
        if let Some(result) = self.press_preview_split(p, clicks) {
            return result;
        }
        // A module's corner button for the file: its row run (a browser), its menu under it
        // (its list prepared first: what its rows show asked of the host), or its command.
        if let Some(hit) = self.corner_at(p) {
            if let (Some(row), Some(list)) = (&hit.row, &hit.corner.rows) {
                list.run(self, &row.argument);
                return MouseResult::Redraw;
            }
            let Some(list) = hit.corner.menu.clone() else {
                return MouseResult::Command(hit.corner.command.0);
            };
            list.prepare(self);
            self.open_corner_menu(&hit.corner, hit.rect);
            return MouseResult::Redraw;
        }
        let Some(tab) = self.tabs.get_mut(self.active) else { return MouseResult::None };
        // The viewer: the Editor / Split / Preview switcher, then its clicks (links).
        if let Some(v) = &mut tab.viewer {
            // One of the view's own corner buttons: its command first (a view may ask the host
            // for what its menu lists), what it asks done; then, for one with a menu, its rows
            // under it.
            if let Some((rect, item)) = v.corner.iter().find(|(r, _)| r.contains(p)).cloned() {
                v.viewer.command(item.id);
                self.take_viewer_action(text);
                if item.button.menu {
                    let entries = self
                        .tabs
                        .get(self.active)
                        .and_then(|t| t.viewer.as_ref())
                        .and_then(|v| v.viewer.in_tab())
                        .map(|t| t.corner_menu(item.id))
                        .unwrap_or_default();
                    let entries = super::super::viewers::view_menu_entries(entries);
                    let at = super::super::viewers::menu_under(rect, self.scale);
                    self.open_context_menu(entries, at);
                }
                return MouseResult::Redraw;
            }
            if let Some(&(_, mode)) = v.toggles.iter().find(|(r, _)| r.contains(p)) {
                v.mode = mode;
                tab.sync_bounds(self.editor_area, self.scale);
                return MouseResult::Redraw;
            }
            // Split: the half clicked has the keys.
            v.keys = v.viewer_visible() && v.bounds.contains(p);
            if v.viewer_visible() && v.bounds.contains(p) {
                Self::focus_to(&mut self.focus, &mut self.focus_moves, Focus::Editor);
                let mods = ui_workbench::PressMods { shift, primary, alt };
                let action = v.viewer.pointer_down(p, clicks, mods);
                // A menu of a button of its own: opened under it, nothing else done but
                // the press's release, which the view still gets.
                if self.open_asked_view_menu() {
                    self.viewer_drag = true;
                    return MouseResult::Redraw;
                }
                return match action {
                    Some(action) => self.viewer_action(text, action),
                    // No action: a drag may start (e.g. panning the canvas).
                    None => {
                        self.viewer_drag = true;
                        MouseResult::StartDrag
                    }
                };
            }
        }
        if tab.find_open && tab.find_bar.contains(p) {
            if let Some(hit) = tab.find_bar.press(p, clicks) {
                self.find_hit(text, hit);
            }
            // A field pressed holds the pointer: a drag selects in it.
            let held = self.tabs.get(self.active).is_some_and(|t| t.find_bar.held());
            return if held { MouseResult::StartDrag } else { MouseResult::Redraw };
        }
        // On the right lane's thumb: held, a mark under it taken on letting go (unmoved).
        if tab.view.on_lane_thumb(p, &tab.doc, &tab.folds)
            && tab.view.scrollbar_press(p, &tab.doc, &tab.folds)
        {
            return MouseResult::StartDrag;
        }
        // Click on an error marker (the strip on the right): the cursor goes to the error.
        if let Some(offset) = tab.view.error_mark_at(p) {
            let offset = offset.min(tab.doc.buffer().len());
            commands::click(&mut tab.doc, (offset, false, false));
            tab.view.reveal_cursor((&tab.doc, &tab.folds), (text, &self.palette));
            self.move_focus(Focus::Editor);
            return MouseResult::Redraw;
        }
        if tab.view.scrollbar_press(p, &tab.doc, &tab.folds) {
            return MouseResult::StartDrag;
        }
        // A lens: its usages, its implementations.
        if let Some((lens, part)) = tab.view.lens_at(p) {
            self.lens_clicked(text, lens, part);
            return MouseResult::Redraw;
        }
        // The bulb: the actions at the cursor.
        if tab.view.bulb_at(p) {
            self.move_focus(Focus::Editor);
            self.show_context_actions(text);
            return MouseResult::Redraw;
        }
        if let Some(line) =
            tab.view.fold_marker_at(p, &tab.doc, &tab.folds).or_else(|| tab.view.fold_pill_at(p))
        {
            tab.toggle_fold(line);
            return MouseResult::Redraw;
        }
        // A module's statement mark (a `.http` file's ▶): its bar decides (run the request).
        if let Some(line) = tab.view.statement_mark_at(p) {
            let at = tab.doc.buffer().line_start(line as usize);
            let used = tab.toolbar.as_mut().is_some_and(|t| t.bar.mark_clicked(at));
            if used {
                self.take_toolbar_action(text);
                return MouseResult::Redraw;
            }
        }
        // An annotation (blame): its line, then what a module runs on it (git: the commit in
        // the log).
        if let Some(line) = tab.view.annotation_at(p) {
            self.goto_position(text, line as usize, 0);
            let support = Arc::clone(&self.support);
            let _ = support
                .gutter_actions
                .iter()
                .filter(|a| a.mark == workbench_model::GutterMark::Annotation)
                .any(|a| self.run_command(a.command) == Some(true));
            return MouseResult::Redraw;
        }
        // A change bar: what a module runs on it (git: its actions, revert, compare);
        // without one, what its decorator says (git: the file compared with its last commit).
        if let Some(change) = tab.view.vcs_change_at(p) {
            let line = self.change_line(change);
            if let Some(line) = line {
                self.goto_position(text, line, 0);
            }
            let support = Arc::clone(&self.support);
            let ran = support
                .gutter_actions
                .iter()
                .filter(|a| a.mark == workbench_model::GutterMark::Change)
                .any(|a| self.run_command(a.command) == Some(true));
            if !ran && let Some(line) = line {
                self.mark_clicked(line);
            }
            return MouseResult::Redraw;
        }
        if tab.view.bounds().contains(p) {
            Self::focus_to(&mut self.focus, &mut self.focus_moves, Focus::Editor);
            let offset = tab.view.offset_at(p, (&tab.doc, &tab.folds), (text, &self.palette));
            // ⌘+click (Ctrl+click): to the declaration under the mouse.
            if primary {
                commands::click(&mut tab.doc, (offset, false, false));
                // A document link under the mouse (a URL, a file in quotes): followed.
                let link = self
                    .link
                    .as_ref()
                    .filter(|l| {
                        l.tab == self.active && l.range.start <= offset && offset <= l.range.end
                    })
                    .and_then(|l| l.target.clone());
                if let Some(target) = link {
                    self.follow_link(text, target);
                    return self.take_request().unwrap_or(MouseResult::Redraw);
                }
                if !self.goto_definition(text)
                    && let Some(link) = self.document_link_at(offset)
                {
                    self.follow_link(text, link.target);
                    return self.take_request().unwrap_or(MouseResult::Redraw);
                }
                return MouseResult::Redraw;
            }
            match clicks {
                2 => {
                    let language = tab.syntax.snapshot().map_or_else(
                        || tab.syntax.language().clone(),
                        |s| s.language_at(offset).clone(),
                    );
                    let word_chars =
                        self.support.languages.get(&language).map_or("", |l| l.word_chars);
                    let origin = commands::word_range(&tab.doc, offset, word_chars);
                    commands::select_word_at(&mut tab.doc, offset, word_chars);
                    self.drag_unit = Some(DragUnit::Word { origin, word_chars });
                }
                n if n >= 3 => {
                    let origin = commands::line_range(&tab.doc, offset);
                    commands::select_line_at(&mut tab.doc, offset);
                    self.drag_unit = Some(DragUnit::Line { origin });
                }
                // ⌥ + click: adds / removes a cursor; dragged further: column selection.
                _ if alt && !shift => {
                    let anchor =
                        tab.view.column_at(p, (&tab.doc, &tab.folds), (text, &self.palette));
                    commands::toggle_cursor(&mut tab.doc, offset);
                    self.drag_unit = Some(DragUnit::Column { anchor });
                }
                _ => commands::click(&mut tab.doc, (offset, shift, alt)),
            }
            return MouseResult::StartDrag;
        }
        MouseResult::None
    }

    /// A click on the top bar. Full screen, its middle window button leaves full screen
    /// and its empty area does nothing (nothing to move or maximize).
    pub(in crate::workbench) fn click_top_bar(
        &mut self,
        p: Point,
        clicks: u32,
    ) -> Option<MouseResult> {
        let full_screen = self.chrome.full_screen;
        Some(match self.chrome.top_bar.hit(p)? {
            TopBarHit::Menu => {
                self.toggle_menu_drawer();
                MouseResult::Redraw
            }
            // A module's badge: what it runs (the project's number chosen).
            TopBarHit::Badge => match self.chrome.badge.as_ref().and_then(|b| b.command) {
                Some(command) => {
                    self.run_command(command);
                    MouseResult::Redraw
                }
                None => MouseResult::None,
            },
            // The branch: what its module runs (a list to switch it, under the button).
            TopBarHit::Branch => match self.branch_action() {
                Some(action) => {
                    self.run_command(action.command);
                    MouseResult::Redraw
                }
                None => MouseResult::None,
            },
            TopBarHit::Projects => {
                self.home.recent = self.recent_projects();
                self.sync_home_sessions();
                if self.home.projects_menu.is_open() {
                    self.home.projects_menu.close();
                } else {
                    self.home.projects_menu.open();
                }
                MouseResult::Redraw
            }
            // A registered button (search, settings): its command.
            TopBarHit::Action(id) => self.tool_button(id),
            // The window's own buttons act on their release over them (as the system's):
            // gone at the press, the window would let the release fall on what's under it.
            hit @ (TopBarHit::Minimize | TopBarHit::Maximize | TopBarHit::Close) => {
                self.chrome.top_bar.arm(Some(hit));
                MouseResult::Redraw
            }
            TopBarHit::Empty if full_screen => MouseResult::None,
            TopBarHit::Empty if clicks == 2 => MouseResult::ToggleMaximize,
            TopBarHit::Empty => MouseResult::DragWindow,
        })
    }

    /// The window's button pressed is let go without acting (the focus went, another press
    /// came). `true` if one was pressed.
    pub fn cancel_window_button(&mut self) -> bool {
        let pressed = self.chrome.top_bar.armed().is_some();
        self.chrome.top_bar.arm(None);
        pressed
    }

    /// The mouse let go at `p`: the window's button pressed acts if it's let go over it
    /// (full screen, the middle one leaves it); elsewhere nothing happens. `None`: none was
    /// pressed.
    pub fn release_window_button(&mut self, p: Point) -> Option<MouseResult> {
        let pressed = self.chrome.top_bar.armed()?;
        self.chrome.top_bar.arm(None);
        if self.chrome.top_bar.hit(p) != Some(pressed) {
            return Some(MouseResult::Redraw);
        }
        Some(match pressed {
            TopBarHit::Minimize => MouseResult::MinimizeWindow,
            TopBarHit::Maximize if self.chrome.full_screen => {
                MouseResult::Command(crate::commands::FULL_SCREEN.0)
            }
            TopBarHit::Maximize => MouseResult::ToggleMaximize,
            TopBarHit::Close => MouseResult::CloseWindow,
            _ => MouseResult::Redraw,
        })
    }

    /// A right click on the active editor's text: the cursor moves to it, unless it falls
    /// inside a selection (the menu then acts on the selection). `false` if `p` isn't on
    /// a file's editor (or something is open over it).
    pub fn editor_context_click(&mut self, text: &mut TextSystem, p: Point) -> bool {
        if self.modal_open() || !self.editor_focusable_at(p) {
            return false;
        }
        let palette = self.palette.clone();
        let Some(tab) = self.tabs.get_mut(self.active) else { return false };
        if tab.view.over_scrollbar(p) || (tab.find_open && tab.find_bar.contains(p)) {
            return false;
        }
        if let Some(v) = &mut tab.viewer {
            v.keys = false;
        }
        let offset = tab.view.offset_at(p, (&tab.doc, &tab.folds), (text, &palette));
        let inside =
            tab.doc.selections().iter().any(|s| !s.is_empty() && s.range().contains(&offset));
        if !inside {
            commands::click(&mut tab.doc, (offset, false, false));
        }
        self.move_focus(Focus::Editor);
        true
    }
}
