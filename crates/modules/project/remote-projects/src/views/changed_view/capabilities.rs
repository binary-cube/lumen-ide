//! What this view does beyond what every view does: its answers as a tab, a modal, a
//! file's view, under the mouse, its selection, its costs (`ui_components`' capabilities).

use super::*;

impl ui_components::Pointing for ChangedFiles {
    /// A press in its tab, `clicks` in a row: the press's (two keep a file opened).
    fn pointer_down(
        &mut self,
        p: Point,
        clicks: u32,
        _mods: ui_components::PressMods,
    ) -> Option<ViewerAction> {
        ui_components::Viewer::press(self, p, clicks)
    }

    fn cursor_at(&self, p: Point) -> Option<ViewerCursor> {
        // The calendar's: the text's over its fields, a hand elsewhere on it (its shared
        // control says a hand only over what it takes, the arrow elsewhere).
        if let Some(picker) = &self.picker
            && picker.rect().contains(p)
        {
            return Some(if picker.over_field(p) {
                ViewerCursor::Text
            } else {
                ViewerCursor::Pointer
            });
        }
        if let Some(cursor) = self.controls.cursor_at(p) {
            return Some(cursor);
        }
        (self.chip_at(p).is_some() || self.row_at(p).is_some()).then_some(ViewerCursor::Pointer)
    }
}

impl ui_components::Selecting for ChangedFiles {
    /// Read from `&self`: the calendar's own (its part is made over it mutably), else the
    /// search lends its field by its place.
    fn selected_text(&self) -> Option<String> {
        if let Some(picker) = &self.picker {
            return picker.selected_text();
        }
        self.controls.selected_text_with(|i| (i == SEARCH).then_some(&self.query as &dyn Control))
    }
}

impl ui_components::Upkeep for ChangedFiles {
    fn is_loading(&self) -> bool {
        self.walk.model().reading
    }
}

impl ui_components::InTab for ChangedFiles {
    /// A fixed tab of the Remote window: never closed.
    fn closable(&self) -> bool {
        false
    }
}
