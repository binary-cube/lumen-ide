//! The data view as a viewer.

use super::*;
#[cfg(feature = "snapshot")]
use kernel::sync::Locked;
use ui_components::Pointing;
use ui_components::TextEditing as _;
mod capabilities;

impl Viewer for DataView {
    fn text_editing(&self) -> Option<&dyn ui_components::TextEditing> {
        Some(self)
    }

    fn text_editing_mut(&mut self) -> Option<&mut dyn ui_components::TextEditing> {
        Some(self)
    }

    fn set_data(&mut self, data: &dyn std::any::Any) {
        if let Some(restored) = data.downcast_ref::<Restored>() {
            self.project = restored.id;
        } else if let Some(workbench_model::LoadedData(loaded)) = data.downcast_ref() {
            self.offered_panes = ui_components::result_pane::by_id(loaded.all());
            self.drivers = database::Drivers::of(loaded);
            self.value_editors = ui_components::data_grid::ValueEditors::of(loaded);
            if let Some(grid) = &mut self.grid {
                grid.set_value_editors(self.value_editors.clone());
            }
        } else if let Some(sizes) = data.downcast_ref::<workbench_model::LayoutSizes>() {
            // As wide as it was last dragged in the project.
            if let Some(width) = sizes.get(LIST_SIZE) {
                self.list_width = width.clamp(LIST_MIN, LIST_MAX);
            }
            self.sizes = Some(sizes.clone());
        } else if let Some(asked) = data.downcast_ref::<FileTable>() {
            self.show_asked(asked);
        } else if let Some(asked) = data.downcast_ref::<OpenSource>() {
            // Another source than the one shown (a tab of the same name): started again.
            if self.source_id().is_some_and(|id| id != asked.source) {
                self.keep_layout();
                self.data.send(TableMessage::Close);
                self.data.drain();
                self.grid = None;
                self.selected = None;
            }
            self.project = Some(asked.project);
            self.source = Some((asked.source, asked.name.clone()));
            if let Some(table) = &asked.table {
                self.show_table(table.clone());
            }
            if asked.structure {
                self.tab = Tab::Structure;
                self.point_at(asked.column.clone());
            }
            self.filter_to(asked.filter.clone());
        }
    }

    fn paint(&mut self, mut ctx: ViewerPaint<'_>) {
        self.waker.set(ctx.waker.as_ref());
        self.start();
        self.hits.clear();
        self.tips.clear();
        self.paint_view(ctx.lend());
        let frames = ui_components::Frames { loading: self.loading(), ..Default::default() };
        frames.ask(ctx.scene, "database-data");
    }

    fn poll(&mut self) -> bool {
        let mut changed = self.take_replies();
        changed |= self.follow_settings();
        changed |= self.take_answer();
        changed |= self.take_schema_answer();
        // The text has unsaved changes: the data can't be edited (they'd write over
        // each other).
        let blocked = (self.files.text && self.unsaved).then(|| i18n::t("database.ro_unsaved"));
        if let Some(grid) = &mut self.grid {
            grid.source_mut().block(blocked);
            changed |= grid.poll();
        }
        changed |= self.follow_grid_total();
        changed |= self.apply_pending_where();
        self.take_source_events();
        changed |= self.take_outcome();
        changed |= self.follow_export();
        changed |= self.follow_panes();
        self.follow_layout();
        changed
    }

    fn beside_text(&self) -> Option<&dyn ui_components::BesideText> {
        Some(self)
    }

    fn beside_text_mut(&mut self) -> Option<&mut dyn ui_components::BesideText> {
        Some(self)
    }

    fn click(&mut self, p: Point) -> Option<ViewerAction> {
        self.pointer_down(p, 1, PressMods::default())
    }

    fn drag(&mut self, p: Point) -> bool {
        if let Some(moved) = self.panes.as_mut().and_then(|panes| {
            let whole = panes.whole;
            panes.host.drag(p, whole)
        }) {
            return moved;
        }
        let Some((part, moved)) = self.with_controls(|c, parts| c.drag(parts, p)) else {
            return false;
        };
        if part == SPLITTER
            && let Some(x) = self.split_at
        {
            let left = self.list_area.min_x();
            let width = (x - left) / self.scale().max(0.01);
            self.list_width = width.clamp(LIST_MIN, LIST_MAX).round();
            // The project's: its next data views (and its next session) as wide.
            if let Some(sizes) = &self.sizes {
                sizes.set(LIST_SIZE, self.list_width);
            }
        }
        moved
    }

