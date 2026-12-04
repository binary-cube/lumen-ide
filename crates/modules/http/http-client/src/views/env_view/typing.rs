//! What the view does with typed text and editing keys (its `TextEditing` side).

use super::*;

impl ui_components::TextEditing for EnvView {
    fn takes_keyboard(&self) -> bool {
        true
    }

    fn wants_text(&self) -> bool {
        self.focus.is_some() || self.renaming.is_some()
    }

    /// To the part with the keys (the name being typed, else the cell).
    fn text_input(&mut self, typed: &str) -> bool {
        self.with_controls(|c, parts| c.text(parts, typed)).is_some()
    }

    /// To the part with the keys: the name being typed takes ↵ ⇥ Esc, a cell moves on with
    /// ⇥ and ↵.
    fn edit_key_with(&mut self, key: ViewerKey, reach: KeyReach) -> bool {
        self.with_controls(|c, parts| c.key(parts, key, reach)).is_some()
    }

    fn paste(&mut self, text: &str) -> bool {
        self.text_input(text)
    }
}
