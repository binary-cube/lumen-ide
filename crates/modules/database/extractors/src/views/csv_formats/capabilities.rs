//! What this view does beyond what every view does: its answers as a tab, a modal, a
//! file's view, under the mouse, its selection, its costs (`ui_components`' capabilities).

use super::*;

impl ui_components::Pointing for FormatsView {
    fn cursor_at(&self, p: Point) -> Option<ViewerCursor> {
        if let Some(cursor) = self.controls.cursor_at(p) {
            return Some(cursor);
        }
        self.hit(p).map(|_| ViewerCursor::Pointer)
    }
}

impl ui_components::Selecting for FormatsView {
    fn selected_text(&self) -> Option<String> {
        self.controls.selected_text_with(|i| {
            let input = match FIELDS.get(i)? {
                Field::Name => &self.name,
                Field::Separator => &self.separator,
                Field::Null => &self.null,
            };
            Some(input as &dyn Control)
        })
    }
}

impl ui_components::InTab for FormatsView {
    fn closed(&self) -> bool {
        self.done
    }
}
