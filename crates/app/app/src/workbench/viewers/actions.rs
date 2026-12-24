//! What the views ask of the workbench and what it gives them: their data, their actions (a file opened, a command run, a theme previewed), a text saved or replaced, the commands sent to them.

use super::*;

impl Workbench {
    /// The active tab's viewer gets `data` (e.g. the comparison's two files).
    pub(in crate::workbench) fn set_viewer_data(&mut self, data: &dyn std::any::Any) {
        if let Some(v) = self.tabs.get_mut(self.active).and_then(|t| t.viewer.as_mut()) {
            v.viewer.set_data(data);
        }
    }

    /// What a viewer requested (click, keys, commands).
    pub(in crate::workbench) fn viewer_action(
        &mut self,
        text: &mut TextSystem,
        action: ui_workbench::ViewerAction,
    ) -> MouseResult {
        use ui_workbench::ViewerAction;
        match action {
            ViewerAction::OpenLink(link)
                if link.contains(':') && !self.exists(Path::new(&link)) =>
            {
                MouseResult::OpenUrl(link)
            }
            ViewerAction::OpenLink(link) => MouseResult::Open(PathBuf::from(link)),
            ViewerAction::Open(asked) => {
                self.focus_code_group();
                self.open_asked(text, asked)
            }
            ViewerAction::Request(request) => MouseResult::ViewerRequest(request),
            ViewerAction::Close => {
                self.close_tab(self.active);
                MouseResult::Redraw
            }
            // A module's command runs here; the app's own (e.g. a panel's "hide", its
            // toggle) goes to the app, as from the menu.
            ViewerAction::RunCommand(id) => match self.run_command_named(&id) {
                Some(_) => MouseResult::Redraw,
                None => crate::commands::by_id(&id)
                    .map_or(MouseResult::Redraw, |command| MouseResult::Command(command.0)),
            },
            ViewerAction::SetText { path, text } => {
                self.set_file_text(&path, &text);
                MouseResult::Redraw
            }
            ViewerAction::SaveText { path, text } => {
                self.save_asked(&path, &text);
                MouseResult::Redraw
            }
            ViewerAction::Compare(input, title) => {
                workbench_model::ViewHost::compare(self, *input, &title);
                MouseResult::Redraw
            }
            ViewerAction::CompareBeside(input, title) => {
                self.compare_beside(*input, &title);
                MouseResult::Redraw
            }
            ViewerAction::Ask(asked) => {
                asked.send(self);
                // What it changed may be shown by the settings under the view that asked.
                if self.settings_ui.view.is_open() {
                    self.settings_ui.model.blocks = self.settings_blocks();
                }
                MouseResult::Redraw
            }
            ViewerAction::OpenView(view) => {
                self.open_asked_view(view);
                MouseResult::Redraw
            }
            ViewerAction::WithHost(work) => {
                work.run(self);
                MouseResult::Redraw
            }
            ViewerAction::ApplyRefactoring(plan) => {
                self.apply_previewed(&plan);
                MouseResult::Redraw
            }
            ViewerAction::Replace { path, lines, text: replacement } => {
                // The view that asked rebuilds what it shows itself (the canvas).
                self.replace_lines(&path, lines, &replacement);
                MouseResult::Redraw
            }
        }
    }

    /// A text a view asked to save: a failure told (the file's name and why).
    fn save_asked(&mut self, path: &Path, text: &str) {
        if let Err(e) = self.save_text(path, text) {
            let name = path.display().to_string();
            let message = i18n::tr!("files.save_failed", name = name, reason = e.to_string());
            workbench_model::WorkbenchHost::notify(
                self,
                workbench_model::Notification::error(message),
            );
        }
    }

    /// A view a view asked to open (in a tab or as a modal): when none can open it, why is
    /// told, where the asker gave it.
    fn open_asked_view(&mut self, view: ui_workbench::OpenView) {
        let data: &dyn std::any::Any = &*view.data;
        let opened = if view.modal {
            workbench_model::ViewHost::open_modal(self, &view.title, view.extension, data)
        } else {
            workbench_model::ViewHost::open_view(self, &view.title, view.extension, data)
        };
        if let (false, Some(why)) = (opened, view.unavailable) {
            workbench_model::WorkbenchHost::notify(self, workbench_model::Notification::info(why));
        }
    }