    fn release(&mut self) -> bool {
        if let Some(changed) = self.panes.as_mut().and_then(|panes| panes.host.release()) {
            return changed;
        }
        let released =
            self.with_controls(|c, parts| c.release(parts)).is_some_and(|(_, changed)| changed);
        // A column resized or moved: its layout kept.
        self.follow_layout();
        released
    }

    fn hover(&mut self, p: Point) -> bool {
        let hover = self.hit(p);
        let mut changed = hover != self.hover;
        // A table under the mouse: counted exactly (unless huge), its estimate until then.
        if changed && let Some(Hit::Table(i)) = hover {
            self.data.send(TableMessage::Want(i));
            self.data.drain();
        }
        self.hover = hover;
        changed |= self.panes.as_mut().is_some_and(|panes| panes.host.hover(p));
        changed |= self.with_controls(|c, parts| c.hover(parts, Some(p)));
        changed
    }

    fn scroll(&mut self, dx: f32, dy: f32) -> bool {
        if self.panes.as_mut().is_some_and(|panes| panes.host.scroll(dx, dy)) {
            return true;
        }
        // The part under the mouse (the tables' list, even at its ends: never through to
        // the grid; the grid).
        let over = self.with_controls(|c, parts| {
            c.scroll_hovered(parts, (dx, dy)).is_some() || c.hovered() == Some(LIST)
        });
        if over {
            return true;
        }
        // Elsewhere: the tab's body (the structure, the grid).
        if self.tab == Tab::Structure {
            self.structure_scroll = (self.structure_scroll + dy).max(0.0);
            return true;
        }
        self.with_controls(|c, parts| c.scroll_focused(parts, (dx, dy))).is_some()
    }

    /// A character typed on the grid (no field has the keys): the cell's editor starts.
    /// The grid's control has no `char_key`: its typing starts here.
    fn key(&mut self, c: char) -> bool {
        if self.pane_captures() {
            return self.text_input(&c.to_string());
        }
        self.tab == Tab::Data && self.grid.as_mut().is_some_and(|g| g.type_char(c))
    }

    /// The table its menu was opened on: its database's, by its qualified name (plan 108).
    fn menu_targets(&self) -> Vec<workbench_model::Target> {
        let tables = self.data.model().tables.get();
        let table = self.menu_on.and_then(|i| tables.get(i));
        let target = |t: &database::TableInfo| {
            workbench_model::Target::thing(crate::TABLE, self.path.clone(), t.table.to_string())
        };
        table.map(target).into_iter().collect()
    }

