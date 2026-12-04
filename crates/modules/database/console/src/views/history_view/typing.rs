//! What the view does with typed text and editing keys (its `TextEditing` side).

use super::*;

impl ui_components::TextEditing for HistoryView {
    fn wants_text(&self) -> bool {
        true
    }

    /// To the search (nothing while the question asks).
    fn text_input(&mut self, typed: &str) -> bool {
        if self.clearing.is_none() {
            self.with_controls(|c, parts| c.text(parts, typed));
        }
        true
    }

    fn edit_key(&mut self, key: ViewerKey) -> bool {
        self.edit_key_with(key, KeyReach::default())
    }

    fn edit_key_with(&mut self, key: ViewerKey, reach: KeyReach) -> bool {
        // The question in the footer has every key: Esc / ↵ answer, Tab / ← / → move
        // between its buttons.
        if let Some(on_yes) = self.clearing {
            match key {
                ViewerKey::Escape => {
                    self.answer_clear(false);
                }
                ViewerKey::Enter => {
                    self.answer_clear(on_yes);
                }
                ViewerKey::Tab | ViewerKey::Left | ViewerKey::Right => {
                    self.clearing = Some(!on_yes);
                }
                _ => {}
            }
            return true;
        }
        match key {
            ViewerKey::Enter => {
                self.choose(Pick::Insert);
            }
            ViewerKey::Escape => self.action = Some(ViewerAction::Close),
            ViewerKey::Up => self.step(-1),
            ViewerKey::Down => self.step(1),
            ViewerKey::PageUp => self.step(-8),
            ViewerKey::PageDown => self.step(8),
            ViewerKey::Tab => return false,
            // The search's editing keys; ⌦ at its end (nothing to delete in it): the
            // statement chosen.
            key => {
                let used = self.with_controls(|c, parts| c.key(parts, key, reach)).is_some();
                if !used && key == ViewerKey::Delete {
                    self.delete();
                }
            }
        }
        true
    }
}