    /// A refactoring applied from its preview: the preview's tab (the active one) closes once
    /// it's applied; a failure is told.
    fn apply_previewed(&mut self, plan: &refactor::Plan) {
        let preview = self.active;
        match self.apply_refactoring(plan) {
            Ok(_) => self.close_tab(preview),
            Err(e) => workbench_model::WorkbenchHost::notify(
                self,
                workbench_model::Notification::error(e),
            ),
        }
    }

    /// Replaces file `path`'s whole text in its tab (opened now if it isn't), left unsaved —
    /// one undo step brings the previous text back.
    /// File `path` gets `text` (in its tab, opened if needed) and is saved from there.
    /// Saved, the view that asked (the comparison) is done: it closes and the file's tab
    /// comes to front; not saved, the view stays in front (its work kept).
    pub(in crate::workbench) fn save_text(&mut self, path: &Path, text: &str) -> io::Result<()> {
        let asking = self.tabs.get(self.active).filter(|t| t.viewer.is_some()).map(|t| t.doc.id());
        self.set_file_text(path, text);
        let Some(i) = self.tabs.iter().position(|t| t.doc.path() == Some(path)) else {
            return Err(io::ErrorKind::NotFound.into());
        };
        let saved = self.save_tab(i, None);
        let view = asking.and_then(|id| self.tabs.iter().position(|t| t.doc.id() == id));
        match (&saved, view) {
            (Ok(()), Some(view)) => {
                self.close_tab(view);
                if let Some(file) = self.tabs.iter().position(|t| t.doc.path() == Some(path)) {
                    self.activate(file);
                }
            }
            (Err(_), Some(view)) => self.activate(view),
            _ => {}
        }
        saved
    }

    pub(in crate::workbench) fn set_file_text(&mut self, path: &Path, text: &str) {
        let open = all_tabs(&self.tabs, &self.editors.groups).any(|t| t.doc.path() == Some(path));
        if !open && let Err(e) = self.open_file(path) {
            tracing::warn!(path = %path.display(), error = %e, "can't open");
            return;
        }
        if let Some(tab) = all_tabs_mut(&mut self.tabs, &mut self.editors.groups)
            .find(|t| t.doc.path() == Some(path))
        {
            // The document keeps `\n` and writes its own line ending on save: a text with
            // `\r\n` (a comparison's result of a Windows file) would be saved as `\r\r\n`.
            let text: std::borrow::Cow<'_, str> =
                if text.contains('\r') { text.replace("\r\n", "\n").into() } else { text.into() };
            let len = tab.doc.buffer().len();
            tab.doc.apply(
                document::Transaction::single(0..len, text.as_ref()),
                None,
                document::EditKind::Command,
            );
        }
    }

    /// Replaces lines `lines` of file `path`: in its tab (from any group), or opened now
    /// in a new tab, left unsaved (one undo step).
    pub(in crate::workbench) fn replace_lines(
        &mut self,
        path: &Path,
        lines: std::ops::RangeInclusive<u32>,
        text: &str,
    ) {
        let apply = |doc: &mut Document| {
            let buffer = doc.buffer();
            let last = buffer.line_count().saturating_sub(1);
            let first = (*lines.start() as usize).min(last);
            let end_line = (*lines.end() as usize).min(last);
            let range = buffer.line_start(first)..buffer.line_end(end_line);
            doc.apply(
                document::Transaction::single(range, text),
                None,
                document::EditKind::Command,
            );
        };
        let open = all_tabs_mut(&mut self.tabs, &mut self.editors.groups)
            .find(|t| t.doc.path() == Some(path) && t.holds_text());
        if let Some(tab) = open {
            apply(&mut tab.doc);
            return;
        }
        // The file isn't open: it gets opened (without leaving the tab that asked).
        let asking = self.tabs.get(self.active).map(|t| t.doc.id());
        if let Err(e) = self.open_file(path) {
            tracing::warn!(path = %path.display(), error = %e, "can't open");
            return;
        }
        if let Some(tab) = self.tabs.get_mut(self.active) {
            apply(&mut tab.doc);
        }
        if let Some(back) = asking.and_then(|id| self.tabs.iter().position(|t| t.doc.id() == id)) {
            self.activate(back);
        }
    }