    /// The databases': its own menu isn't offered again under its rows.
    fn menu_domain(&self) -> Option<&'static str> {
        Some(crate::views::window::TOOL)
    }

    fn context_menu(&mut self, p: Point) -> Option<Vec<ViewMenuEntry>> {
        self.menu_on = None;
        match self.hit(p) {
            Some(Hit::Table(i)) => {
                self.menu_on = Some(i);
                return self.list_menu(Some(i));
            }
            Some(Hit::Row(part, i)) => return self.row_menu(part, i),
            _ => {}
        }
        if self.list_area.contains(p) {
            return self.list_menu(None);
        }
        let (_, mut entries) = self.with_controls(|c, parts| c.menu(parts, p))?;
        // On the rows: a pane drawn from the selection, from all of them again, closed.
        if self.tab == Tab::Data
            && let (Some(panes), Some(grid)) = (&self.panes, &self.grid)
            && !panes.host.over(p)
        {
            entries.extend(panes.host.menu(grid.has_picked()));
        }
        // A key's cell (the engine's, or one accepted in the relations diagram): its row.
        if self.reference().is_some() {
            entries.push(ViewMenuEntry::Separator);
            entries.push(
                ViewMenuEntry::item("goto-ref", i18n::t("database.goto_reference"))
                    .with_icon("link"),
            );
        }
        Some(entries)
    }

    fn command(&mut self, id: &str) -> bool {
        // A pane's row of the right-click menu (the selection taken only when it's asked).
        if id.starts_with(ui_components::result_pane::PANE_MENU)
            && let Some(panes) = &mut self.panes
        {
            let grid = &self.grid;
            let picked = || {
                let picked = grid.as_ref()?.picked()?;
                Some(Arc::new(picked) as ui_components::result_pane::Lent)
            };
            return panes.host.menu_command(id, picked);
        }
        let used = match id {
            "find" if self.tab == Tab::Data => self.grid.as_mut().is_some_and(|g| {
                g.open_find();
                true
            }),
            "refresh" => {
                self.reload();
                true
            }
            "submit" => self.grid.as_mut().is_some_and(DataGrid::submit),
            // The text field having the keys (⌘A, ⌘Z, ⇧⌘Z, ⌘X): its own.
            "select_all" if self.tab == Tab::Data => {
                self.grid.as_mut().is_some_and(DataGrid::select_all)
            }
            "undo" | "redo" if self.tab == Tab::Data => {
                self.grid.as_mut().is_some_and(|g| g.undo(id == "redo"))
            }
            "cut" if self.tab == Tab::Data => {
                self.grid.as_mut().is_some_and(|g| g.wants_text() && g.cut().is_some())
            }
            "goto-ref" => self.go_to_reference(),
            "console" => self.console(None, false),
            "new-console" => self.console(None, true),
            id if id.starts_with("console:") => {
                let at = id["console:".len()..].parse().ok();
                self.console(at, false)
            }
            "diagram" => self.show_diagram(None),
            id if id.starts_with("diagram:") => {
                let at = id["diagram:".len()..].parse().ok();
                self.show_diagram(at)
            }
            id if id.starts_with("schema:") => self.schema_command(&id["schema:".len()..]),
            // A snapshot: an export of the table shown, midway (`rows` of the total).
            #[cfg(feature = "snapshot")]
            id if id.starts_with("snapshot-export:") => {
                let rows = id["snapshot-export:".len()..].parse().unwrap_or(0);
                self.hold_export(rows)
            }
            // A snapshot: where a toolbar's button is (its middle), to rest the mouse on it.
            #[cfg(feature = "snapshot")]
            id if id.starts_with("snapshot-point:") => {
                let tool = match &id["snapshot-point:".len()..] {
                    "delete" => Tool::Delete,
                    "refresh" => Tool::Refresh,
                    _ => Tool::More,
                };
                let area = self
                    .grid
                    .as_ref()
                    .and_then(|g| g.tool_area(tool).or_else(|| g.tool_area(Tool::More)));
                *SNAPSHOT_POINT.locked() = area.map(|r| {
                    Point::new(r.min_x() + r.size.width / 2.0, r.min_y() + r.size.height / 2.0)
                });
                area.is_some()
            }
            "export-cancel" => self.export.as_ref().is_some_and(|e| {
                e.cancel();
                true
            }),
            id if id.starts_with("picked-save:") && self.pane_saving => {
                self.pane_saving = false;
                if matches!(
                    self.action,
                    Some(ViewerAction::Request(AppRequest::PickSavePath { .. }))
                ) {
                    self.action = None;
                }
                self.panes.as_mut().is_some_and(|panes| panes.host.command(id))
            }
            id if id.starts_with("picked-save:") => match self.export_format.take() {
                Some(chosen) => {
                    // Chosen (a snapshot gives it directly): the dialog isn't asked again.
                    if matches!(
                        self.action,
                        Some(ViewerAction::Request(AppRequest::PickSavePath { .. }))
                    ) {
                        self.action = None;
                    }
                    let path = PathBuf::from(&id["picked-save:".len()..]);
                    let format =
                        crate::export::format_of(&path, self.project, &chosen).unwrap_or(chosen);
                    self.start_export(format, crate::export::Target::File(path));
                    true
                }
                None => false,
            },
            "data" => {
                self.tab = Tab::Data;
                true
            }
            "structure" => {
                self.tab = Tab::Structure;
                true
            }
            id if id.starts_with("table:") => {
                let name = &id["table:".len()..];
                match self.data.model().tables.get().iter().position(|t| t.table.name == name) {
                    Some(i) => {
                        self.select(i);
                        true
                    }
                    None => false,
                }
            }
            id if id.starts_with(MENU_PREFIX) || id == "transpose" => {
                self.grid.as_mut().is_some_and(|g| g.command(id))
            }
            _ => false,
        };
        self.take_grid_action();
        self.follow_layout();
        used
    }

    /// The menu its grid's toolbar asked for ("…", the page sizes): the app shows it.
    fn take_menu(&mut self) -> Option<(kernel::Rect, Vec<ViewMenuEntry>)> {
        self.grid.as_mut().and_then(DataGrid::take_menu)
    }

    fn take_action(&mut self) -> Option<ViewerAction> {
        self.action.take()
    }

    fn take_notifications(&mut self) -> Vec<Notification> {
        std::mem::take(&mut self.told)
    }

    fn in_tab(&self) -> Option<&dyn ui_components::InTab> {
        Some(self)
    }

    fn in_tab_mut(&mut self) -> Option<&mut dyn ui_components::InTab> {
        Some(self)
    }

    fn file_view(&self) -> Option<&dyn ui_components::FileView> {
        Some(self)
    }

    fn file_view_mut(&mut self) -> Option<&mut dyn ui_components::FileView> {
        Some(self)
    }

    fn upkeep(&self) -> Option<&dyn ui_components::Upkeep> {
        Some(self)
    }

    fn upkeep_mut(&mut self) -> Option<&mut dyn ui_components::Upkeep> {
        Some(self)
    }

    fn selecting(&self) -> Option<&dyn ui_components::Selecting> {
        Some(self)
    }

    fn selecting_mut(&mut self) -> Option<&mut dyn ui_components::Selecting> {
        Some(self)
    }

    fn pointing(&self) -> Option<&dyn ui_components::Pointing> {
        Some(self)
    }

    fn pointing_mut(&mut self) -> Option<&mut dyn ui_components::Pointing> {
        Some(self)
    }
}

