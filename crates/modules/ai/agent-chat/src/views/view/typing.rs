//! What the view does with typed text and editing keys (its `TextEditing` side).

use super::*;

impl ui_components::TextEditing for ChatView {
    fn wants_text(&self) -> bool {
        true
    }

    fn text_input(&mut self, typed: &str) -> bool {
        self.with_controls(|c, parts| c.text(parts, typed)).is_some()
    }

    fn edit_key_with(&mut self, key: ViewerKey, reach: KeyReach) -> bool {
        match key {
            ViewerKey::Enter => self.send(),
            ViewerKey::Escape => self.stop(),
            _ => self.with_controls(|c, parts| c.key(parts, key, reach)).is_some(),
        }
    }

    fn paste(&mut self, text: &str) -> bool {
        self.with_controls(|c, parts| c.paste(parts, text)).is_some()
    }
}
