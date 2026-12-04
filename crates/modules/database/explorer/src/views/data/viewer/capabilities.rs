//! What this view does beyond what every view does: its answers as a tab, a modal, a
//! file's view, under the mouse, its selection, its costs (`ui_components`' capabilities).

use super::*;

impl ui_components::Pointing for DataView {
    fn pointer_down(&mut self, p: Point, clicks: u32, mods: PressMods) -> Option<ViewerAction> {
        // The pane under the grid (its divider, its own).
        if self.tab == Tab::Data
            && let Some(panes) = &mut self.panes
            && panes.host.over(p)
        {
            panes.host.press(p, clicks);
            return None;
        }
        // The splitter, the tables' or the structure's scrollbar (when shown), the grid (⇧ / ⌘
        // extend its choice).
        match self.with_controls(|c, parts| c.press_with(parts, (p, clicks, mods))) {
            Some((GRID, _)) => {
                self.take_grid_action();
                return self.action.take();
            }
            Some(_) => return None,
            None => {}
        }
        match self.hit(p) {
            Some(Hit::Table(i)) => {
                self.select(i);
                return None;
            }
            Some(Hit::Tab(tab)) => {
                self.tab = tab;
                return None;
            }
            Some(Hit::ExportCancel) => {
                if let Some(export) = &self.export {
                    export.cancel();
                }
                return None;
            }
            Some(Hit::Add(part)) => {
                let command = match part {
                    structure::Part::Columns => "add-column",
                    structure::Part::Indexes => "create-index",
                    structure::Part::Keys => "add-key",
                };
                self.schema_command(command);
                return self.action.take();
            }
            // A column double-clicked: changed.
            Some(Hit::Row(structure::Part::Columns, i)) if clicks == 2 => {
                let name = self
                    .grid
                    .as_ref()
                    .and_then(|g| g.source().structure()?.columns.get(i).map(|c| c.name.clone()));
                let can = self.schema_changes();
                if let Some(name) = name
                    && (can.alter_columns || can.renames)
                {
                    self.schema_command(&format!("alter-column:{name}"));
                }
                return self.action.take();
            }
            Some(Hit::Row(..)) => return None,
            Some(Hit::Console) => {
                self.console(None, false);
                return self.action.take();
            }
            Some(Hit::Pane(i)) => {
                if let Some(panes) = &mut self.panes {
                    panes.host.toggle(i);
                }
                return None;
            }
            None => {}
        }
        self.action.take()
    }

    /// Its hover says when what it shows changed.
    fn hover_tells_changes(&self) -> bool {
        true
    }

    fn tooltip_at(&self, p: Point) -> Option<ui_components::Tip> {
        use ui_components::Tip;
        if let Some((r, label)) = self.tips.iter().rev().find(|(r, _)| r.contains(p)) {
            return Some(Tip::new(*r, label.clone()));
        }
        let found = self.hits.iter().rev().find(|(r, _)| r.contains(p));
        if let Some(&(r, hit)) = found {
            return match hit {
                Hit::Tab(tab) => Some(Tip::new(
                    r,
                    i18n::t(match tab {
                        Tab::Data => "database.tip_tab_data",
                        Tab::Structure => "database.tip_tab_structure",
                    }),
                )),
                Hit::Pane(i) => self.panes.as_ref()?.host.button_tip(i, r),
                Hit::Console => {
                    Some(Tip::new(r, i18n::t("datasources.tooltip_console")).with_shortcut(
                        ui_components::shortcuts::label(database::console::JUMP_COMMAND),
                    ))
                }
                Hit::Table(i) => {
                    let info = self.data.model().tables.get().get(i)?;
                    let kind = i18n::t(if info.kind == TableKind::View {
                        "database.kind_view"
                    } else {
                        "database.kind_table"
                    });
                    let label = match self.data.model().counts.get().get(i) {
                        Some(c) => i18n::tr!(
                            if c.exact {
                                "database.tip_table_rows"
                            } else {
                                "database.tip_table_rows_estimate"
                            },
                            table = info.table.to_string(),
                            kind = kind,
                            count = c.rows,
                            rows = ui_components::data_grid::grouped(c.rows)
                        ),
                        None => i18n::tr!(
                            "database.tip_table",
                            table = info.table.to_string(),
                            kind = kind
                        ),
                    };
                    Some(Tip::new(r, label))
                }
                _ => None,
            };
        }
        if let Some(panes) = self.panes.as_ref().filter(|panes| panes.host.over(p)) {
            return panes.host.tooltip(p);
        }
        // The grid's.
        self.controls.tooltip_at(p)
    }

    fn cursor_at(&self, p: Point) -> Option<ViewerCursor> {
        if let Some(panes) = self.panes.as_ref().filter(|panes| panes.host.over(p)) {
            return panes.host.cursor(p);
        }
        // Its parts' (the splitter's over the list's edge, the grid's).
        if let Some(cursor) = self.controls.cursor_at(p) {
            return Some(cursor);
        }
        self.hit(p).map(|_| ViewerCursor::Pointer)
    }
}

