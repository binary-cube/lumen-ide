//! What a row does: activated, a table opened, the selection shared, a console opened, the diagram shown, a row revealed and found by its key.

use super::*;

impl DatabaseWindow {
    /// The selected row acted on (Enter, a double click): a table's data opened, a node
    /// opened or closed.
    pub(super) fn activate(&mut self, key: &NodeKey) {
        match key {
            NodeKey::Table(..) | NodeKey::Column(..) => self.open_table(key, false),
            // A source not configured yet, or refused: its settings.
            NodeKey::Status(parent)
                if matches!(**parent, NodeKey::Source(_))
                    && key
                        .source()
                        .and_then(|id| self.source(id))
                        .is_some_and(|s| s.scope.is_some()) =>
            {
                let refused = self.row(key).is_some_and(|r| r.kind == RowKind::Error);
                let focus = refused.then_some(crate::sources::Field::Password);
                self.open_sources(key.source(), None, focus);
            }
            _ if self.row(key).is_some_and(|r| r.expandable) => self.toggle(key),
            _ => {}
        }
    }

    /// Opens the table of `key` in a data view: the file's own view for a file (shown by
    /// itself), the source's otherwise; its structure if `structure`.
    pub fn open_table(&mut self, key: &NodeKey, structure: bool) {
        let (Some(id), Some(table)) = (key.source(), key.table().cloned()) else { return };
        let Some(source) = self.source(id).cloned() else { return };
        if let Some(file) = &source.file {
            let path = file.clone();
            let asked = FileTable { table, structure, column: None, filter: None };
            let open = ui_components::WithHost::once(move |host| {
                host.open_file_with(&path, &asked);
            });
            self.action = Some(ToolPanelAction::View(ViewerAction::WithHost(open)));
            return;
        }
        let Some(project) = self.project else { return };
        let open = crate::views::data::OpenSource {
            project,
            source: id,
            name: source.name,
            table: Some(table),
            structure,
            column: None,
            filter: None,
        };
        let title = open.name.clone();
        self.action = Some(ToolPanelAction::View(ViewerAction::OpenView(
            ui_components::OpenView::new(title, crate::provider::SOURCE_EXTENSION, open),
        )));
    }

    /// What's selected, told to the sessions (the consoles' commands run from the palette
    /// open the selected source's): only when it changed.
    pub(super) fn share_selection(&self) {
        let Some(sessions) = &self.sessions else { return };
        let selected = self.selected.as_ref().and_then(|key| {
            let source = key.source()?;
            let (schema, table) = match key {
                NodeKey::Schema(_, schema) => (Some(schema.clone()), None),
                NodeKey::Group(_, schema, _) => (schema.clone(), None),
                other => (other.table().and_then(|t| t.schema.clone()), other.table().cloned()),
            };
            Some(crate::sessions::Selected { source, schema, table })
        });
        if sessions.selected() != selected {
            sessions.set_selected(selected);
        }
    }

    /// A query console of `key`'s source (its schema, its table), opened by the consoles'
    /// command (`new`: a new one); no source selected: the command asks which. A source
    /// without SQL, or a file not kept as a source, is told why not.
    pub fn console(&mut self, key: Option<&NodeKey>, new: bool) {
        self.console_listed(key, new, false);
    }

    /// [`Self::console`], the source's consoles listed even when it has none ("Database
    /// Consoles…": renamed and deleted there).
    pub fn console_listed(&mut self, key: Option<&NodeKey>, new: bool, list: bool) {
        let command = |id: &str| ToolPanelAction::View(ViewerAction::RunCommand(id.to_owned()));
        let Some((id, sessions)) = key.and_then(NodeKey::source).zip(self.sessions.clone()) else {
            let id =
                if new { database::console::NEW_COMMAND } else { database::console::JUMP_COMMAND };
            self.action = Some(command(id));
            return;
        };
        let Some(source) = self.source(id).cloned() else { return };
        if !source.configured || source.scope.is_none() {
            self.notify(workbench_model::Notification::info(i18n::tr!(
                "datasources.console_keep_first",
                name = source.name.as_str()
            )));
            return;
        }
        let has_sql = sessions.driver(&source.driver).is_some_and(|d| d.dialect().is_some());
        if !has_sql {
            self.notify(workbench_model::Notification::info(i18n::tr!(
                "datasources.console_no_sql_named",
                name = source.name.as_str()
            )));
            return;
        }
        let (schema, table) = match key {
            Some(NodeKey::Schema(_, schema)) => (Some(schema.clone()), None),
            Some(NodeKey::Group(_, schema, _)) => (schema.clone(), None),
            Some(other) => (other.table().and_then(|t| t.schema.clone()), other.table().cloned()),
            None => (None, None),
        };
        // Another database of a source's server: the source's console, on that database.
        let (id, database) = match sessions.catalog().database_of(id) {
            Some((base, name)) => (base, Some(name)),
            None => (id, None),
        };
        let asked = crate::console::ConsoleAsk { source: id, database, schema, table, new, list };
        let id = crate::console::ask(&sessions, asked);
        self.action = Some(command(id));
    }

