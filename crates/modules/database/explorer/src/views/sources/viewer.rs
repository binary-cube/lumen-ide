//! The sources' window as a viewer: its modal frame, its keys, the mouse.

use super::*;
use fields::{FieldPart, FilterPart};
use ui_components::control::Shown;
mod capabilities;

impl Viewer for SourcesView {
    fn text_editing(&self) -> Option<&dyn ui_components::TextEditing> {
        Some(self)
    }

    fn text_editing_mut(&mut self) -> Option<&mut dyn ui_components::TextEditing> {
        Some(self)
    }

    fn modal(&self) -> Option<&dyn ui_components::ModalView> {
        Some(self)
    }

    fn set_data(&mut self, data: &dyn std::any::Any) {
        if let Some(request) = data.downcast_ref::<SourcesRequest>() {
            self.take(request.clone());
        }
    }

    fn paint(&mut self, mut ctx: ViewerPaint<'_>) {
        if let Some(waker) = &ctx.waker {
            self.waker = Some(Arc::clone(waker));
        }
        self.hits.clear();
        self.tips.clear();
        self.paint_modal(ctx.lend());
        ui_components::Frames { loading: self.loading(), ..ui_components::Frames::default() }
            .ask(ctx.scene, "data-sources");
    }

    fn poll(&mut self) -> bool {
        let made = self.make_editor();
        self.take_probe();
        self.applying.drain();
        let applying = self.applying.model();
        let failed =
            applying.failure().map(|why| i18n::tr!("datasources.secret_failed", why = why));
        let untold = applying.untold().is_some();
        let close = *applying.close_now.get();
        if let Some(said) = failed {
            // Told once (it stays until closed), and in the footer while the modal is open.
            if untold && let Some(request) = &self.request {
                request.sessions.notify(Notification::error(said.clone()));
                self.applying.send(crate::application::sources_apply::ApplyMessage::Told);
                self.applying.drain();
            }
            self.error = Some(said);
        }
        if close && self.action.is_none() {
            self.close_now();
        }
        made || true
    }

    fn command(&mut self, id: &str) -> bool {
        let used = self.run_command(id);
        self.sync_focus();
        used
    }

    fn click(&mut self, p: Point) -> Option<ViewerAction> {
        let action = self.pressed_at(p);
        self.sync_focus();
        action
    }

    fn take_action(&mut self) -> Option<ViewerAction> {
        self.action.take()
    }

    /// The part under the mouse (an open list over everything, the sources' list, the
    /// form), as it is now (a list may have opened under it since it last moved).
    fn scroll(&mut self, dx: f32, dy: f32) -> bool {
        let at = self.last_hover;
        self.with_controls(|c, parts| {
            c.hover(parts, at);
            c.scroll_hovered(parts, (dx, dy))
        })
        .is_some()
    }

    fn drag(&mut self, p: Point) -> bool {
        // A row dragged, the list's bar held.
        if let Some(moved) = self.drag_list(p) {
            return moved;
        }
        // A field holding the pointer is only among all the parts (made for it alone).
        let dragged = self.with_controls(|c, parts| c.drag(parts, p)).or_else(|| {
            if self.controls.0.held() {
                self.with_fields(|c, parts| c.drag(parts, p))
            } else {
                None
            }
        });
        match dragged {
            Some((FORM, _)) => {
                self.form_scroll = self.form_scroll.clamp(0.0, self.form_max);
                true
            }
            // A field's selection, when the pointer is over it.
            Some((part, changed)) => part < FIELDS || changed,
            None => false,
        }
    }

    fn release(&mut self) -> bool {
        // A click's choice or fold on the list, a row dropped.
        if let Some(held) = self.release_list() {
            self.sync_focus();
            return held;
        }
        let parts = self.with_fields(|c, parts| c.release(parts));
        parts.is_some_and(|(_, changed)| changed)
    }

    /// The source its menu was opened on, by its identity (plan 108).
    fn menu_targets(&self) -> Vec<workbench_model::Target> {
        let source = |id: &database::DataSourceId| {
            workbench_model::Target::thing(crate::SOURCE, std::path::PathBuf::new(), id.to_string())
        };
        self.menu_on.as_ref().map(source).into_iter().collect()
    }

