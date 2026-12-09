//! What this view does beyond what every view does: its answers as a tab, a modal, a
//! file's view, under the mouse, its selection, its costs (`ui_components`' capabilities).

use crate::*;

impl ui_components::Pointing for PickerView {
    /// A hand on a pill, a scope or ×; the text's over the filter.
    fn cursor_at(&self, p: Point) -> Option<ViewerCursor> {
        self.picker.cursor_at(p)
    }
}

impl ui_components::Selecting for PickerView {
    /// What's selected in the filter (⌘C).
    fn selected_text(&self) -> Option<String> {
        self.picker.selected_text()
    }
}

/// Nothing of its own moves: its picker asks for its own frames while it's drawn.
impl ui_components::Upkeep for PickerView {}

impl ui_components::InTab for PickerView {
    fn closed(&self) -> bool {
        self.done
    }
}

impl ui_components::TextEditing for PickerView {
    fn wants_text(&self) -> bool {
        true
    }

    fn text_input(&mut self, text: &str) -> bool {
        self.picker.type_text(text);
        true
    }

    fn edit_key(&mut self, key: ViewerKey) -> bool {
        self.edit_key_with(key, KeyReach::default())
    }

    /// ← → ↑ ↓ move, Tab switches the scope, ↵ chooses; Esc clears the filter first, then
    /// closes; the filter's editing keys (⌫, Delete, Home, End, by word and extending) edit
    /// it.
    fn edit_key_with(&mut self, key: ViewerKey, reach: KeyReach) -> bool {
        let has_file = self.choices.as_ref().is_some_and(|c| c.file_name.is_some());
        match key {
            ViewerKey::Escape if !self.picker.query.text().is_empty() => {
                self.picker.query.set_text("");
            }
            ViewerKey::Escape => self.close(),
            ViewerKey::Left => self.picker.step(-1, false),
            ViewerKey::Right => self.picker.step(1, false),
            ViewerKey::Up => self.picker.step(-1, true),
            ViewerKey::Down => self.picker.step(1, true),
            ViewerKey::Tab => self.picker.toggle_scope(has_file),
            ViewerKey::Backspace | ViewerKey::Delete | ViewerKey::Home | ViewerKey::End => {
                return self.picker.field_key(key, reach);
            }
            ViewerKey::Enter => {
                if let Some(pick) = self.picker.confirm() {
                    self.pick(pick);
                }
            }
            _ => return false,
        }
        true
    }

    fn paste(&mut self, text: &str) -> bool {
        self.text_input(text)
    }
}
