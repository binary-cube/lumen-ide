//! What the view does with typed text and editing keys (its `TextEditing` side).

use super::*;

impl ui_components::TextEditing for ParamsView {
    fn wants_text(&self) -> bool {
        self.focus().is_some()
    }

    fn text_input(&mut self, typed: &str) -> bool {
        self.with_controls(|c, parts| c.text(parts, typed)).is_some()
    }

    fn edit_key(&mut self, key: ViewerKey) -> bool {
        self.edit_key_with(key, KeyReach::default())
    }

    fn edit_key_with(&mut self, key: ViewerKey, reach: KeyReach) -> bool {
        match key {
            ViewerKey::Enter => {
                self.give();
            }
            ViewerKey::Escape => self.cancel(),
            // ↓ ↑ move the focus as Tab and ⇧Tab do.
            ViewerKey::Tab | ViewerKey::Down | ViewerKey::Up => {
                let back = key == ViewerKey::Up || key == ViewerKey::Tab && reach.extend;
                self.step_focus(back);
            }
            // The focused value's editing keys (⌦ at its end too: nothing to delete).
            key => {
                let used = self.with_controls(|c, parts| c.key(parts, key, reach)).is_some();
                return used || key == ViewerKey::Delete && self.focused_value();
            }
        }
        true
    }
}
