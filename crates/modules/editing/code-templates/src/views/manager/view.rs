//! The manager's answers to the mouse, the menus and its commands (its [`Viewer`]).

use i18n::t;
use kernel::Point;
use ui_components::list_view::ListEvent;
use ui_components::{ViewMenuEntry, Viewer, ViewerAction, ViewerPaint, WithHost};

use super::*;

/// The commands of its menus.
const DUPLICATE: &str = "duplicate";
const MOVE_PROJECT: &str = "move_project";
const MOVE_GLOBAL: &str = "move_global";
const DELETE: &str = "delete";
/// A variable chosen in the bar's menu: its name follows.
const VARIABLE: &str = "variable:";

impl ManagerView {
    /// What the rows were asked while they had the keys, done.
    pub(super) fn rows_asked_now(&mut self) {
        let event = match self.rows_asked.take() {
            Some(RowsAsked::Key(key, _)) => self.list.key(key, &self.rows),
            Some(RowsAsked::Text(typed)) => self.list.typed(&typed, &self.rows),
            None => None,
        };
        self.list_event(event);
    }

    /// The keys handed to the rows (from the search): the chosen row keeps its place, else
    /// the first template is chosen when none is (a new one, not saved yet, has no row: it
    /// stays).
    pub(super) fn keys_to_rows(&mut self) {
        self.with_controls(|c, parts| c.focus(parts, Some(ROWS)));
        let list = self.list.list_mut();
        list.cursor_mut().take_keys();
        if list.chosen().is_none()
            && self.draft().is_none()
            && let Some(first) = self.rows.first_entry()
        {
            self.choose(first);
        }
    }

    /// No part has the keys (the tab just focused, Esc out of the search): the rows take them.
    pub(super) fn rows_by_default(&mut self) {
        if self.controls.focused().is_none() {
            self.keys_to_rows();
        }
    }

    /// A row chosen or opened: its template chosen.
    fn list_event(&mut self, event: Option<ListEvent<RowKey>>) {
        if let Some(ListEvent::Chosen(RowKey::Entry(key)) | ListEvent::Opened(RowKey::Entry(key))) =
            event
        {
            self.choose(key);
        }
    }

    /// After a part took input: the search filters the rows again, a field's change goes to
    /// the draft, the rows' keys move the choice.
    pub(super) fn after_part(&mut self, part: Option<usize>) {
        match part {
            Some(ROWS) => self.rows_asked_now(),
            Some(SEARCH) => {
                self.search.take_cleared();
                self.list_again();
            }
            Some(ABBREVIATIONS | DESCRIPTION | BODY) => self.edited(),
            Some(PLACES) => self.placed(),
            Some(LANGUAGES) => self.languages_toggled(),
            _ => {}
        }
    }

    /// What the body's bar writes, at the caret (around what's chosen).
    fn insert(&mut self, what: Insert) {
        if what == Insert::Variable {
            self.menu = self.bar.rect_of(Insert::Variable);
            return;
        }
        let next = next_place(self.body.text());
        let chosen = escaped(self.body.selected_text());
        let written = match what {
            Insert::Place => format!("${next}"),
            Insert::PlaceAround => {
                let around = if chosen.is_empty() { t("code_templates.text") } else { chosen };
                format!("${{{next}:{around}}}")
            }
            Insert::Choice => format!("${{{next}|{}|}}", t("code_templates.choices")),
            Insert::End | Insert::Variable => "$0".to_owned(),
        };
        self.write_in_body(&written);
    }

    /// `written` put in the body at its caret, the body given the keys.
    fn write_in_body(&mut self, written: &str) {
        self.body.insert(written);
        self.with_controls(|c, parts| c.focus(parts, Some(BODY)));
        self.edited();
    }

    /// The menu under "Variable ▾": every variable, the built-in ones then the modules'.
    fn variables_menu(&self) -> Vec<ViewMenuEntry> {
        let contributed = self.state.variables();
        let names = crate::variables::built_in_names().chain(contributed.iter().map(|v| v.name));
        names.map(|name| ViewMenuEntry::item(format!("{VARIABLE}{name}"), name)).collect()
    }