/// The splitter's, the tables' list's and the grid's places among the view's parts.
const SPLITTER: usize = 0;
const LIST: usize = 1;
const GRID: usize = 3;

impl DataView {
    /// Its parts (the splitter, the tables' list and its scrollbar, the structure's
    /// scrollbar while its tab is shown, the grid while the data's is), the topmost first,
    /// with their state of use. The grid has the keys, the text and the wheel without a
    /// press (the tab's body): it's given the focus whenever it's shown, and a press on
    /// the rest keeps it there.
    fn with_controls<R>(
        &mut self,
        f: impl FnOnce(&mut Controls, &mut [&mut dyn Control]) -> R,
    ) -> R {
        let data = self.tab == Tab::Data;
        let has_grid = data && self.grid.is_some();
        let mut splitter = Divider { splitter: &mut self.splitter, at: &mut self.split_at };
        let mut list = Scrolled {
            bar: &mut self.list_bar,
            offset: &mut self.list_scroll,
            area: self.list_area,
            max: self.list_max,
        };
        let mut bar = Thumb { bar: &mut self.structure_bar, offset: &mut self.structure_scroll };
        let mut structure = Shown { part: &mut bar, shown: !data };
        let mut none = Absent;
        let grid: &mut dyn Control = match &mut self.grid {
            Some(grid) => grid,
            None => &mut none,
        };
        let mut grid = Shown { part: grid, shown: data };
        let mut parts: [&mut dyn Control; 4] =
            [&mut splitter, &mut list, &mut structure, &mut grid];
        if has_grid {
            self.controls.focus(&mut parts, Some(GRID));
        }
        f(&mut self.controls, &mut parts)
    }

    /// Its part at `i`, read-only (the copy's selection asked from `&self`): the grid
    /// while the data's tab is shown.
    fn part(&self, i: usize) -> Option<&dyn Control> {
        let grid = self.grid.as_ref().filter(|_| i == GRID && self.tab == Tab::Data)?;
        Some(grid as &dyn Control)
    }
}
