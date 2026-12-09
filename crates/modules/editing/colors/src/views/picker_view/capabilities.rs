//! What this view does beyond what every view does: its answers as a tab, a modal, a
//! file's view, under the mouse, its selection, its costs (`ui_components`' capabilities).

use super::*;

impl ui_components::Pointing for PickerView {
    /// Asked from `&self` at any point (not only where the mouse last was): the picker's own.
    fn cursor_at(&self, p: Point) -> Option<ViewerCursor> {
        self.picker.over_control(p).then_some(ViewerCursor::Pointer)
    }
}

impl ui_components::Selecting for PickerView {
    /// Asked from `&self`: the picker's field's selection, read as its part reads it.
    fn selected_text(&self) -> Option<String> {
        Some(self.picker.input().selected_text().to_owned()).filter(|t| !t.is_empty())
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
        self.with_controls(|c, parts| c.text(parts, text)).is_some()
    }

    fn edit_key(&mut self, key: ViewerKey) -> bool {
        self.edit_key_with(key, KeyReach::default())
    }

    /// Esc gives up, ↵ applies, ⌫ erases in its field, ← → move its caret (⇧ selects).
    fn edit_key_with(&mut self, key: ViewerKey, reach: KeyReach) -> bool {
        let used = self.with_controls(|c, parts| c.key(parts, key, reach)).is_some();
        self.follow();
        used
    }

    fn paste(&mut self, text: &str) -> bool {
        self.with_controls(|c, parts| c.paste(parts, text)).is_some()
    }
}
