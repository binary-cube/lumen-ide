//! What this view does beyond what every view does: its answers as a tab, a modal, a
//! file's view, under the mouse, its selection, its costs (`ui_components`' capabilities).

use super::*;

impl ui_components::TextEditing for UsagesView {
    fn edit_key(&mut self, key: ViewerKey) -> bool {
        if key == ViewerKey::Escape {
            self.action = Some(ViewerAction::Close);
            return true;
        }
        false
    }
}
