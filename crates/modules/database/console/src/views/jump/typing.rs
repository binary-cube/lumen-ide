//! What the view does with typed text and editing keys (its `TextEditing` side).

use super::*;

impl ui_components::TextEditing for JumpView {
    fn wants_text(&self) -> bool {
        true
    }

    fn text_input(&mut self, typed: &str) -> bool {
        self.with_controls(|c, parts| c.text(parts, typed));
        true
    }

    fn edit_key(&mut self, key: ViewerKey) -> bool {
        self.edit_key_with(key, KeyReach::default())
    }

    fn edit_key_with(&mut self, key: ViewerKey, reach: KeyReach) -> bool {
        match key {
            ViewerKey::Enter => {
                let row = self.selected;
                self.choose(row);
            }
            ViewerKey::Escape => self.action = Some(ViewerAction::Close),
            ViewerKey::Up => self.step(-1),
            ViewerKey::Down => self.step(1),
            ViewerKey::PageUp => self.step(-(VISIBLE as isize)),
            ViewerKey::PageDown => self.step(VISIBLE as isize),
            ViewerKey::Tab => self.step(if reach.extend { -1 } else { 1 }),
            // The filter's editing keys.
            key => {
                self.with_controls(|c, parts| c.key(parts, key, reach));
            }
        }
        true
    }
}