    /// The template at `key` deleted, asked first.
    fn delete(&mut self, key: EntryKey) {
        let name = self
            .store
            .model()
            .listed
            .get()
            .iter()
            .find(|e| e.key == key)
            .map(|e| e.data.abbreviations.join(", "))
            .unwrap_or_default();
        let question = workbench_model::Question {
            title: t("code_templates.delete_title"),
            message: t("code_templates.delete_message"),
            icon: "trash",
            yes: t("code_templates.delete"),
            danger: true,
            list: vec![name],
        };
        let inbox = self.store.inbox();
        self.action = Some(ViewerAction::WithHost(WithHost::once(move |host| {
            host.confirm(
                question,
                Box::new(move |_host| {
                    inbox.send(ManagerMessage::Delete(key));
                }),
            );
        })));
    }
}

/// The next place's number: one past the highest written (`$0`, the end, not counted).
pub(super) fn next_place(body: &str) -> u32 {
    snippet_syntax::spans(body).iter().filter_map(|s| s.number).max().map_or(1, |n| n + 1)
}

/// Text written inside a place: its `$`, `}` and `\` escaped.
pub(super) fn escaped(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if matches!(c, '$' | '}' | '\\') {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

impl Viewer for ManagerView {
    fn text_editing(&self) -> Option<&dyn ui_components::TextEditing> {
        Some(self)
    }

    fn text_editing_mut(&mut self) -> Option<&mut dyn ui_components::TextEditing> {
        Some(self)
    }

    fn paint(&mut self, mut ctx: ViewerPaint<'_>) {
        self.paint_view(ctx.lend());
        self.frames().ask(ctx.scene, "code-templates");
    }

    /// The window's project: its templates listed too.
    fn set_data(&mut self, data: &dyn std::any::Any) {
        ui_components::Given::of(data)
            .on(|restored: &ui_components::Restored| {
                if let Some(root) = restored.project.as_deref() {
                    self.at_project(root);
                }
            })
            .on(|opening: &Opening| {
                if let Some(root) = &opening.project {
                    self.at_project(root);
                }
                if let Some(new) = opening.new.clone() {
                    self.new_holding(new);
                }
            });
    }

    fn poll(&mut self) -> bool {
        self.take_changes()
    }

    fn click(&mut self, p: Point) -> Option<ViewerAction> {
        // An import's question: only its answers take a click there (the form isn't shown).
        if self.exchanging.area.contains(p) {
            if let Some(Hit::Settle(answer)) = self.hits_at(p) {
                self.settle(answer);
            }
            return None;
        }
        if let Some((part, _)) = self.with_controls(|c, parts| c.press(parts, p, 1)) {
            match part {
                SEARCH if self.search.take_cleared() => self.list_again(),
                PLACES => self.placed(),
                LANGUAGES => self.languages_toggled(),
                _ => {}
            }
            return None;
        }
        if let Some(hit) = self.hits_at(p) {
            match hit {
                Hit::New => self.new_template(),
                Hit::Import => self.import_asked(),
                Hit::Settle(answer) => self.settle(answer),
                Hit::Applies => self.open_places(),
                Hit::Languages => self.open_languages(),
                Hit::Kept(scope) => self.kept_in(scope),
                Hit::Duplicate => {
                    if let Some(key) = self.draft().and_then(|d| d.key.clone()) {
                        self.store.send(ManagerMessage::Duplicate(key));
                        self.store.drain();
                        self.fill_fields();
                    }
                }
            }
            return None;
        }
        if let Some(what) = self.bar.at(p) {
            self.insert(what);
            return None;
        }
        let event = self.list.click(p, &self.rows);
        // Anywhere in the rows' area (between them, under the last): its keys go through
        // them.
        if event.is_some() || self.list.list().bounds().contains(p) {
            self.with_controls(|c, parts| c.focus(parts, Some(ROWS)));
            self.list.list_mut().cursor_mut().take_keys();
        }
        self.list_event(event);
        None
    }

    fn hover(&mut self, p: Point) -> bool {
        let moved = self.hits_at(p) != self.hovered.and_then(|q| self.hits_at(q));
        self.hovered = Some(p);
        let bar = self.bar.hover(Some(p));
        let list = self.list.hover(p);
        self.with_controls(|c, parts| c.hover(parts, Some(p))) | moved | bar | list
    }

    fn scroll(&mut self, dx: f32, dy: f32) -> bool {
        if self.hovered.is_some_and(|p| self.list.list().bounds().contains(p)) {
            return self.list.list_mut().scroll(dy);
        }
        self.with_controls(|c, parts| c.scroll_hovered(parts, (dx, dy))).is_some()
    }

    fn context_menu(&mut self, p: Point) -> Option<Vec<ViewMenuEntry>> {
        let row = self.list.key_at(p, &self.rows)?;
        let exchange = self.exchange_menu(&row);
        let RowKey::Entry(key) = row else {
            return (!exchange.is_empty()).then_some(exchange);
        };
        self.choose(key.clone());
        let editable = key.scope != Scope::BuiltIn;
        self.menu_on = Some(key.clone());
        let mut entries =
            vec![ViewMenuEntry::item(DUPLICATE, t("code_templates.duplicate")).with_icon("copy")];
        if editable {
            let (to, id) = match key.scope {
                Scope::Project => (Scope::Global, MOVE_GLOBAL),
                _ => (Scope::Project, MOVE_PROJECT),
            };
            if to != Scope::Project || self.project {
                let label =
                    i18n::tr!("code_templates.move_to", place = list::place_name(to).as_str());
                entries.push(ViewMenuEntry::item(id, label).with_icon("folder"));
            }
        }
        entries.extend(exchange);
        if editable {
            entries.push(ViewMenuEntry::Separator);
            entries.push(
                ViewMenuEntry::item(DELETE, t("code_templates.delete"))
                    .with_icon("trash")
                    .danger_if(true),
            );
        }
        Some(entries)
    }

    fn take_menu(&mut self) -> Option<(kernel::Rect, Vec<ViewMenuEntry>)> {
        let at = self.menu.take()?;
        Some((at, self.variables_menu()))
    }

    fn command(&mut self, id: &str) -> bool {
        if let Some(name) = id.strip_prefix(VARIABLE) {
            self.write_in_body(&format!("${{{name}}}"));
            return true;
        }
        if self.exchange_command(id) {
            return true;
        }
        if matches!(id, DUPLICATE | MOVE_PROJECT | MOVE_GLOBAL | DELETE) {
            let Some(key) = self.menu_on.take() else { return false };
            match id {
                DUPLICATE => {
                    self.store.send(ManagerMessage::Duplicate(key));
                    self.store.drain();
                    self.fill_fields();
                }
                MOVE_PROJECT => self.kept_in(Scope::Project),
                MOVE_GLOBAL => self.kept_in(Scope::Global),
                _ => self.delete(key),
            }
            return true;
        }
        let part = self.with_controls(|c, parts| c.command(parts, id));
        self.after_part(part);
        part.is_some()
    }

    fn drag(&mut self, p: Point) -> bool {
        let dragged = self.with_controls(|c, parts| c.drag(parts, p));
        self.edges_moved();
        dragged.is_some_and(|(_, changed)| changed)
    }

    fn release(&mut self) -> bool {
        self.with_controls(|c, parts| c.release(parts)).is_some_and(|(_, changed)| changed)
    }

    fn take_action(&mut self) -> Option<ViewerAction> {
        self.action.take()
    }

    fn take_notifications(&mut self) -> Vec<workbench_model::Notification> {
        self.take_told()
    }

    /// A templates' file (one, of the format's extension) dragged over it: imported.
    fn takes_files(&self, paths: &[std::path::PathBuf]) -> Option<ui_components::FilesTaken> {
        self.droppable(paths)
    }

    fn files_dropped(&mut self, mut paths: Vec<std::path::PathBuf>) {
        if self.droppable(&paths).is_some()
            && let Some(path) = paths.pop()
        {
            self.import_from(path);
        }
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
