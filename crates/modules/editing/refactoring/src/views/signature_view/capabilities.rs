//! What this view does beyond what every view does: its answers as a tab, a modal, a
//! file's view, under the mouse, its selection, its costs (`ui_components`' capabilities).

use super::*;

impl ui_components::TextEditing for SignatureView {
    fn wants_text(&self) -> bool {
        !self.rows.is_empty()
    }

    fn text_input(&mut self, text: &str) -> bool {
        self.type_text(text);
        true
    }

    fn edit_key(&mut self, key: ViewerKey) -> bool {
        match key {
            ViewerKey::Enter => {
                self.action = self.apply();
                return self.action.is_some();
            }
            ViewerKey::Escape => {
                self.action = Some(ViewerAction::Close);
                return true;
            }
            _ => {}
        }
        let used = self.with_controls(|c, parts| c.key(parts, key, KeyReach::default()));
        self.edited();
        used.is_some()
    }
}
