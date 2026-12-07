//! The mouse and the keys over the tree: the row or button under the pointer, a press, a
//! drag into a folder, the hover, the text typed in the search or a name, the keys.

use super::*;
use ui_components::list_view::DropInto;

impl RequestTree {
    /// The row under `p`, as drawn last.
    pub(super) fn row_at(&self, p: Point) -> Option<usize> {
        if !self.list.contains(p) {
            return None;
        }
        let source = requests!(self);
        self.tree.0.node_at(p, &source).filter(|i| *i < self.rows.len())
    }

    pub fn press(&mut self, p: Point, clicks: u32) {
        if self.naming.is_some() {
            if self.tree.0.list().editing_at().is_some_and(|r| r.contains(p)) {
                if let Some(input) = self.tree.0.list_mut().field_mut() {
                    input.press(p.x, clicks);
                }
                return;
            }
            // Pressed elsewhere: the name kept, as Enter (the tree's way).
            self.finish_naming(true);
        }
        if let Some(button) = self.button_at(p) {
            match button {
                Button::NewRequest => self.new_request(None),
                Button::NewCollection => self.new_collection(None),
                Button::Environments => {
                    let within = self.within.clone();
                    self.edit_environments(&within);
                }
                Button::Import => self.action = Some(TreeAction::Import),
            }
            return;
        }
        self.typing = self.field.contains(p);
        if self.typing {
            self.selecting = Control::press(&mut self.filter, p, clicks) == Press::Held;
            // × emptied it: every row again.
            if self.filter.take_cleared() {
                self.tree.0.list_mut().scroll_to(0.0);
                self.filtered();
            }
            return;
        }
        // Twice on a folder, off its arrow: its collection opens (released).
        let off_arrow = self.row_at(p).is_some_and(|i| {
            let icon = self.tree.0.list().icons_drawn().iter().find(|(_, n)| *n == i);
            icon.is_some_and(|(r, _)| p.x >= r.min_x())
        });
        self.double = clicks >= 2 && off_arrow;
        self.pressed_folder =
            self.row_at(p).is_some_and(|i| matches!(self.rows[i], Row::Folder { .. }));
        let source = requests!(self);
        self.tree.0.press(p, &source);
    }

    /// A request dragged (it moves once it went a few pixels) to where it may go: another
    /// folder than its own.
    pub fn drag(&mut self, p: Point) -> bool {
        if self.selecting {
            return Control::drag(&mut self.filter, p);
        }
        // A folder pressed isn't dragged: a slip of the mouse still folds it.
        if self.pressed_folder && !self.tree.0.list().holds_bar() {
            return false;
        }
        // Past the last row, nothing takes it (let go there, it stays where it was).
        let on_row = self.row_at(p).is_some();
        let source = requests!(self);
        let within = &self.within;
        let accepts = |from: &RowKey, into: &DropInto<RowKey>| goes((from, into), (within, on_row));
        let moved = self.tree.0.drag(p, &source, &accepts);
        // A drag gives up a name being typed.
        if self.naming.is_some() && !self.tree.0.list().is_editing() {
            self.naming = None;
        }
        moved
    }

    /// Released: a click chooses its row (a folder folded, a request opened; a double click
    /// on a folder opens its collection); a request dropped on a folder (or another request's
    /// folder) moves into that folder's `requests.http`.
    pub fn release(&mut self) -> bool {
        if std::mem::take(&mut self.selecting) {
            return false;
        }
        let double = std::mem::take(&mut self.double);
        let source = requests!(self);
        let released = self.tree.0.release(&source);
        match released.event {
            Some(ListEvent::Dropped { from: RowKey::Request(file, request), into }) => {
                let folder = match into {
                    DropInto::Folder(RowKey::Folder(folder)) => folder,
                    _ => self.within.clone(),
                };
                let at = self.listing().files.iter().position(|f| f.path == file);
                if let Some(at) = at {
                    let into = if folder.is_empty() {
                        "requests.http".to_owned()
                    } else {
                        format!("{folder}/requests.http")
                    };
                    self.move_request(at, request, &into);
                }
            }
            Some(ListEvent::Toggled(RowKey::Folder(path))) if double => {
                self.action = Some(TreeAction::OpenCollection(collections::collection_of(&path)));
            }
            // A double click edits, as ↵ does; one click leaves the keys in the tree.
            event => self.follow_event(event, double),
        }
        released.held
    }

    pub fn hover(&mut self, p: Point) -> bool {
        let button = self.button_at(p);
        // The search's × lit under the mouse.
        let clear = Control::hover(&mut self.filter, Some(p));
        let changed = clear || self.hover_button != button;
        self.hover_button = button;
        let rows = match self.list.contains(p) {
            true => self.tree.0.hover(p),
            false => self.tree.0.hover_out(),
        };
        changed | rows
    }

    fn button_at(&self, p: Point) -> Option<Button> {
        self.buttons_at.iter().find(|(r, _)| r.contains(p)).map(|(_, b)| *b)
    }

    pub fn clickable(&self, p: Point) -> bool {
        self.row_at(p).is_some() || self.button_at(p).is_some()
    }

