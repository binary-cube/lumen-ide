//! What this view does beyond what every view does: its answers as a tab, a modal, a
//! file's view, under the mouse, its selection, its costs (`ui_components`' capabilities).

use super::*;

impl ui_components::Upkeep for ScreenView {
    fn frame_deadline(&self) -> Option<Instant> {
        self.next_frame
    }
}

impl ui_components::TextEditing for ScreenView {
    fn text_input(&mut self, _text: &str) -> bool {
        self.wake()
    }

    fn edit_key(&mut self, _key: ViewerKey) -> bool {
        self.wake()
    }
}
