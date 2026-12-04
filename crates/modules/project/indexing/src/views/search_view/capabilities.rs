//! What this view does beyond what every view does: its answers as a tab, a modal, a
//! file's view, under the mouse, its selection, its costs (`ui_components`' capabilities).

use super::*;

impl ui_components::Pointing for SearchView {
    fn cursor_at(&self, p: Point) -> Option<ViewerCursor> {
        self.controls.cursor_at(p)
    }

    fn tooltip_at(&self, p: Point) -> Option<ui_components::Tip> {
        self.controls.tooltip_at(p)
    }
}

impl ui_components::Selecting for SearchView {
    /// Read from `&self`: the panel lends its search's field by its place (what's copied
    /// is what's searched).
    fn selected_text(&self) -> Option<String> {
        self.controls
            .selected_text_with(|i| (i == PANEL).then_some(&self.panel.input as &dyn Control))
    }
}

impl ui_components::Upkeep for SearchView {
    fn is_animating(&self) -> bool {
        self.controls.is_animating()
    }

    /// A search or every occurrence being found: its loader's pace (the results wake it).
    fn is_loading(&self) -> bool {
        self.search.model().busy()
    }

    /// When a part next needs a frame (the folders suggested's scrollbar fading).
    fn frame_deadline(&self) -> Option<std::time::Instant> {
        self.controls.next_frame()
    }
}

impl ui_components::InTab for SearchView {
    fn closed(&self) -> bool {
        self.done
    }
}

impl ui_components::TextEditing for SearchView {
    fn wants_text(&self) -> bool {
        true
    }

    fn text_input(&mut self, text: &str) -> bool {
        self.with_controls(|c, parts| c.text(parts, text)).is_some()
    }

    fn edit_key(&mut self, key: ViewerKey) -> bool {
        self.edit_key_with(key, KeyReach::default())
    }

    fn edit_key_with(&mut self, key: ViewerKey, reach: KeyReach) -> bool {
        self.with_controls(|c, parts| c.key(parts, key, reach)).is_some()
    }

    fn paste(&mut self, text: &str) -> bool {
        self.with_controls(|c, parts| c.paste(parts, text)).is_some()
    }
}
