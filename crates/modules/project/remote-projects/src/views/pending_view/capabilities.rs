//! What this view does beyond what every view does: its answers as a tab, a modal, a
//! file's view, under the mouse, its selection, its costs (`ui_components`' capabilities).

use super::*;

impl ui_components::Pointing for PendingList {
    fn press_with(&mut self, p: Point, clicks: u32, mods: PressMods) -> Option<ViewerAction> {
        self.with_controls(|c, parts| c.press_with(parts, (p, clicks, mods)));
        None
    }

    fn tooltip_at(&self, p: Point) -> Option<ui_components::Tip> {
        self.controls.tooltip_at(p)
    }

    /// A hand over the header's buttons (not over one still going).
    fn cursor_at(&self, p: Point) -> Option<ui_components::ViewerCursor> {
        self.controls.cursor_at(p)
    }
}

impl ui_components::Selecting for PendingList {
    fn selected_text(&self) -> Option<String> {
        self.tree.selected_text()
    }

    fn select_all(&mut self) -> bool {
        !self.tree.searching && self.tree.choose_all()
    }
}

impl ui_components::Upkeep for PendingList {
    /// The files' scrollbar fading: a frame when it next changes.
    fn frame_deadline(&self) -> Option<std::time::Instant> {
        self.controls.next_frame()
    }

    /// What was sent is going: the buttons' spinners turn.
    fn is_loading(&self) -> bool {
        self.state().is_some_and(|s| s.sending_any())
    }
}

impl ui_components::InTab for PendingList {
    /// A fixed tab of the Remote window (as Git's Log and Changes): never closed.
    fn closable(&self) -> bool {
        false
    }
}

impl ui_components::TextEditing for PendingList {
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
        // Tab: the tree's own answer (kept while searching, else not used), not a move
        // of the focus among parts (it's the only one with keys: Tab would go nowhere).
        if key == ViewerKey::Tab {
            return self.tree.searching;
        }
        self.with_controls(|c, parts| c.key(parts, key, reach)).is_some()
    }

    fn paste(&mut self, text: &str) -> bool {
        let line = text.lines().next().unwrap_or_default();
        self.with_controls(|c, parts| c.paste(parts, line)).is_some()
    }
}
