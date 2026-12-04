//! What this view does beyond what every view does: its answers as a tab, a modal, a
//! file's view, under the mouse, its selection, its costs (`ui_components`' capabilities).

use super::*;

impl ui_components::Pointing for ConflictsList {
    fn tooltip_at(&self, p: Point) -> Option<ui_components::Tip> {
        self.controls.tooltip_at(p)
    }
}

impl ui_components::Selecting for ConflictsList {
    fn selected_text(&self) -> Option<String> {
        self.tree.selected_text()
    }
}

impl ui_components::Upkeep for ConflictsList {
    fn frame_deadline(&self) -> Option<std::time::Instant> {
        self.controls.next_frame()
    }
}

impl ui_components::InTab for ConflictsList {
    fn panel_key(&self) -> Option<&'static str> {
        Some(KEY)
    }

    fn closed(&self) -> bool {
        self.gone
    }
}

impl ui_components::TextEditing for ConflictsList {
    fn wants_text(&self) -> bool {
        self.tree.searching
    }

    fn text_input(&mut self, text: &str) -> bool {
        self.with_controls(|c, parts| c.text(parts, text)).is_some()
    }

    fn edit_key(&mut self, key: ViewerKey) -> bool {
        self.edit_key_with(key, ui_components::KeyReach::default())
    }

    fn edit_key_with(&mut self, key: ViewerKey, reach: ui_components::KeyReach) -> bool {
        if self.with_controls(|c, parts| c.key(parts, key, reach)).is_none() {
            return false;
        }
        if self.opened.is_some() {
            self.pending = self.take_opened();
        }
        true
    }

    fn paste(&mut self, text: &str) -> bool {
        let line = text.lines().next().unwrap_or_default();
        self.with_controls(|c, parts| c.paste(parts, line)).is_some()
    }
}
