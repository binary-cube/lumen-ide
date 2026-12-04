//! What this view does beyond what every view does: its answers as a tab, a modal, a
//! file's view, under the mouse, its selection, its costs (`ui_components`' capabilities).

use super::*;

impl ui_components::Pointing for LogFileView {
    /// A press to the part there: a bar's button does what it does, × closes the details,
    /// the details' text and the grid take their own.
    fn pointer_down(&mut self, p: Point, clicks: u32, mods: PressMods) -> Option<ViewerAction> {
        let pressed = self.with_controls(|c, parts| c.press_with(parts, (p, clicks, mods)));
        match pressed.map(|(part, _)| part) {
            Some(BUTTONS) => {
                if let Some(button) = self.button_at(p) {
                    self.press_button(button);
                }
                return self.action.take();
            }
            Some(DETAILS) => {
                if self.details_close.contains(p) {
                    self.close_details();
                }
                return self.action.take();
            }
            _ => {}
        }
        self.sync_details();
        self.action.take()
    }

    fn cursor_at(&self, p: Point) -> Option<ViewerCursor> {
        self.controls.cursor_at(p)
    }

    fn tooltip_at(&self, p: Point) -> Option<ui_components::Tip> {
        self.controls.tooltip_at(p)
    }
}

impl ui_components::Selecting for LogFileView {
    fn select_all(&mut self) -> bool {
        self.grid.as_mut().is_some_and(DataGrid::select_all)
    }

    /// The details' text selected first (what was chosen last: they never take the focus),
    /// else what the part with the keys has selected (the grid's cells).
    fn selected_text(&self) -> Option<String> {
        if let Some(text) = self.details.as_ref().and_then(|(_, r)| r.selected_text()) {
            return Some(text);
        }
        self.controls.selected_text_with(|part| match part {
            GRID => self.grid.as_ref().map(|g| g as &dyn Control),
            _ => None,
        })
    }
}

impl ui_components::Upkeep for LogFileView {
    fn is_loading(&self) -> bool {
        self.grid.as_ref().is_some_and(DataGrid::is_loading)
    }

    /// Its reader still walks the file or reads rows asked for.
    fn working(&self) -> bool {
        self.is_loading()
    }
}

impl ui_components::TextEditing for LogFileView {
    /// The part with the keys takes the typing: the grid, while a field of it is open.
    fn wants_text(&self) -> bool {
        self.controls.focused() == Some(GRID)
            && self.grid.as_ref().is_some_and(DataGrid::wants_text)
    }

    fn text_input(&mut self, typed: &str) -> bool {
        self.with_controls(|c, parts| c.text(parts, typed)).is_some()
    }

    fn edit_key(&mut self, key: ViewerKey) -> bool {
        self.edit_key_with(key, KeyReach::default())
    }

    fn edit_key_with(&mut self, key: ViewerKey, reach: KeyReach) -> bool {
        let used = self.with_controls(|c, parts| c.key(parts, key, reach)).is_some();
        // Esc the grid didn't take: the details close.
        if !used && key == ViewerKey::Escape && self.details.is_some() {
            self.close_details();
            return true;
        }
        self.sync_details();
        used
    }
}