    pub fn cursor_at(&self, p: Point) -> Option<ViewerCursor> {
        // The rows' bar, under the mouse or held: its own cursor, wherever it's dragged over.
        let list = self.tree.0.list();
        if list.holds_bar() || list.on_bar(p) {
            return Some(ui_components::scrollbar::CURSOR);
        }
        // The search's: the text's, a hand on its ×.
        if self.field.contains(p) {
            return Control::cursor(&self.filter, p);
        }
        if list.editing_at().is_some_and(|r| r.contains(p)) {
            return Some(ViewerCursor::Text);
        }
        self.clickable(p).then_some(ViewerCursor::Pointer)
    }

    pub fn tooltip(&self, p: Point) -> Option<ui_components::tooltip::Tip> {
        let (r, button) = self.buttons_at.iter().find(|(r, _)| r.contains(p))?;
        Some(ui_components::tooltip::Tip::new(*r, button.tooltip()))
    }

    pub fn wants_text(&self) -> bool {
        self.typing || self.naming.is_some()
    }

    pub fn text_input(&mut self, text: &str) -> bool {
        if self.naming.is_some() {
            let name: String = text.chars().filter(|c| !c.is_control()).collect();
            let list = self.tree.0.list_mut();
            list.set_edit_error(false);
            return list.edit_text(&name);
        }
        self.typing = true;
        // On one line, the search field's own way (its breaks as spaces).
        Control::text(&mut self.filter, text);
        self.tree.0.list_mut().scroll_to(0.0);
        self.filtered();
        true
    }

    pub fn selected_text(&self) -> Option<String> {
        let selected = match self.tree.0.list().field() {
            Some(input) if self.naming.is_some() => input.selected_text(),
            _ if self.typing => self.filter.input.selected_text(),
            _ => "",
        };
        (!selected.is_empty()).then(|| selected.to_owned())
    }

    /// ⌘A in the name being typed, or in the search.
    pub fn select_all(&mut self) -> bool {
        self.edit_command(SELECT_ALL)
    }

    /// An edit command (⌘A, ⌘X, ⌘Z, ⌘⇧Z) in the name being typed, or in the search (what
    /// it changes filtered again).
    pub fn edit_command(&mut self, id: &str) -> bool {
        if self.naming.is_some() {
            let list = self.tree.0.list_mut();
            list.set_edit_error(false);
            return list.field_mut().is_some_and(|input| Control::command(input, id));
        }
        if !self.typing || !Control::command(&mut self.filter, id) {
            return false;
        }
        if id != SELECT_ALL {
            self.tree.0.list_mut().scroll_to(0.0);
            self.filtered();
        }
        true
    }

    pub fn edit_key(&mut self, key: ViewerKey, reach: KeyReach) -> bool {
        if self.naming.is_some() {
            match key {
                ViewerKey::Escape => self.cancel_naming(),
                ViewerKey::Enter => self.finish_naming(false),
                _ => {
                    let list = self.tree.0.list_mut();
                    list.set_edit_error(false);
                    return list.field_mut().is_some_and(|input| reach.edit(input, key));
                }
            }
            return true;
        }
        // Tab: from the search to the rows and back.
        if let Some(to_search) = ui_components::row_keys::tab_between(key, self.typing) {
            self.typing = to_search;
            return true;
        }
        if key == ViewerKey::Escape {
            let had = !self.filter.text().is_empty();
            self.filter.set_text("");
            self.typing = false;
            self.filtered();
            return had;
        }
        // The rows walked with the keys (from the search too: ↑ ↓ and ↵ are the list's; the
        // rest is the search's while it's typed in).
        let moves = matches!(key, ViewerKey::Up | ViewerKey::Down)
            || (!self.typing
                && matches!(
                    key,
                    ViewerKey::PageUp
                        | ViewerKey::PageDown
                        | ViewerKey::Home
                        | ViewerKey::End
                        | ViewerKey::Left
                        | ViewerKey::Right
                ));
        if moves {
            self.row_key(key);
            return true;
        }
        match key {
            ViewerKey::Enter => {
                let first = (self.typing && !self.rows.is_empty()).then_some(0);
                let Some(i) = self.chosen_row().or(first) else { return false };
                self.activate(i, true);
            }
            _ => {
                if self.typing && reach.edit(&mut self.filter.input, key) {
                    self.filtered();
                    return true;
                }
                return false;
            }
        }
        true
    }

    /// The keyboard went elsewhere: the search stops, a name being typed is kept.
    pub fn focus_lost(&mut self) {
        self.typing = false;
        self.finish_naming(true);
        self.tree.0.list_mut().focus_lost();
    }
}

/// Whether a request dragged from `from` may go `into`: another folder than its own; the top
/// level (the folder the tree shows, `within`) only while over a row (`on_row`: let go past
/// the last row, it stays where it was).
pub(super) fn goes(
    (from, into): (&RowKey, &DropInto<RowKey>),
    (within, on_row): (&str, bool),
) -> bool {
    let RowKey::Request(file, _) = from else { return false };
    let own = collections::parent(file);
    match into {
        DropInto::Folder(RowKey::Folder(folder)) => folder != own,
        DropInto::Top => on_row && own != within,
        _ => false,
    }
}