    /// A command for the active viewer (e.g. ⌘K on the canvas). `true` if it used it.
    pub fn viewer_command(&mut self, id: &str) -> bool {
        if let Some(used) = self.modal_view_command(id) {
            return used;
        }
        if self.focus.owner == Focus::Panel
            && let Some(viewer) = self.tools.panel_viewer()
        {
            return viewer.command(id);
        }
        // The side panel having the keys, for its own commands (F5 in the "Database"
        // window); what it doesn't take goes on to the view.
        if let Focus::Side(dock) = self.focus.owner
            && !self.keyboard_in_overlay()
            && let Some(side) = self.tools.sides.iter_mut().find(|s| s.dock == dock)
            && side.panel.keyed()
            && side.panel.command(id)
        {
            return true;
        }
        let Some(tab) = self.tabs.get_mut(self.active) else { return false };
        // The tab's view, then its bar: only a file picked for what the bar asked, never a
        // command meant for a view (a bar's own "run" stays its own).
        let picked = id.starts_with("picked-");
        tab.viewer.as_mut().is_some_and(|v| v.viewer.command(id))
            || (picked && tab.toolbar.as_mut().is_some_and(|t| t.bar.command(id)))
    }

    /// Takes the action produced by the active viewer's keys.
    pub(crate) fn take_viewer_action(&mut self, text: &mut TextSystem) {
        let action = self.actions.held_view.take().or_else(|| {
            self.tabs
                .get_mut(self.active)
                .and_then(|t| t.viewer.as_mut())
                .and_then(|v| v.viewer.take_action())
        });
        if let Some(action) = action {
            // What only the app does reaches it: a request (the configurator's theme), a
            // file or a page a link opens (decided on the release, after the press's turn).
            match self.viewer_action(text, action) {
                MouseResult::None | MouseResult::Redraw => {}
                result => self.actions.request = Some(result),
            }
        }
    }

    /// What the active view asked for with a command (from the palette, its keys): a request
    /// for the app (text for the clipboard) or a command, done as after a click; the rest
    /// (needing the text system) at the next action's turn.
    pub(in crate::workbench) fn take_command_action(&mut self) {
        use ui_workbench::ViewerAction;
        // The bottom view having the keys took it: what it asks of the app is done now; the
        // rest at its window's next poll, as its other actions.
        if self.focus.owner == Focus::Panel {
            match self.tools.panel_viewer().and_then(|v| v.take_action()) {
                Some(ViewerAction::Request(request)) => {
                    self.actions.request = Some(MouseResult::ViewerRequest(request));
                }
                Some(other) => self.actions.panel.push(other),
                None => {}
            }
            return;
        }
        self.open_asked_view_menu();
        let action = self
            .tabs
            .get_mut(self.active)
            .and_then(|t| t.viewer.as_mut())
            .and_then(|v| v.viewer.take_action());
        match action {
            Some(ViewerAction::Request(request)) => {
                self.actions.request = Some(MouseResult::ViewerRequest(request));
            }
            Some(ViewerAction::RunCommand(id)) => {
                if !workbench_model::WorkbenchHost::request_command_named(self, &id) {
                    self.actions.held_view = Some(ViewerAction::RunCommand(id));
                }
            }
            Some(other) => self.actions.held_view = Some(other),
            None => {}
        }
    }

    /// The work-in-progress theme the active view (the theme studio) asked to preview, taken
    /// (snapshots: the app applies it as it would).
    #[cfg(feature = "snapshot")]
    pub fn take_theme_preview(&mut self) -> Option<String> {
        self.take_command_action();
        match self.actions.request.take() {
            Some(MouseResult::ViewerRequest(ui_workbench::AppRequest::PreviewTheme(src))) => {
                Some(src)
            }
            other => {
                self.actions.request = other;
                None
            }
        }
    }

    /// File `path`'s text as the editor has it (unsaved changes included), else as on disk.
    pub(in crate::workbench) fn file_text(&self, path: &Path) -> Option<String> {
        self.open_text(path).or_else(|| read_text(&*self.ports.disk, path))
    }

    /// File `path`'s text when it's open in the editor (unsaved changes included): memory
    /// only.
    pub(in crate::workbench) fn open_text(&self, path: &Path) -> Option<String> {
        all_tabs(&self.tabs, &self.editors.groups)
            .find(|t| t.doc.path() == Some(path) && t.holds_text())
            .map(|tab| tab.doc.buffer().text())
    }
}