    /// The databases': its own menu isn't offered again under its rows.
    fn menu_domain(&self) -> Option<&'static str> {
        Some(crate::views::window::TOOL)
    }

    fn context_menu(&mut self, p: Point) -> Option<Vec<ViewMenuEntry>> {
        self.close_popup();
        self.list_menu(p)
    }

    fn hover(&mut self, p: Point) -> bool {
        self.last_hover = Some(p);
        // An open list takes the mouse over everything.
        let parts = self.with_controls(|c, parts| c.hover(parts, Some(p)));
        if self.picker.is_open() {
            return parts;
        }
        let hover = self.hit(p);
        let rows =
            if self.list_area.contains(p) { self.tree.hover(p) } else { self.tree.hover_out() };
        let changed = hover != self.hover || rows;
        // The filter's × lit under the mouse.
        let on_filter = matches!(hover, Some(Hit::Field(Field::Filter)));
        let clear = self
            .editor
            .as_mut()
            .is_some_and(|e| Control::hover(&mut e.filter, on_filter.then_some(p)));
        self.hover = hover;
        changed | parts | clear
    }

    fn modal_mut(&mut self) -> Option<&mut dyn ui_components::ModalView> {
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

/// The open list's and the form's places among the window's parts; the fields come after
/// them, from `FIELDS` on, in the editor's order ([`Editor::inputs`]).
const PICKER: usize = 0;
const FORM: usize = 2;
const FIELDS: usize = 3;

impl SourcesView {
    /// A key: an open list's; Tab, ↑ ↓ the view's own order; ↵ OK; esc; the field's.
    fn key_pressed(&mut self, key: ViewerKey, reach: KeyReach) -> bool {
        // An open list has the keys.
        if self.picker.is_open() {
            let event = self.picker.key(key, reach);
            self.picked(event);
            return true;
        }
        match key {
            ViewerKey::Tab => self.focus_step(!reach.extend),
            // The list's keys while it has them, or the filter does (← → only while the filter
            // is empty: typed, they move its caret); at the list's end they move nothing, and
            // stay the list's (never on to the form's fields).
            key if self.list_has_keys(key) => {
                self.tree_key(key);
            }
            ViewerKey::Down => self.focus_step(true),
            ViewerKey::Up => self.focus_step(false),
            ViewerKey::Enter => self.ok(),
            ViewerKey::Escape => {
                if self.focus == Some(Field::Filter)
                    && self.editor.as_ref().is_some_and(|e| !e.filter.text().is_empty())
                {
                    if let Some(editor) = &mut self.editor {
                        editor.filter.set_text("");
                    }
                    self.edited(&Field::Filter);
                } else {
                    self.close();
                }
            }
            // The editing keys: the focused field's.
            key => {
                let Some(field) = self.focus.clone() else { return false };
                if self.with_fields(|c, parts| c.key(parts, key, reach)).is_none() {
                    return false;
                }
                if matches!(key, ViewerKey::Backspace | ViewerKey::Delete) {
                    self.edited(&field);
                }
            }
        }
        true
    }

    /// An edit command, a footer's button, a list's row, a file picked.
    fn run_command(&mut self, id: &str) -> bool {
        // The footer's buttons (the window draws them).
        if let Some(&(_, button)) = FOOTER.iter().find(|(i, _)| *i == id) {
            self.footer(button);
            return true;
        }
        // An open list's search gets the edit commands.
        if self.picker.is_open() {
            return self.picker.command(id);
        }
        if id.starts_with("ds:") {
            return self.list_command(id);
        }
        if let Some(path) = id.strip_prefix("picked-file:") {
            let Some(field) = self.browsing.take() else { return false };
            if let Some(editor) = &mut self.editor {
                editor.picked(&field, path);
            }
            return true;
        }
        #[cfg(feature = "snapshot")]
        if let Some(sample) = id.strip_prefix("snapshot:") {
            return self.snapshot(sample);
        }
        let field = self.focus.clone();
        // The password's cut is the modal's all the same: its field takes none, and it never
        // reaches what's behind the window.
        if id == "cut" && field == Some(Field::Password) {
            return true;
        }
        let used = self.with_fields(|c, parts| c.command(parts, id)).is_some();
        // An edit command that may change the text (all but select all: a cut, an undo, a
        // case changed…): the field's value read again.
        if used
            && id != "select_all"
            && ui_kit::is_edit_command(id)
            && let Some(field) = field
        {
            self.edited(&field);
        }
        used
    }

    /// What a press on `hit` does: a color, a tab, a tool, a list opened, a flag, the read-only
    /// and production marks, the schemas and databases shown, an option. `Some`: an action
    /// asked at once (a file to pick).
    fn press_hit(&mut self, hit: Hit) -> Option<ViewerAction> {
        match hit {
            Hit::Row(_) | Hit::Folder(..) | Hit::Section(_) => {}
            Hit::SourceColor(color) => {
                if let Some(editor) = &mut self.editor {
                    editor.set_color(color);
                }
                self.confirm_close = false;
            }
            Hit::FolderColor(color) => {
                if let Some(editor) = &mut self.editor
                    && let Some(id) = editor.selected_folder
                {
                    editor.set_folder_color(id, color);
                }
                self.confirm_close = false;
            }
            // Its part took the press (a field not in the editor takes none).
            Hit::Field(_) => {}
            Hit::Tab(tab) => self.set_tab(tab),
            Hit::Tool(tool) => self.tool(tool),
            Hit::Choice(choice) => self.open_popup(choice),
            hit @ (Hit::Flag(_)
            | Hit::ReadOnly
            | Hit::Production
            | Hit::FolderProduction
            | Hit::Schema(_)
            | Hit::AllSchemas
            | Hit::Database(_)
            | Hit::AllDatabases
            | Hit::Reveal
            | Hit::AddOption
            | Hit::RemoveOption(_)) => self.press_option(hit),
            Hit::Browse(id) => {
                self.browsing = Some(id);
                let start = self.request.as_ref().map(|r| r.sessions.root().to_path_buf());
                return Some(ViewerAction::Request(AppRequest::PickFile(start)));
            }
        }
        None
    }

    /// A press on one of the editor's options: a flag, the read-only and production marks,
    /// the schemas and databases shown, the secret revealed, an option added or removed.
    fn press_option(&mut self, hit: Hit) {
        match hit {
            Hit::Flag(id) => {
                if let Some(editor) = &mut self.editor {
                    editor.flip(&id);
                }
            }
            Hit::ReadOnly => {
                if let Some(editor) = &mut self.editor {
                    let now = editor.current().is_some_and(|e| e.source.read_only);
                    editor.set_read_only(!now);
                }
            }
            Hit::Production => {
                if let Some(editor) = &mut self.editor {
                    // A folder's mark isn't taken away from here: the box is off then.
                    let inherited = editor.selected.and_then(|i| editor.inherited_production(i));
                    if inherited.is_none() {
                        let now = editor.current().is_some_and(|e| e.source.production);
                        editor.set_production(!now);
                    }
                }
            }
            Hit::FolderProduction => {
                if let Some(editor) = &mut self.editor
                    && let Some(folder) = editor.current_folder().cloned()
                {
                    editor.set_folder_production(folder.id, !folder.production);
                }
            }
            Hit::Schema(name) => {
                if let Some(editor) = &mut self.editor {
                    let all = editor.schemas();
                    editor.toggle_schema(&name, &all);
                }
            }
            Hit::AllSchemas => {
                if let Some(editor) = &mut self.editor {
                    editor.show_all_schemas();
                }
            }
            Hit::Database(name) => {
                if let Some(editor) = &mut self.editor {
                    let all = editor.databases();
                    editor.toggle_database(&name, &all);
                }
            }
            Hit::AllDatabases => {
                if let Some(editor) = &mut self.editor {
                    editor.show_all_databases();
                }
            }
            Hit::Reveal => {
                if let Some(editor) = &mut self.editor {
                    editor.revealed = !editor.revealed;
                }
            }
            Hit::AddOption => {
                if let Some(editor) = &mut self.editor {
                    self.focus = Some(editor.add_option());
                }
            }
            Hit::RemoveOption(i) => {
                if let Some(editor) = &mut self.editor {
                    editor.remove_option(i);
                }
                self.focus = None;
            }
            _ => {}
        }
    }

    /// A press at `p`: on an open list, a field, or what's drawn there.
    fn pressed_at(&mut self, p: Point) -> Option<ViewerAction> {
        let inside = self.picker.contains(p);
        let opener = self.popup.clone();
        let mut pressed = self.with_fields(|c, parts| c.press(parts, p, 1));
        if pressed.is_some_and(|(part, _)| part == FORM) {
            return None;
        }
        // An open list takes the click: a row chosen; outside it, it closes — and the click
        // goes on, but on the field (or `+`) that opened it (that only closes it).
        if pressed.is_some_and(|(part, _)| part == PICKER) {
            let event = self.picker.take_event();
            self.picked(event);
            let hit = self.hit(p);
            let same = matches!((&hit, &opener), (Some(Hit::Choice(c)), Some(o)) if c == o)
                || (matches!(hit, Some(Hit::Tool(Tool::Add))) && opener == Some(Choice::AddDriver));
            if inside || same {
                return self.action.take();
            }
            // Closed, it lets the click on to a field under it (never to a bar).
            pressed = self.with_fields(|c, parts| {
                let mut shown: Vec<Shown<'_>> = parts
                    .iter_mut()
                    .enumerate()
                    .map(|(i, part)| Shown { part: &mut **part, shown: i >= FIELDS })
                    .collect();
                let mut fields: Vec<&mut dyn Control> =
                    shown.iter_mut().map(|s| s as &mut dyn Control).collect();
                c.press(&mut fields, p, 1)
            });
        }
        // A field took it (its caret placed, the focus on it); the filter's × emptied it.
        if pressed.is_some_and(|(part, _)| part >= FIELDS) {
            if self.editor.as_mut().is_some_and(|e| e.filter.take_cleared()) {
                self.edited(&Field::Filter);
            }
            return self.action.take();
        }
        // The list's rows and bar: the tree's (a click chooses once released).
        if self.press_list(p) {
            return None;
        }
        let hit = self.hit(p);
        let Some(hit) = hit else {
            self.focus = None;
            return None;
        };
        if let Some(asked) = self.press_hit(hit) {
            return Some(asked);
        }
        self.action.take()
    }

    /// Its parts (an open list, over everything; the sources' list, the form and its
    /// scrollbar: the rest of the window), the topmost first, with their state of use: what
    /// the mouse moving and the wheel need, without the fields.
    fn with_controls<R>(
        &mut self,
        f: impl FnOnce(&mut Controls, &mut [&mut dyn Control]) -> R,
    ) -> R {
        self.with_parts(false, f)
    }

    /// [`Self::with_controls`] and the fields after them: a press, a key, the text, an edit
    /// command. The focus given to the parts is the field having the keys (`focus`, as the
    /// view moves it: Tab, ↑ ↓, a list's row); one a part took is the view's after.
    pub(super) fn with_fields<R>(
        &mut self,
        f: impl FnOnce(&mut Controls, &mut [&mut dyn Control]) -> R,
    ) -> R {
        self.with_parts(true, f)
    }

    /// The parts' focus put back on the field having the keys (the editor's fields may have
    /// moved in its order since: another source selected).
    pub(super) fn sync_focus(&mut self) {
        self.with_fields(|_, _| ());
    }

    fn with_parts<R>(
        &mut self,
        fields: bool,
        f: impl FnOnce(&mut Controls, &mut [&mut dyn Control]) -> R,
    ) -> R {
        // The sources' list: the wheel over it scrolls its rows.
        let mut list = super::rows::RowsPart { tree: &mut self.tree, area: self.list_area };
        let mut form = Scrolled {
            bar: &mut self.form_bar,
            offset: &mut self.form_scroll,
            area: self.bounds,
            max: self.form_max,
        };
        let controls = &mut self.controls.0;
        if !fields {
            let mut parts: [&mut dyn Control; FIELDS] = [&mut self.picker, &mut list, &mut form];
            return f(controls, &mut parts);
        }
        let hits = &self.hits;
        let (mut filter, plain) = match self.editor.as_mut() {
            Some(editor) => {
                let (search, plain) = editor.inputs_mut();
                (Some(FilterPart { search, hits }), plain)
            }
            None => (None, Vec::new()),
        };
        let mut inputs: Vec<FieldPart<'_, &mut ui_kit::TextInput>> =
            plain.into_iter().map(|(field, input)| FieldPart { field, input, hits }).collect();
        // The fields' order (the filter first, while there's an editor): their places from
        // `FIELDS` on.
        let lead = usize::from(filter.is_some());
        let field_at = |i: usize, inputs: &[FieldPart<'_, &mut ui_kit::TextInput>]| match i {
            0 if lead == 1 => Some(Field::Filter),
            i => inputs.get(i.checked_sub(lead)?).map(|part| part.field.clone()),
        };
        let at = self
            .focus
            .as_ref()
            .and_then(|f| match f {
                Field::Filter => filter.as_ref().map(|_| 0),
                f => inputs.iter().position(|part| part.field == *f).map(|i| i + lead),
            })
            .map(|i| FIELDS + i);
        let (out, focused) = {
            let mut parts: Vec<&mut dyn Control> = Vec::with_capacity(FIELDS + lead + inputs.len());
            parts.extend([&mut self.picker as &mut dyn Control, &mut list, &mut form]);
            if let Some(filter) = &mut filter {
                parts.push(filter);
            }
            parts.extend(inputs.iter_mut().map(|part| part as &mut dyn Control));
            controls.focus(&mut parts, at);
            let out = f(controls, &mut parts);
            (out, controls.focused())
        };
        // A field the parts' focus went to has the keys; none: none has them. The open list
        // focused leaves the field's (the keys go back to it once the list closes).
        if focused != at {
            match focused.map(|i| i.checked_sub(FIELDS).and_then(|i| field_at(i, &inputs))) {
                None => self.focus = None,
                Some(Some(field)) => self.focus = Some(field),
                Some(None) => {}
            }
        }
        out
    }
}
