//! What the view does with typed text and editing keys (its `TextEditing` side).

use super::*;

impl ui_components::TextEditing for DiagramView {
    /// While a text is edited: its typing.
    fn wants_text(&self) -> bool {
        self.editing.is_some() || self.palette.searching || self.props.typing.is_some()
    }

    /// A text being edited takes several lines (a paste of them).
    fn field_takes_lines(&self) -> bool {
        true
    }

    /// Typing: the part with the keys'.
    fn text_input(&mut self, typed: &str) -> bool {
        self.with_controls(|c, parts| c.text(parts, typed)).is_some()
    }

    fn edit_key_with(
        &mut self,
        key: ui_components::ViewerKey,
        reach: ui_components::KeyReach,
    ) -> bool {
        // A part with the keys takes them all (used or not); else they edit the cells.
        let (used, focused) =
            self.with_controls(|c, parts| (c.key(parts, key, reach), c.focused()));
        match (used, focused) {
            (Some(_), _) => true,
            (None, Some(_)) => false,
            (None, None) => self.key_edit(key, reach),
        }
    }

    /// A paste: into the part with the keys, else cells.
    fn paste(&mut self, text: &str) -> bool {
        let (taken, focused) = self.with_controls(|c, parts| (c.text(parts, text), c.focused()));
        if focused.is_some() {
            return taken.is_some();
        }
        self.paste_cells(text)
    }
}