impl ui_components::Selecting for DataView {
    fn select_all(&mut self) -> bool {
        self.tab == Tab::Data && self.grid.as_mut().is_some_and(DataGrid::select_all)
    }

    fn selected_text(&self) -> Option<String> {
        self.controls.selected_text_with(|i| self.part(i))
    }
}

impl ui_components::Upkeep for DataView {
    fn memory(&self) -> ViewMemory {
        let ram = self.grid.as_ref().map_or(0, |g| g.source().memory());
        ViewMemory { ram: ram as u64, gpu: 0 }
    }

    fn is_loading(&self) -> bool {
        self.tables_loading()
            || self.grid.as_ref().is_some_and(DataGrid::is_loading)
            || self.panes.as_ref().is_some_and(|panes| panes.host.busy())
    }

    fn working(&self) -> bool {
        self.is_loading() || self.export.is_some()
    }

    fn is_animating(&self) -> bool {
        self.controls.is_animating()
            || self.panes.as_ref().is_some_and(|panes| panes.host.animating())
    }

    /// Its parts fading (the scrollbars): a frame when they next change.
    fn frame_deadline(&self) -> Option<std::time::Instant> {
        self.controls.next_frame()
    }

    fn purge(&mut self) {
        // The rows kept go: what's in view is read again.
        if let Some(grid) = &mut self.grid {
            grid.refresh();
        }
        // Which file each path names is looked up again (a link may point elsewhere now).
        if let Some(open) = self.data.model().opened() {
            open.sessions.identities().clear();
        }
    }
}

impl ui_components::FileView for DataView {
    fn moved(&mut self, path: &Path) {
        // A configured source's view has no file of its own.
        if self.file().is_none() {
            return;
        }
        let old = std::mem::replace(&mut self.path, path.to_path_buf());
        // Its session opens again at the new path (the sessions follow it: the project's
        // heard it on its bus, a view's own are told here), everything read again from
        // there; the disk's changes are those of the new file.
        let wake = self.wake();
        if let Some(sessions) = self.data.model().opened().map(|open| Arc::clone(&open.sessions)) {
            sessions.file_moved(&old, path);
            let watch = watch_file((&sessions, path), (self.data.inbox(), &wake));
            self.data.send(TableMessage::Moved(path.to_path_buf(), watch));
            self.data.drain();
        }
        self.reload();
    }

    fn opens_alone(&self) -> bool {
        self.files.text
    }

    fn reads_file(&self) -> bool {
        self.files.text
    }

    fn set_unsaved(&mut self, unsaved: bool) {
        self.unsaved = unsaved;
    }
}

impl ui_components::InTab for DataView {
    /// Its source's color (its own, else its folder's); none for a file shown by itself
    /// (no source kept for it).
    fn accent(&self, palette: &ui_components::Palette) -> Option<kernel::Rgba> {
        let open = self.data.model().opened()?;
        let sessions = &open.sessions;
        let color = self.color.get(sessions.catalog(), |catalog| {
            let id = match &self.source {
                Some((id, _)) => *id,
                // A file: the source kept for it, if there's one.
                None => catalog.source_of_file(sessions.root(), &self.path)?.id,
            };
            catalog.color_of(id)
        })?;
        ui_components::tag_colors::named(&color.name(), palette)
    }

    fn status(&self) -> Option<String> {
        let info = self.table()?;
        let rows = self.grid.as_ref().and_then(|g| g.source().total().known());
        Some(match rows {
            Some(n) => i18n::tr!("database.status", table = info.table.to_string(), count = n),
            None => info.table.to_string(),
        })
    }
}

impl ui_components::TextEditing for DataView {
    fn wants_text(&self) -> bool {
        self.tab == Tab::Data
            && (self.pane_captures() || self.grid.as_ref().is_some_and(DataGrid::wants_text))
    }

    fn text_input(&mut self, text: &str) -> bool {
        if self.pane_captures() {
            return self.panes.as_mut().is_some_and(|panes| panes.host.text(text));
        }
        self.with_controls(|c, parts| c.text(parts, text)).is_some()
    }

    fn edit_key(&mut self, key: ViewerKey) -> bool {
        self.edit_key_with(key, KeyReach::default())
    }

    fn edit_key_with(&mut self, key: ViewerKey, reach: KeyReach) -> bool {
        if self.tab != Tab::Data {
            return false;
        }
        if self.pane_captures() {
            return self.panes.as_mut().is_some_and(|panes| panes.host.key(key, reach));
        }
        self.with_controls(|c, parts| c.key(parts, key, reach)).is_some()
    }
}

/// The grid beside a CSV's text takes the keys once clicked.
impl ui_components::BesideText for DataView {
    fn keys_in_split(&self) -> bool {
        true
    }
}
