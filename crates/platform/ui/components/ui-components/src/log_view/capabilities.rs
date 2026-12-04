//! What this view does beyond what every view does: its answers as a tab, a modal, a
//! file's view, under the mouse, its selection, its costs (`ui_components`' capabilities).

use super::*;

impl crate::Pointing for LogView {
    fn cursor_at(&self, p: Point) -> Option<ViewerCursor> {
        match self.hit(p) {
            Some(Hit::Button(_) | Hit::Line(_, true)) => Some(ViewerCursor::Pointer),
            _ => None,
        }
    }

    fn tooltip_at(&self, p: Point) -> Option<crate::tooltip::Tip> {
        let (rect, button) = self.buttons.iter().find(|(r, _)| r.contains(p))?;
        Some(crate::tooltip::Tip::new(*rect, button.label()))
    }
}

impl crate::Selecting for LogView {
    fn select_all(&mut self) -> bool {
        self.run("log.select_all")
    }

    fn selected_text(&self) -> Option<String> {
        self.selection_text()
    }

    fn clear_selection(&mut self) -> bool {
        self.selection.take().is_some()
    }
}

impl crate::Placed for LogView {
    /// Word wrap as every view shows text (its own button still turns it for this log).
    fn set_text_options(&mut self, options: &crate::TextOptions) {
        self.set_wrap(options.word_wrap);
    }
    fn follows_text_options(&self) -> bool {
        true
    }
}

impl crate::Upkeep for LogView {
    fn memory(&self) -> ViewMemory {
        let rows = self.layout.rows.len() * std::mem::size_of::<Row>();
        ViewMemory { ram: rows as u64, gpu: 0 }
    }

    fn purge(&mut self) {
        // Laid out again at the next paint.
        self.layout = Layout::default();
    }
}
