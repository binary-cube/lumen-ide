//! What this view does beyond what every view does: its answers as a tab, a modal, a
//! file's view, under the mouse, its selection, its costs (`ui_components`' capabilities).

use super::*;

impl ui_components::Pointing for BranchPicker {
    fn cursor_at(&self, p: Point) -> Option<ViewerCursor> {
        self.controls.cursor_at(p).or(Some(ViewerCursor::Arrow))
    }
}

impl ui_components::Selecting for BranchPicker {
    fn selected_text(&self) -> Option<String> {
        self.picker.selected_text()
    }
}

impl ui_components::Upkeep for BranchPicker {
    fn frame_deadline(&self) -> Option<std::time::Instant> {
        self.controls.next_frame()
    }
}

impl ui_components::ModalView for BranchPicker {
    fn takes_scroll(&self) -> bool {
        self.inside
    }
}

impl ui_components::InTab for BranchPicker {
    fn closed(&self) -> bool {
        self.done
    }
}

impl ui_components::TextEditing for BranchPicker {
    fn wants_text(&self) -> bool {
        true
    }

    fn text_input(&mut self, typed: &str) -> bool {
        self.with_controls(|c, parts| c.text(parts, typed)).is_some()
    }

    fn edit_key(&mut self, key: ViewerKey) -> bool {
        self.edit_key_with(key, KeyReach::default())
    }

    fn edit_key_with(&mut self, key: ViewerKey, reach: KeyReach) -> bool {
        self.with_controls(|c, parts| c.key(parts, key, reach));
        let event = self.picker.take_event();
        self.picked(event);
        true
    }

    fn paste(&mut self, text: &str) -> bool {
        self.picker.paste(text)
    }
}
