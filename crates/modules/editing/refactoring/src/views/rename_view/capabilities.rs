//! What this view does beyond what every view does: its answers as a tab, a modal, a
//! file's view, under the mouse, its selection, its costs (`ui_components`' capabilities).

use super::*;

impl ui_components::TextEditing for RenameView {
    fn wants_text(&self) -> bool {
        true
    }

    fn text_input(&mut self, text: &str) -> bool {
        self.type_name(text);
        true
    }

    fn edit_key(&mut self, key: ViewerKey) -> bool {
        if self.with_controls(|c, parts| c.key(parts, key, KeyReach::default())).is_some() {
            self.follow_name();
            return true;
        }
        match key {
            ViewerKey::Enter => {
                self.action = self.apply();
                self.action.is_some()
            }
            // Esc: the refactoring is dropped, back to the editor.
            ViewerKey::Escape => {
                self.action = Some(ViewerAction::Close);
                true
            }
            _ => false,
        }
    }
}