    /// The relations diagram of `key`'s source (its schema; around its table), opened by the
    /// diagram's command; why not, told, if its session can't be had.
    pub fn show_diagram(&mut self, key: &NodeKey) {
        let (Some(id), Some(sessions)) = (key.source(), self.sessions.clone()) else { return };
        let Some(source) = self.source(id).cloned() else { return };
        let (schema, focus) = match key {
            NodeKey::Schema(_, schema) => (Some(schema.clone()), None),
            NodeKey::Group(_, schema, _) => (schema.clone(), None),
            other => (None, other.table().cloned()),
        };
        let access = crate::diagram::SourceSchema::open(
            &sessions,
            (id, &source.name),
            (&source.driver, source.file.as_deref()),
        );
        match access {
            Ok(access) => {
                let (title, request) = crate::diagram::request(&sessions, access, (schema, focus));
                self.action = Some(ToolPanelAction::View(ViewerAction::OpenView(
                    crate::diagram::view(title, request),
                )));
            }
            Err(e) => self.notify(workbench_model::Notification::error(message(&e))),
        }
    }

    /// Opens a source's tree at `reveal` (its schema, tables, the table and its columns),
    /// the table selected.
    pub fn reveal(&mut self, reveal: &Reveal) {
        let id = reveal.source;
        // A server's database (known to the catalog before the tree lists it): its source.
        let base = match &self.sessions {
            Some(sessions) => sessions.catalog().base_id(id),
            None => self.tree.base_of(id),
        };
        self.expand(&NodeKey::Source(base));
        // A server's databases between: the one shown (the source's own by its identity).
        if self.source(base).is_some_and(|s| s.databases) {
            self.expand(&NodeKey::Database(id));
        }
        let Some(table) = &reveal.table else {
            self.selected = Some(NodeKey::Source(base));
            return;
        };
        if let Some(schema) = &table.schema {
            self.expand(&NodeKey::Schema(id, schema.clone()));
        }
        self.expand(&NodeKey::Group(id, table.schema.clone(), Group::Tables));
        self.expand(&NodeKey::Table(id, table.clone()));
        if reveal.columns {
            self.expand(&NodeKey::Part(id, table.clone(), Part::Columns));
        }
        self.selected = Some(NodeKey::Table(id, table.clone()));
    }

    /// The selection moved to row `i` (kept in view).
    pub(super) fn select_index(&mut self, i: usize) {
        let Some(row) = self.rows.get(i) else { return };
        self.selected = Some(row.key.clone());
        let h = (ROW_HEIGHT * self.scale).round();
        let top = i as f32 * h;
        let view = self.list.size.height;
        if top < self.scroll {
            self.scroll = top;
        } else if view > 0.0 && top + h > self.scroll + view {
            self.scroll = top + h - view;
        }
    }

    /// A key on the rows.
    pub(super) fn row_key(&mut self, key: ViewerKey) -> bool {
        self.refresh_rows();
        let len = self.rows.len();
        if len == 0 {
            return false;
        }
        let at = self.selected_index();
        let page = ((self.list.size.height / (ROW_HEIGHT * self.scale)).floor() as usize).max(1);
        match key {
            ViewerKey::Down => self.select_index(at.map_or(0, |i| (i + 1).min(len - 1))),
            ViewerKey::Up => self.select_index(at.map_or(0, |i| i.saturating_sub(1))),
            ViewerKey::Home => self.select_index(0),
            ViewerKey::End => self.select_index(len - 1),
            ViewerKey::PageDown => self.select_index(at.map_or(0, |i| (i + page).min(len - 1))),
            ViewerKey::PageUp => self.select_index(at.map_or(0, |i| i.saturating_sub(page))),
            ViewerKey::Right => {
                let Some(i) = at else { return false };
                let row = self.rows[i].clone();
                if row.expandable && !row.expanded {
                    self.expand(&row.key);
                } else if row.expanded && i + 1 < len {
                    self.select_index(i + 1);
                }
            }
            ViewerKey::Left => {
                let Some(i) = at else { return false };
                let row = self.rows[i].clone();
                if row.expanded && self.filter.text().trim().is_empty() {
                    self.tree.collapse(&row.key);
                    self.stale = true;
                } else if let Some(parent) = (0..i).rev().find(|&j| self.rows[j].depth < row.depth)
                {
                    self.select_index(parent);
                }
            }
            ViewerKey::Enter => {
                let Some(i) = at else { return false };
                let key = self.rows[i].key.clone();
                self.activate(&key);
            }
            ViewerKey::Escape if !self.filter.text().is_empty() => {
                self.filter.set_text("");
                self.stale = true;
            }
            _ => return false,
        }
        true
    }
}
