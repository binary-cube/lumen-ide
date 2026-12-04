//! What the view does with typed text and editing keys (its `TextEditing` side).

use super::*;

impl ui_components::TextEditing for ChangedFiles {
    fn wants_text(&self) -> bool {
        self.picker.is_some() || self.typing()
    }

    fn text_input(&mut self, typed: &str) -> bool {
        if self.with_controls(|c, parts| c.text(parts, typed)).is_some() {
            return true;
        }
        // Space on the calendar's days picks the one with the keys (its control doesn't
        // take it yet).
        self.picker.as_mut().is_some_and(|picker| typed == " " && picker.space())
    }

    /// The part with the keys takes them (the calendar all of them, Esc closing it; the
    /// search its own, Esc emptying it, then giving the keys back); with none, none is used.
    fn edit_key_with(&mut self, key: ViewerKey, reach: KeyReach) -> bool {
        if self.controls.focused().is_none() {
            return false;
        }
        self.with_controls(|c, parts| c.key(parts, key, reach)).is_some()
    }
}
