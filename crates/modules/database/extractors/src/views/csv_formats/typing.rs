//! What the view does with typed text and editing keys (its `TextEditing` side).

use super::*;

impl ui_components::TextEditing for FormatsView {
    fn wants_text(&self) -> bool {
        self.field().is_some()
    }

    fn text_input(&mut self, typed: &str) -> bool {
        self.with_controls(|c, parts| c.text(parts, typed)).is_some()
    }

    fn edit_key(&mut self, key: ViewerKey) -> bool {
        self.edit_key_with(key, KeyReach::default())
    }

    fn edit_key_with(&mut self, key: ViewerKey, reach: KeyReach) -> bool {
        match (key, self.field()) {
            (ViewerKey::Enter, _) => {
                self.give();
            }
            (ViewerKey::Escape, Some(field)) => {
                // The field lets go of the keys first; a second Esc closes.
                self.store_field(field);
                self.focus_field(None);
            }
            (ViewerKey::Escape, None) => self.action = Some(ViewerAction::Close),
            (ViewerKey::Up, None) => {
                if let Some(editor) = &mut self.editor {
                    editor.select(editor.selected.saturating_sub(1));
                    self.load_fields();
                }
            }
            (ViewerKey::Down, None) => {
                if let Some(editor) = &mut self.editor {
                    editor.select(editor.selected + 1);
                    self.load_fields();
                }
            }
            (_, None) => return false,
            // The field's editing keys.
            (key, Some(_)) => {
                return self.with_controls(|c, parts| c.key(parts, key, reach)).is_some();
            }
        }
        true
    }
}
