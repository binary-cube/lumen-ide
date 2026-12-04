//! What this view does beyond what every view does: its answers as a tab, a modal, a
//! file's view, under the mouse, its selection, its costs (`ui_components`' capabilities).

use super::*;

impl ui_components::InTab for BinaryView {
    fn status(&self) -> Option<String> {
        Some(i18n::bytes(self.size))
    }
}

impl ui_components::Pointing for BinaryView {
    /// A hand over "show anyway".
    fn cursor_at(&self, p: Point) -> Option<ui_components::ViewerCursor> {
        self.reveal.contains(p).then_some(ui_components::ViewerCursor::Pointer)
    }

    /// Its hover says when what it shows changed.
    fn hover_tells_changes(&self) -> bool {
        true
    }
}
